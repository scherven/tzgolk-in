//! Network inference in Rust, from weights exported by `train/export.py`
//! (safetensors). No Python at self-play time.
//!
//! Architecture (must match `train/model.py`):
//!
//! ```text
//! x      = dense * SCALE                          (D_DENSE)
//! h0     = stem.dense(x) + Σ stem.cards[row]      (W)   EmbeddingBag(sum)
//! h      = relu(h0)
//! block  : h = h + fc2(relu(fc1(LN(h))))          (×blocks)
//! z      = relu(LN_f(h))
//! policy = policy(z)                              (N_STEP_IDS logits; only
//!                                                  the legal rows are computed)
//! value  = value.fc2(relu(value.fc1(z)))          (5 logits over relative
//!                                                  seats, softmax over the
//!                                                  seats in the game)
//! score  = score.fc2(relu(score.fc1(z)))          (5, final score / 100)
//! ```
//!
//! The value head predicts each seat's share of the search utility (win share
//! blended with a soft score share, `mcts::Utility`), which sums to 1 over the
//! seats in the game; hence a softmax.

use crate::encode::{self, Obs, CARD_PAD, D_DENSE, ENCODER_VERSION, N_CARD_ROWS};
use crate::frame::{Step, N_STEP_IDS};
use crate::ids::*;
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

pub const FORMAT: &str = "wingspan-net";

#[derive(Clone, Debug)]
pub struct Tensor {
    pub shape: Vec<usize>,
    pub data: Vec<f32>,
}

fn bad(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// Read a safetensors file (F32 tensors only) and its `__metadata__`.
pub fn read_safetensors(path: &Path) -> io::Result<(BTreeMap<String, Tensor>, BTreeMap<String, String>)> {
    let buf = std::fs::read(path)?;
    if buf.len() < 8 {
        return Err(bad("file too short for a safetensors header"));
    }
    let n = u64::from_le_bytes(buf[..8].try_into().unwrap()) as usize;
    let start = 8usize.checked_add(n).ok_or_else(|| bad("header length overflows"))?;
    if start > buf.len() {
        return Err(bad("header length runs past the end of the file"));
    }
    let hdr: serde_json::Value = serde_json::from_slice(&buf[8..start]).map_err(|e| bad(format!("bad header: {e}")))?;
    let obj = hdr.as_object().ok_or_else(|| bad("header is not an object"))?;
    let mut tensors = BTreeMap::new();
    let mut meta = BTreeMap::new();
    for (k, v) in obj {
        if k == "__metadata__" {
            if let Some(m) = v.as_object() {
                for (mk, mv) in m {
                    if let Some(s) = mv.as_str() {
                        meta.insert(mk.clone(), s.to_string());
                    }
                }
            }
            continue;
        }
        let dtype = v.get("dtype").and_then(|d| d.as_str()).unwrap_or("");
        if dtype != "F32" {
            return Err(bad(format!("{k}: dtype {dtype}, expected F32")));
        }
        let shape: Vec<usize> = v
            .get("shape")
            .and_then(|s| s.as_array())
            .ok_or_else(|| bad(format!("{k}: no shape")))?
            .iter()
            .map(|d| d.as_u64().unwrap_or(0) as usize)
            .collect();
        let off = v.get("data_offsets").and_then(|s| s.as_array()).ok_or_else(|| bad(format!("{k}: no data_offsets")))?;
        let b0 = off.first().and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        let b1 = off.get(1).and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        let (lo, hi) = (start + b0, start + b1);
        if b1 < b0 || hi > buf.len() {
            return Err(bad(format!("{k}: data_offsets out of range")));
        }
        if hi - lo != shape.iter().product::<usize>() * 4 {
            return Err(bad(format!("{k}: {} bytes for shape {shape:?}", hi - lo)));
        }
        let data = buf[lo..hi].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        tensors.insert(k.clone(), Tensor { shape, data });
    }
    Ok((tensors, meta))
}

struct Linear {
    /// [out][in], row-major.
    w: Vec<f32>,
    b: Vec<f32>,
    n_in: usize,
    n_out: usize,
}

struct Norm {
    g: Vec<f32>,
    b: Vec<f32>,
}

struct Block {
    ln: Norm,
    fc1: Linear,
    fc2: Linear,
}

pub struct Net {
    pub width: usize,
    pub label: String,
    scale: Vec<f32>,
    /// Dense stem, transposed: [D_DENSE][W], so a non-zero input adds one row.
    dense_t: Vec<f32>,
    dense_b: Vec<f32>,
    /// [N_CARD_ROWS][W].
    cards: Vec<f32>,
    blocks: Vec<Block>,
    ln_f: Norm,
    policy: Linear,
    v1: Linear,
    v2: Linear,
    s1: Linear,
    s2: Linear,
}

/// The network's output for one observation.
pub struct Eval {
    /// Probabilities over the legal steps given, in that order.
    pub priors: Vec<f32>,
    /// Utility share per *absolute* seat (sums to 1 over seats in the game).
    pub value: [f32; MAX_PLAYERS],
    /// Predicted final score per absolute seat.
    pub score: [f32; MAX_PLAYERS],
}

#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    debug_assert_eq!(a.len(), b.len());
    let mut acc = [0.0f32; 8];
    let ca = a.chunks_exact(8);
    let cb = b.chunks_exact(8);
    let (ra, rb) = (ca.remainder(), cb.remainder());
    for (x, y) in ca.zip(cb) {
        for i in 0..8 {
            acc[i] += x[i] * y[i];
        }
    }
    let mut s: f32 = acc.iter().sum();
    for (x, y) in ra.iter().zip(rb) {
        s += x * y;
    }
    s
}

#[inline]
fn axpy(y: &mut [f32], a: f32, x: &[f32]) {
    for (yi, xi) in y.iter_mut().zip(x) {
        *yi += a * xi;
    }
}

impl Linear {
    fn forward(&self, x: &[f32], y: &mut Vec<f32>) {
        y.clear();
        for o in 0..self.n_out {
            y.push(dot(&self.w[o * self.n_in..(o + 1) * self.n_in], x) + self.b[o]);
        }
    }
}

fn layer_norm(n: &Norm, x: &[f32], y: &mut Vec<f32>) {
    let w = x.len() as f32;
    let mean = x.iter().sum::<f32>() / w;
    let var = x.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / w;
    let inv = 1.0 / (var + 1e-5).sqrt();
    y.clear();
    for i in 0..x.len() {
        y.push((x[i] - mean) * inv * n.g[i] + n.b[i]);
    }
}

impl Net {
    pub fn load(path: impl AsRef<Path>) -> io::Result<Net> {
        let path = path.as_ref();
        let (mut t, meta) = read_safetensors(path)?;
        if meta.get("format").map(String::as_str) != Some(FORMAT) {
            return Err(bad(format!("{}: not a {FORMAT} file (metadata format = {:?})", path.display(), meta.get("format"))));
        }
        let want = |k: &str, v: usize| -> io::Result<()> {
            let got = meta.get(k).and_then(|s| s.parse::<usize>().ok());
            if got != Some(v) {
                return Err(bad(format!("{}: metadata {k} = {got:?}, this build needs {v}", path.display())));
            }
            Ok(())
        };
        want("encoder_version", ENCODER_VERSION as usize)?;
        want("d_dense", D_DENSE)?;
        want("n_card_rows", N_CARD_ROWS)?;
        want("n_actions", N_STEP_IDS)?;
        let width: usize = meta.get("width").and_then(|s| s.parse().ok()).ok_or_else(|| bad("metadata width"))?;
        let nblocks: usize = meta.get("blocks").and_then(|s| s.parse().ok()).ok_or_else(|| bad("metadata blocks"))?;
        let head: usize = meta.get("head").and_then(|s| s.parse().ok()).unwrap_or(64);

        let mut take = |name: &str, shape: &[usize]| -> io::Result<Vec<f32>> {
            let x = t.remove(name).ok_or_else(|| bad(format!("missing tensor {name}")))?;
            if x.shape != shape {
                return Err(bad(format!("{name}: shape {:?}, expected {shape:?}", x.shape)));
            }
            Ok(x.data)
        };
        let mut lin = |name: &str, n_in: usize, n_out: usize| -> io::Result<Linear> {
            Ok(Linear { w: take(&format!("{name}.weight"), &[n_out, n_in])?, b: take(&format!("{name}.bias"), &[n_out])?, n_in, n_out })
        };
        let dense = lin("stem_dense", D_DENSE, width)?;
        let mut dense_t = vec![0.0f32; D_DENSE * width];
        for o in 0..width {
            for i in 0..D_DENSE {
                dense_t[i * width + o] = dense.w[o * D_DENSE + i];
            }
        }
        let mut blocks = Vec::new();
        for i in 0..nblocks {
            blocks.push(Block {
                ln: Norm { g: Vec::new(), b: Vec::new() },
                fc1: lin(&format!("blocks.{i}.fc1"), width, width)?,
                fc2: lin(&format!("blocks.{i}.fc2"), width, width)?,
            });
        }
        let policy = lin("policy", width, N_STEP_IDS)?;
        let v1 = lin("value1", width, head)?;
        let v2 = lin("value2", head, MAX_PLAYERS)?;
        let s1 = lin("score1", width, head)?;
        let s2 = lin("score2", head, MAX_PLAYERS)?;
        drop(lin);
        let cards = take("stem_cards.weight", &[N_CARD_ROWS, width])?;
        let mut norm = |name: &str| -> io::Result<Norm> {
            Ok(Norm { g: take(&format!("{name}.weight"), &[width])?, b: take(&format!("{name}.bias"), &[width])? })
        };
        for (i, b) in blocks.iter_mut().enumerate() {
            b.ln = norm(&format!("blocks.{i}.ln"))?;
        }
        let ln_f = norm("ln_f")?;
        Ok(Net {
            width,
            label: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            scale: encode::scales(),
            dense_t,
            dense_b: dense.b,
            cards,
            blocks,
            ln_f,
            policy,
            v1,
            v2,
            s1,
            s2,
        })
    }

    /// Trunk output `z` for an observation.
    /// `h += Σ dense[i]·scale[i]·dense_t[i] + Σ cards[c]` over the nonzero
    /// features, each element summed in the same order with the same
    /// roundings as one `axpy` per feature (bit-identical), but a 64-wide
    /// slice of `h` at a time, held in registers across all the features.
    fn stem(&self, o: &Obs, h: &mut [f32], terms: &mut Vec<(f32, u32)>) {
        let w = self.width;
        terms.clear();
        for (i, &x) in o.dense.iter().enumerate() {
            if x != 0 {
                terms.push((x as f32 * self.scale[i], i as u32));
            }
        }
        let n_dense = terms.len();
        for &c in &o.cards {
            if c != CARD_PAD {
                terms.push((1.0, c as u32));
            }
        }
        const C: usize = 64;
        if w % C != 0 {
            for (k, &(a, r)) in terms.iter().enumerate() {
                let r = r as usize;
                let tab = if k < n_dense { &self.dense_t } else { &self.cards };
                axpy(h, a, &tab[r * w..(r + 1) * w]);
            }
            return;
        }
        for c0 in (0..w).step_by(C) {
            let mut acc = [0.0f32; C];
            acc.copy_from_slice(&h[c0..c0 + C]);
            for &(a, r) in &terms[..n_dense] {
                let row: &[f32; C] = self.dense_t[r as usize * w + c0..][..C].try_into().unwrap();
                for j in 0..C {
                    acc[j] += a * row[j];
                }
            }
            for &(a, r) in &terms[n_dense..] {
                let row: &[f32; C] = self.cards[r as usize * w + c0..][..C].try_into().unwrap();
                for j in 0..C {
                    acc[j] += a * row[j];
                }
            }
            h[c0..c0 + C].copy_from_slice(&acc);
        }
    }

    fn trunk(&self, o: &Obs, sc: &mut Scratch) {
        sc.h.clear();
        sc.h.extend_from_slice(&self.dense_b);
        self.stem(o, &mut sc.h, &mut sc.terms);
        for v in sc.h.iter_mut() {
            *v = v.max(0.0);
        }
        for b in &self.blocks {
            layer_norm(&b.ln, &sc.h, &mut sc.t);
            b.fc1.forward(&sc.t, &mut sc.u);
            for v in sc.u.iter_mut() {
                *v = v.max(0.0);
            }
            b.fc2.forward(&sc.u, &mut sc.t);
            for (hi, ti) in sc.h.iter_mut().zip(&sc.t) {
                *hi += ti;
            }
        }
        layer_norm(&self.ln_f, &sc.h, &mut sc.z);
        for v in sc.z.iter_mut() {
            *v = v.max(0.0);
        }
    }

    /// Evaluate the position for `mover`, whose legal steps are `legal`.
    pub fn evaluate(&self, s: &crate::GameState, mover: Seat, legal: &[Step], sc: &mut Scratch) -> Eval {
        let o = encode::encode(s, mover);
        self.evaluate_obs(&o, s.n(), mover, legal, sc)
    }

    pub fn evaluate_obs(&self, o: &Obs, n: u8, mover: Seat, legal: &[Step], sc: &mut Scratch) -> Eval {
        let ids: Vec<u16> = legal.iter().map(|&st| encode::rel_action_id(st, mover, n)).collect();
        let (priors, rv, rs) = self.evaluate_ids(o, n, &ids, sc);
        let mut value = [0.0f32; MAX_PLAYERS];
        let mut score = [0.0f32; MAX_PLAYERS];
        for r in 0..n as usize {
            value[encode::abs(r, mover, n)] = rv[r];
            score[encode::abs(r, mover, n)] = rs[r];
        }
        Eval { priors, value, score }
    }

    /// Priors over the policy ids `ids`, and value / score per *relative* seat.
    pub fn evaluate_ids(&self, o: &Obs, n: u8, ids: &[u16], sc: &mut Scratch) -> (Vec<f32>, [f32; MAX_PLAYERS], [f32; MAX_PLAYERS]) {
        self.trunk(o, sc);
        let w = self.width;
        let mut logits: Vec<f32> = ids
            .iter()
            .map(|&id| {
                let id = id as usize;
                dot(&self.policy.w[id * w..(id + 1) * w], &sc.z) + self.policy.b[id]
            })
            .collect();
        let m = logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let mut sum = 0.0;
        for l in logits.iter_mut() {
            *l = (*l - m).exp();
            sum += *l;
        }
        for l in logits.iter_mut() {
            *l /= sum;
        }
        // Value: softmax over the seats in the game.
        self.v1.forward(&sc.z, &mut sc.u);
        for v in sc.u.iter_mut() {
            *v = v.max(0.0);
        }
        self.v2.forward(&sc.u, &mut sc.t);
        let nn = n as usize;
        let vm = sc.t[..nn].iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let mut value = [0.0f32; MAX_PLAYERS];
        let mut vs = 0.0;
        for r in 0..nn {
            value[r] = (sc.t[r] - vm).exp();
            vs += value[r];
        }
        for r in 0..nn {
            value[r] /= vs;
        }
        self.s1.forward(&sc.z, &mut sc.u);
        for v in sc.u.iter_mut() {
            *v = v.max(0.0);
        }
        self.s2.forward(&sc.u, &mut sc.t);
        let mut score = [0.0f32; MAX_PLAYERS];
        for r in 0..nn {
            score[r] = sc.t[r] * 100.0;
        }
        (logits, value, score)
    }
}

/// Per-thread buffers for `Net::evaluate`.
#[derive(Default)]
pub struct Scratch {
    h: Vec<f32>,
    t: Vec<f32>,
    u: Vec<f32>,
    z: Vec<f32>,
    terms: Vec<(f32, u32)>,
}

// ---------------------------------------------------------------------------
// Batched inference (IMPROVEMENT-PLAN I7)
// ---------------------------------------------------------------------------
//
// `evaluate_batch` computes what `evaluate` computes, for many positions at
// once. The sparse parts stay per item and are the *same* code as the scalar
// path (encode, the dense/card stem as row sums, the legal policy rows as dot
// products); the dense W×W layers and the value/score heads become one GEMM per
// layer over the whole batch, through Accelerate's `cblas_sgemm` on macOS (AMX)
// and a portable loop elsewhere. Results match `evaluate` to float rounding
// (GEMM sums in a different order); `tests/nn_batch.rs` holds it to 1e-5.
//
// How a search would use it. `evaluate` is called once per leaf, so a single
// `Search` produces batches of 1 and gains nothing. Two ways to make batches:
//
// 1. Many games per thread (output-identical up to float rounding): each
//    thread steps G independent searches as resumable state machines. Each
//    runs until it needs a leaf evaluation and parks it; when all G are parked
//    the thread calls `evaluate_batch` once and resumes each with its result.
//    Only a parity check is needed, no arena. Wants from `Search`:
//    `fn advance(&mut self) -> Pending` returning `NeedEval { state, mover,
//    legal }` or `Done(step)`, and `fn supply(&mut self, Eval)` to resume.
// 2. Leaf batching inside one search: descend K times before evaluating,
//    adding a virtual loss to every node on each path so the K descents
//    diverge; evaluate the K leaves in one call; expand and back up each,
//    removing the virtual loss. Changes play (later descents see stale
//    statistics), so it needs an arena (Tier 2), and K stays small (8-16).
//
// Throughput: `bench --nn` (single-threaded evals/s per batch size).

#[cfg(target_os = "macos")]
mod accelerate {
    //! Apple's BLAS, linked as a framework: one `extern` block against a
    //! stable C ABI, no build script (as `rs/src/net.rs`).
    #[link(name = "Accelerate", kind = "framework")]
    extern "C" {
        #[allow(clippy::too_many_arguments)]
        pub fn cblas_sgemm(
            order: i32,
            transa: i32,
            transb: i32,
            m: i32,
            n: i32,
            k: i32,
            alpha: f32,
            a: *const f32,
            lda: i32,
            b: *const f32,
            ldb: i32,
            beta: f32,
            c: *mut f32,
            ldc: i32,
        );
    }
    pub const ROW_MAJOR: i32 = 101;
    pub const NO_TRANS: i32 = 111;
    pub const TRANS: i32 = 112;
}

/// `Y[m×n] = X[m×k] · Wᵀ + b`, with `W` as `[n][k]` row-major (a `Linear`).
fn linear_batch(l: &Linear, m: usize, x: &[f32], y: &mut Vec<f32>) {
    let (k, n) = (l.n_in, l.n_out);
    assert!(x.len() >= m * k && l.w.len() == n * k);
    y.clear();
    for _ in 0..m {
        y.extend_from_slice(&l.b);
    }
    if m == 0 {
        return;
    }
    #[cfg(target_os = "macos")]
    // SAFETY: X is m×k (stride k), W is n×k (stride k), Y is m×n (stride n),
    // all in bounds by the assert above and y.len() == m*n.
    unsafe {
        accelerate::cblas_sgemm(
            accelerate::ROW_MAJOR,
            accelerate::NO_TRANS,
            accelerate::TRANS,
            m as i32,
            n as i32,
            k as i32,
            1.0,
            x.as_ptr(),
            k as i32,
            l.w.as_ptr(),
            k as i32,
            1.0,
            y.as_mut_ptr(),
            n as i32,
        );
    }
    #[cfg(not(target_os = "macos"))]
    for r in 0..m {
        let xr = &x[r * k..(r + 1) * k];
        for o in 0..n {
            y[r * n + o] += dot(&l.w[o * k..(o + 1) * k], xr);
        }
    }
}

/// `layer_norm` into a preallocated row (same arithmetic).
fn layer_norm_row(n: &Norm, x: &[f32], y: &mut [f32]) {
    let w = x.len() as f32;
    let mean = x.iter().sum::<f32>() / w;
    let var = x.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / w;
    let inv = 1.0 / (var + 1e-5).sqrt();
    for i in 0..x.len() {
        y[i] = (x[i] - mean) * inv * n.g[i] + n.b[i];
    }
}

fn relu_all(v: &mut [f32]) {
    for x in v.iter_mut() {
        *x = x.max(0.0);
    }
}

/// Buffers for `Net::evaluate_batch`, reused across calls (one per thread).
#[derive(Default)]
pub struct BatchScratch {
    h: Vec<f32>,
    t: Vec<f32>,
    u: Vec<f32>,
    z: Vec<f32>,
    v: Vec<f32>,
    ids: Vec<u16>,
    terms: Vec<(f32, u32)>,
}

impl Net {
    /// A randomly initialised net of the given shape, for tests and benches
    /// (`Net::load` is the only way real weights get in). Deterministic in
    /// `seed`; weights ~U(±1/√fan_in) so activations stay O(1).
    pub fn random(width: usize, nblocks: usize, head: usize, seed: u64) -> Net {
        use rand::{Rng, SeedableRng};
        let mut rng = rand::rngs::SmallRng::seed_from_u64(seed);
        let mut vec = |n: usize, a: f32| -> Vec<f32> { (0..n).map(|_| rng.gen_range(-a..a)).collect() };
        let lin = |vec: &mut dyn FnMut(usize, f32) -> Vec<f32>, n_in: usize, n_out: usize| Linear {
            w: vec(n_in * n_out, 1.0 / (n_in as f32).sqrt()),
            b: vec(n_out, 0.1),
            n_in,
            n_out,
        };
        let norm = |vec: &mut dyn FnMut(usize, f32) -> Vec<f32>| Norm {
            g: vec(width, 0.2).into_iter().map(|x| 1.0 + x).collect(),
            b: vec(width, 0.1),
        };
        let dense = lin(&mut vec, D_DENSE, width);
        let mut blocks = Vec::new();
        for _ in 0..nblocks {
            let ln = norm(&mut vec);
            let fc1 = lin(&mut vec, width, width);
            let fc2 = lin(&mut vec, width, width);
            blocks.push(Block { ln, fc1, fc2 });
        }
        let ln_f = norm(&mut vec);
        let policy = lin(&mut vec, width, N_STEP_IDS);
        let v1 = lin(&mut vec, width, head);
        let v2 = lin(&mut vec, head, MAX_PLAYERS);
        let s1 = lin(&mut vec, width, head);
        let s2 = lin(&mut vec, head, MAX_PLAYERS);
        let cards = vec(N_CARD_ROWS * width, 0.1);
        let mut dense_t = vec![0.0f32; D_DENSE * width];
        for o in 0..width {
            for i in 0..D_DENSE {
                dense_t[i * width + o] = dense.w[o * D_DENSE + i];
            }
        }
        Net {
            width,
            label: format!("random-w{width}-b{nblocks}-s{seed}"),
            scale: encode::scales(),
            dense_t,
            dense_b: dense.b,
            cards,
            blocks,
            ln_f,
            policy,
            v1,
            v2,
            s1,
            s2,
        }
    }

    /// `evaluate` for each `(state, mover, legal)`, in one batched forward
    /// pass. Matches `evaluate` per item to float rounding.
    pub fn evaluate_batch(&self, items: &[(&crate::GameState, Seat, &[Step])], sc: &mut BatchScratch) -> Vec<Eval> {
        let obs: Vec<Obs> = items.iter().map(|&(s, m, _)| encode::encode(s, m)).collect();
        let refs: Vec<(&Obs, u8, Seat, &[Step])> =
            items.iter().zip(&obs).map(|(&(s, m, l), o)| (o, s.n(), m, l)).collect();
        self.evaluate_obs_batch(&refs, sc)
    }

    /// `evaluate_obs` for each `(obs, n_players, mover, legal)`, batched.
    pub fn evaluate_obs_batch(&self, items: &[(&Obs, u8, Seat, &[Step])], sc: &mut BatchScratch) -> Vec<Eval> {
        let w = self.width;
        let m = items.len();
        // Stem: per item, the same sparse row sums as `trunk`.
        sc.h.clear();
        sc.h.resize(m * w, 0.0);
        for (r, &(o, ..)) in items.iter().enumerate() {
            let h = &mut sc.h[r * w..(r + 1) * w];
            h.copy_from_slice(&self.dense_b);
            self.stem(o, h, &mut sc.terms);
        }
        relu_all(&mut sc.h);
        // Residual blocks: one GEMM per layer over the batch.
        sc.z.clear();
        sc.z.resize(m * w, 0.0);
        for b in &self.blocks {
            for r in 0..m {
                layer_norm_row(&b.ln, &sc.h[r * w..(r + 1) * w], &mut sc.z[r * w..(r + 1) * w]);
            }
            linear_batch(&b.fc1, m, &sc.z, &mut sc.u);
            relu_all(&mut sc.u);
            linear_batch(&b.fc2, m, &sc.u, &mut sc.t);
            for (hi, ti) in sc.h.iter_mut().zip(&sc.t) {
                *hi += ti;
            }
        }
        for r in 0..m {
            layer_norm_row(&self.ln_f, &sc.h[r * w..(r + 1) * w], &mut sc.z[r * w..(r + 1) * w]);
        }
        relu_all(&mut sc.z);
        // Value and score heads, batched: outputs are [m][MAX_PLAYERS].
        linear_batch(&self.v1, m, &sc.z, &mut sc.u);
        relu_all(&mut sc.u);
        linear_batch(&self.v2, m, &sc.u, &mut sc.v);
        linear_batch(&self.s1, m, &sc.z, &mut sc.u);
        relu_all(&mut sc.u);
        linear_batch(&self.s2, m, &sc.u, &mut sc.t);
        let mut out = Vec::with_capacity(m);
        for (r, &(_, n, mover, legal)) in items.iter().enumerate() {
            let z = &sc.z[r * w..(r + 1) * w];
            // Policy: only the legal rows, as in `evaluate_ids`.
            sc.ids.clear();
            sc.ids.extend(legal.iter().map(|&st| encode::rel_action_id(st, mover, n)));
            let mut priors: Vec<f32> = sc
                .ids
                .iter()
                .map(|&id| {
                    let id = id as usize;
                    dot(&self.policy.w[id * w..(id + 1) * w], z) + self.policy.b[id]
                })
                .collect();
            let mx = priors.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
            let mut sum = 0.0;
            for l in priors.iter_mut() {
                *l = (*l - mx).exp();
                sum += *l;
            }
            for l in priors.iter_mut() {
                *l /= sum;
            }
            let nn = n as usize;
            let vt = &sc.v[r * MAX_PLAYERS..r * MAX_PLAYERS + nn];
            let st = &sc.t[r * MAX_PLAYERS..r * MAX_PLAYERS + nn];
            let vm = vt.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
            let mut rv = [0.0f32; MAX_PLAYERS];
            let mut vs = 0.0;
            for i in 0..nn {
                rv[i] = (vt[i] - vm).exp();
                vs += rv[i];
            }
            let mut value = [0.0f32; MAX_PLAYERS];
            let mut score = [0.0f32; MAX_PLAYERS];
            for i in 0..nn {
                let a = encode::abs(i, mover, n);
                value[a] = rv[i] / vs;
                score[a] = st[i] * 100.0;
            }
            out.push(Eval { priors, value, score });
        }
        out
    }
}

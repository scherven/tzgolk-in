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
    fn trunk(&self, o: &Obs, sc: &mut Scratch) {
        let w = self.width;
        sc.h.clear();
        sc.h.extend_from_slice(&self.dense_b);
        for (i, &x) in o.dense.iter().enumerate() {
            if x != 0 {
                let a = x as f32 * self.scale[i];
                axpy(&mut sc.h, a, &self.dense_t[i * w..(i + 1) * w]);
            }
        }
        for &c in &o.cards {
            if c != CARD_PAD {
                let r = c as usize;
                axpy(&mut sc.h, 1.0, &self.cards[r * w..(r + 1) * w]);
            }
        }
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
}

//! Network inference from weights written by `selfplay/train/export.py`
//! (safetensors). No Python at play time. Batched through Accelerate's
//! `cblas_sgemm` (macOS).
//!
//! Architecture (must match `train/model.py`, which owns the definition):
//!
//! ```text
//! x      = obs * obs_scale                       (d_obs)
//! h      = relu(stem(x) + Σ sparse[id] + style[k])   (W; the sum only if
//!          n_sparse > 0; style[k] only in nets with a style.weight table,
//!          k = the style slot asked for, 0 = the main style)
//! block  : h = h + fc2(relu(fc1(LN(h))))         (x blocks)
//! z      = relu(LN_f(h))
//! policy = policy(z)                             (n_actions logits)
//!        + act_q(z) · act2(relu(act1(f * action_scale)))
//!                                                 (per legal action with features
//!                                                  f, only if d_action > 0)
//! value  = value2(relu(value1(z)))               (max_players: final score / score_scale
//!                                                 per seat relative to the mover; when
//!                                                 `residual` = 1 this is the remainder
//!                                                 over the game's baseline, which the
//!                                                 caller adds: see search.rs)
//! ```
//!
//! The trainer has more heads (the hidden-information critic and the
//! auxiliary heads). They are not exported: play needs only the policy and
//! the public value.

use crate::game::{Entities, Game, Spec};
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

pub const FORMAT: &str = "selfplay-mlp";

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
    /// [out][in], row-major (PyTorch layout).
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
    pub label: String,
    pub width: usize,
    pub n_actions: usize,
    pub max_players: usize,
    pub d_obs: usize,
    pub score_scale: f32,
    /// The value head predicts a residual on top of the game's baseline.
    pub residual: bool,
    /// How the game must ask this net for its decisions (`Game::set_mode`).
    pub mode: u8,
    pub meta: BTreeMap<String, String>,
    scale: Vec<f32>,
    stem: Linear,
    blocks: Vec<Block>,
    ln_f: Norm,
    policy: Linear,
    v1: Linear,
    v2: Linear,
    /// Embedding rows, n_sparse x width (if the game has a sparse input).
    sparse: Option<Vec<f32>>,
    act: Option<ActHead>,
    /// Style slot embeddings, n_styles x width (selfplay/LEAGUE.md D3).
    style: Option<Vec<f32>>,
    pub n_styles: usize,
    /// Entity encoder (see `game::Entities`), until `fold_entities` applies it
    /// to a table: it is folded into `sparse`, the stem bias and `act_ent`.
    ent: Option<EntityEncoder>,
    /// Per action id: the entity term added to the action head's first layer
    /// (n_actions x head), after folding.
    act_ent: Option<Vec<f32>>,
    /// Ids carry no free per-id vectors (a net for entities it never saw).
    no_ids: bool,
}

/// enc(row) = relu(ent1 · row);  sparse id (row, slot) += ent_out[slot] · enc;
/// every state += ent_ctx · enc(context row);  action (row) += ent_act · enc
/// in the action head's first layer. A table wider than `ent1` was trained on
/// (entity features appended since) is read up to `ent1`'s width.
struct EntityEncoder {
    e1: Linear,
    out: Linear,
    ctx: Linear,
    act: Option<Linear>,
}

/// Scores legal actions from their features (pointer-style policy term).
struct ActHead {
    q: Linear,
    a1: Linear,
    a2: Linear,
    scale: Vec<f32>,
}

/// Work buffers for one batch size (reused across calls).
#[derive(Default)]
pub struct Scratch {
    x: Vec<f32>,
    h: Vec<f32>,
    t: Vec<f32>,
    u: Vec<f32>,
    z: Vec<f32>,
    vh: Vec<f32>,
    obs: Vec<u8>,
    sp: Vec<u32>,
    sp_off: Vec<usize>,
    af: Vec<u8>,
    ax: Vec<f32>,
    a1: Vec<f32>,
    a2: Vec<f32>,
    q: Vec<f32>,
}

/// y[B][out] += x[B][in] · w[out][in]ᵀ without a BLAS (Linux, Windows): with
/// AVX2 and FMA where the CPU has them (checked at run time, so one build runs
/// everywhere), else plain dot products the compiler vectorises.
#[cfg(any(not(target_os = "macos"), feature = "portable", test))]
fn portable_gemm(x: &[f32], w: &[f32], batch: usize, n_in: usize, n_out: usize, y: &mut [f32]) {
    assert!(x.len() >= batch * n_in && w.len() >= n_out * n_in && y.len() >= batch * n_out);
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
        // SAFETY: the features were just checked, and the lengths above.
        unsafe { avx2::gemm(x, w, batch, n_in, n_out, y) };
        return;
    }
    for (o, wr) in w.chunks_exact(n_in).take(n_out).enumerate() {
        for bi in 0..batch {
            y[bi * n_out + o] += dot(&x[bi * n_in..(bi + 1) * n_in], wr);
        }
    }
}

/// Dot product with 8 independent accumulators, which the compiler vectorises.
fn dot(x: &[f32], w: &[f32]) -> f32 {
    let mut acc = [0f32; 8];
    let (xc, wc) = (x.chunks_exact(8), w.chunks_exact(8));
    let tail: f32 = xc.remainder().iter().zip(wc.remainder()).map(|(a, b)| a * b).sum();
    for (a, b) in xc.zip(wc) {
        for k in 0..8 {
            acc[k] += a[k] * b[k];
        }
    }
    acc.iter().sum::<f32>() + tail
}

#[cfg(all(target_arch = "x86_64", any(not(target_os = "macos"), feature = "portable", test)))]
mod avx2 {
    use std::arch::x86_64::*;

    /// `portable_gemm` with AVX2 and FMA: four outputs at a time, each group's
    /// weights used for the whole batch while they are in the L1 cache.
    ///
    /// # Safety
    /// The CPU must have AVX2 and FMA, and the slices must hold
    /// batch x n_in, n_out x n_in and batch x n_out numbers.
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn gemm(x: &[f32], w: &[f32], batch: usize, n_in: usize, n_out: usize, y: &mut [f32]) {
        let mut o = 0;
        while o + 4 <= n_out {
            let wp: [*const f32; 4] = std::array::from_fn(|k| w.as_ptr().add((o + k) * n_in));
            for bi in 0..batch {
                let xr = x.as_ptr().add(bi * n_in);
                let mut a = [_mm256_setzero_ps(); 4];
                let mut b = [_mm256_setzero_ps(); 4];
                let mut i = 0;
                while i + 16 <= n_in {
                    let x0 = _mm256_loadu_ps(xr.add(i));
                    let x1 = _mm256_loadu_ps(xr.add(i + 8));
                    for k in 0..4 {
                        a[k] = _mm256_fmadd_ps(x0, _mm256_loadu_ps(wp[k].add(i)), a[k]);
                        b[k] = _mm256_fmadd_ps(x1, _mm256_loadu_ps(wp[k].add(i + 8)), b[k]);
                    }
                    i += 16;
                }
                let yr = y.as_mut_ptr().add(bi * n_out + o);
                for k in 0..4 {
                    let mut lanes = [0f32; 8];
                    _mm256_storeu_ps(lanes.as_mut_ptr(), _mm256_add_ps(a[k], b[k]));
                    let mut s: f32 = lanes.iter().sum();
                    for j in i..n_in {
                        s += *xr.add(j) * *wp[k].add(j);
                    }
                    *yr.add(k) += s;
                }
            }
            o += 4;
        }
        for o in o..n_out {
            for bi in 0..batch {
                y[bi * n_out + o] += super::dot(&x[bi * n_in..(bi + 1) * n_in], &w[o * n_in..(o + 1) * n_in]);
            }
        }
    }
}

#[cfg(all(target_os = "macos", not(feature = "portable")))]
mod accelerate {
    //! Apple's BLAS, linked as a framework.
    pub const ROW_MAJOR: i32 = 101;
    pub const NO_TRANS: i32 = 111;
    pub const TRANS: i32 = 112;
    #[link(name = "Accelerate", kind = "framework")]
    extern "C" {
        #[allow(clippy::too_many_arguments)]
        pub fn cblas_sgemm(
            order: i32,
            trans_a: i32,
            trans_b: i32,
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
}

impl Linear {
    fn load(t: &mut BTreeMap<String, Tensor>, name: &str) -> io::Result<Linear> {
        let w = t.remove(&format!("{name}.weight")).ok_or_else(|| bad(format!("missing {name}.weight")))?;
        let b = t.remove(&format!("{name}.bias")).ok_or_else(|| bad(format!("missing {name}.bias")))?;
        if w.shape.len() != 2 || b.shape != [w.shape[0]] {
            return Err(bad(format!("{name}: shapes {:?} / {:?}", w.shape, b.shape)));
        }
        Ok(Linear { n_out: w.shape[0], n_in: w.shape[1], w: w.data, b: b.data })
    }

    /// Take `n_in` inputs: ones appended since the net was trained weigh zero.
    fn widen(&mut self, n_in: usize) {
        if self.n_in < n_in {
            let mut w = vec![0.0; self.n_out * n_in];
            for (new, old) in w.chunks_exact_mut(n_in).zip(self.w.chunks_exact(self.n_in)) {
                new[..self.n_in].copy_from_slice(old);
            }
            (self.w, self.n_in) = (w, n_in);
        }
    }

    /// y[B][out] = x[B][in] · Wᵀ + b
    fn forward(&self, x: &[f32], batch: usize, y: &mut Vec<f32>) {
        debug_assert_eq!(x.len(), batch * self.n_in);
        y.clear();
        for _ in 0..batch {
            y.extend_from_slice(&self.b);
        }
        #[cfg(all(target_os = "macos", not(feature = "portable")))]
        unsafe {
            accelerate::cblas_sgemm(
                accelerate::ROW_MAJOR,
                accelerate::NO_TRANS,
                accelerate::TRANS,
                batch as i32,
                self.n_out as i32,
                self.n_in as i32,
                1.0,
                x.as_ptr(),
                self.n_in as i32,
                self.w.as_ptr(),
                self.n_in as i32,
                1.0,
                y.as_mut_ptr(),
                self.n_out as i32,
            );
        }
        #[cfg(any(not(target_os = "macos"), feature = "portable"))]
        portable_gemm(x, &self.w, batch, self.n_in, self.n_out, y);
    }
}

impl Norm {
    fn load(t: &mut BTreeMap<String, Tensor>, name: &str) -> io::Result<Norm> {
        let g = t.remove(&format!("{name}.weight")).ok_or_else(|| bad(format!("missing {name}.weight")))?;
        let b = t.remove(&format!("{name}.bias")).ok_or_else(|| bad(format!("missing {name}.bias")))?;
        Ok(Norm { g: g.data, b: b.data })
    }

    /// Row-wise LayerNorm (eps 1e-5, as PyTorch's default).
    fn forward(&self, x: &[f32], width: usize, y: &mut Vec<f32>) {
        y.clear();
        for row in x.chunks_exact(width) {
            let w = width as f32;
            let mean = row.iter().sum::<f32>() / w;
            let var = row.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / w;
            let inv = 1.0 / (var + 1e-5).sqrt();
            for i in 0..width {
                y.push((row[i] - mean) * inv * self.g[i] + self.b[i]);
            }
        }
    }
}

fn relu(v: &mut [f32]) {
    for x in v {
        if *x < 0.0 {
            *x = 0.0;
        }
    }
}

impl Net {
    /// Load and check the file against this build's spec.
    pub fn load(path: impl AsRef<Path>, spec: &Spec) -> io::Result<Net> {
        let path = path.as_ref();
        let (mut t, meta) = read_safetensors(path)?;
        let p = path.display();
        if meta.get("format").map(String::as_str) != Some(FORMAT) {
            return Err(bad(format!("{p}: not a {FORMAT} file")));
        }
        let get = |k: &str| meta.get(k).cloned().unwrap_or_default();
        if get("game") != spec.game {
            return Err(bad(format!("{p}: a net for {:?}, this build is {:?}", get("game"), spec.game)));
        }
        for (k, v) in [("encoder_version", spec.encoder_version as usize), ("n_actions", spec.n_actions), ("max_players", spec.max_players)] {
            if get(k).parse::<usize>().ok() != Some(v) {
                return Err(bad(format!("{p}: {k} = {:?}, this build needs {v}", get(k))));
            }
        }
        // Optional inputs: absent in the metadata means 0 (nets from before they
        // existed). A game may append dense and action inputs: an older net
        // loads with zero weights on them (`Linear::widen`).
        for (k, v, grows) in [("n_sparse", spec.n_sparse, false), ("d_action", spec.d_action, true), ("d_obs", spec.d_obs, true)] {
            let have = meta.get(k).map_or(Some(0), |s| s.parse::<usize>().ok());
            if !have.is_some_and(|h| h == v || grows && 0 < h && h < v) {
                return Err(bad(format!("{p}: {k} = {:?}, this build needs {v}", meta.get(k))));
            }
        }
        let n_blocks: usize = get("blocks").parse().map_err(|_| bad(format!("{p}: no blocks in metadata")))?;
        let mut stem = Linear::load(&mut t, "stem")?;
        stem.widen(spec.d_obs);
        let mut blocks = Vec::new();
        for i in 0..n_blocks {
            blocks.push(Block {
                ln: Norm::load(&mut t, &format!("blocks.{i}.ln"))?,
                fc1: Linear::load(&mut t, &format!("blocks.{i}.fc1"))?,
                fc2: Linear::load(&mut t, &format!("blocks.{i}.fc2"))?,
            });
        }
        let width = stem.n_out;
        let ent = if t.contains_key("ent1.weight") {
            Some(EntityEncoder {
                e1: Linear::load(&mut t, "ent1")?,
                out: Linear::load(&mut t, "ent_out")?,
                ctx: Linear::load(&mut t, "ent_ctx")?,
                act: if t.contains_key("ent_act.weight") { Some(Linear::load(&mut t, "ent_act")?) } else { None },
            })
        } else {
            None
        };
        let no_ids = ent.is_some() && !t.contains_key("sparse.weight");
        let sparse = if spec.n_sparse > 0 && no_ids {
            Some(vec![0.0; spec.n_sparse * width])
        } else if spec.n_sparse > 0 {
            let e = t.remove("sparse.weight").ok_or_else(|| bad(format!("{p}: missing sparse.weight")))?;
            if e.shape != [spec.n_sparse, width] {
                return Err(bad(format!("{p}: sparse.weight is {:?}, needs [{}, {width}]", e.shape, spec.n_sparse)));
            }
            Some(e.data)
        } else {
            None
        };
        let act = if spec.d_action > 0 {
            let mut h = ActHead { q: Linear::load(&mut t, "act_q")?, a1: Linear::load(&mut t, "act1")?, a2: Linear::load(&mut t, "act2")?, scale: spec.action_scale.clone() };
            h.a1.widen(spec.d_action);
            if h.a1.n_in != spec.d_action || h.q.n_in != width || h.q.n_out != h.a2.n_out || h.scale.len() != spec.d_action {
                return Err(bad(format!("{p}: action head shapes don't match the spec")));
            }
            Some(h)
        } else {
            None
        };
        let style = t.remove("style.weight");
        if let Some(s) = &style {
            if s.shape.len() != 2 || s.shape[1] != width {
                return Err(bad(format!("{p}: style.weight is {:?}, needs [K, {width}]", s.shape)));
            }
        }
        let net = Net {
            sparse,
            act,
            ent,
            act_ent: None,
            no_ids,
            n_styles: style.as_ref().map_or(0, |s| s.shape[0]),
            style: style.map(|s| s.data),
            label: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            width: stem.n_out,
            n_actions: spec.n_actions,
            max_players: spec.max_players,
            d_obs: spec.d_obs,
            score_scale: spec.score_scale,
            residual: get("residual") == "1",
            mode: get("mode").parse().unwrap_or(0),
            scale: spec.obs_scale.clone(),
            ln_f: Norm::load(&mut t, "ln_f")?,
            policy: Linear::load(&mut t, "policy")?,
            v1: Linear::load(&mut t, "value1")?,
            v2: Linear::load(&mut t, "value2")?,
            stem,
            blocks,
            meta,
        };
        if net.stem.n_in != spec.d_obs || net.policy.n_out != spec.n_actions || net.v2.n_out != spec.max_players {
            return Err(bad(format!("{p}: tensor shapes don't match the spec")));
        }
        Ok(net)
    }

    /// `load`, then apply the game's entity table if the net has an entity
    /// encoder (every game binary should load nets this way).
    pub fn load_for<G: Game>(path: impl AsRef<Path>, spec: &Spec) -> io::Result<Net> {
        let mut net = Net::load(path.as_ref(), spec)?;
        if net.ent.is_some() {
            let e = G::entities().ok_or_else(|| bad(format!("{}: the net reads an entity table this game doesn't provide", path.as_ref().display())))?;
            net.fold_entities(&e)?;
        }
        Ok(net)
    }

    /// Whether the net has free per-id vectors (false: entity table only).
    pub fn uses_ids(&self) -> bool {
        !self.no_ids
    }

    /// Apply the entity encoder to a table (see `EntityEncoder`).
    pub fn fold_entities(&mut self, e: &Entities) -> io::Result<()> {
        let Some(enc) = self.ent.take() else { return Ok(()) };
        let n_in = enc.e1.n_in;
        if e.dim < n_in {
            return Err(bad(format!("entity table has {} features, the net was trained on {n_in}", e.dim)));
        }
        let x: Vec<f32> = (0..e.n_rows).flat_map(|r| e.rows[r * e.dim..r * e.dim + n_in].iter().copied()).collect();
        let mut h = Vec::new();
        enc.e1.forward(&x, e.n_rows, &mut h);
        relu(&mut h);
        let hd = enc.e1.n_out;
        let w = self.width;
        let div = e.sparse_div.max(1) as usize;
        if let Some(sp) = self.sparse.as_mut() {
            if enc.out.n_out != div * w {
                return Err(bad(format!("ent_out has {} outputs, needs {div} slots x {w}", enc.out.n_out)));
            }
            let mut o = Vec::new();
            enc.out.forward(&h, e.n_rows, &mut o);
            let n_ids = sp.len() / w;
            for id in 0..n_ids {
                let (row, slot) = (id / div, id % div);
                if row >= e.n_rows {
                    continue;
                }
                let src = &o[row * div * w + slot * w..row * div * w + (slot + 1) * w];
                for (a, b) in sp[id * w..(id + 1) * w].iter_mut().zip(src) {
                    *a += b;
                }
            }
        }
        if e.context_row < e.n_rows {
            let mut c = Vec::new();
            enc.ctx.forward(&h[e.context_row * hd..(e.context_row + 1) * hd], 1, &mut c);
            for (b, x) in self.stem.b.iter_mut().zip(&c) {
                *b += x;
            }
        }
        if let (Some(a), Some(head)) = (&enc.act, &self.act) {
            let ah = head.a1.n_out;
            if a.n_out != ah {
                return Err(bad(format!("ent_act has {} outputs, the action head {ah}", a.n_out)));
            }
            let mut o = Vec::new();
            a.forward(&h, e.n_rows, &mut o);
            let mut t = vec![0.0; self.n_actions * ah];
            for id in (e.action_offset as usize)..self.n_actions {
                let row = (id - e.action_offset as usize) / e.action_div.max(1) as usize;
                if row < e.n_rows {
                    t[id * ah..(id + 1) * ah].copy_from_slice(&o[row * ah..(row + 1) * ah]);
                }
            }
            self.act_ent = Some(t);
        }
        Ok(())
    }

    /// The shared trunk: `obs` rows (batch x d_obs bytes) and their sparse
    /// ids (`sp[off[i]..off[i+1]]` for row i) -> `sc.z` (batch x width).
    fn trunk(&self, obs: &[u8], sp: &[u32], off: &[usize], batch: usize, style: u8, sc: &mut Scratch) {
        let d = self.d_obs;
        let w = self.width;
        assert_eq!(obs.len(), batch * d);
        sc.x.clear();
        for row in obs.chunks_exact(d) {
            sc.x.extend(row.iter().zip(&self.scale).map(|(&b, &s)| b as f32 * s));
        }
        self.stem.forward(&sc.x, batch, &mut sc.h);
        if let Some(emb) = &self.sparse {
            for i in 0..batch {
                let h = &mut sc.h[i * w..(i + 1) * w];
                for &id in &sp[off[i]..off[i + 1]] {
                    for (x, e) in h.iter_mut().zip(&emb[id as usize * w..(id as usize + 1) * w]) {
                        *x += e;
                    }
                }
            }
        }
        if let Some(emb) = &self.style {
            let k = (style as usize).min(self.n_styles - 1);
            let e = &emb[k * w..(k + 1) * w];
            for h in sc.h.chunks_exact_mut(w) {
                for (x, y) in h.iter_mut().zip(e) {
                    *x += y;
                }
            }
        }
        relu(&mut sc.h);
        for b in &self.blocks {
            b.ln.forward(&sc.h, w, &mut sc.t);
            b.fc1.forward(&sc.t, batch, &mut sc.u);
            relu(&mut sc.u);
            b.fc2.forward(&sc.u, batch, &mut sc.t);
            for (h, t) in sc.h.iter_mut().zip(&sc.t) {
                *h += t;
            }
        }
        self.ln_f.forward(&sc.h, w, &mut sc.z);
        relu(&mut sc.z);
    }

    /// Evaluate a batch of games, each at a decision with legal ids
    /// `legal[i]`. Writes `logits`: one logit per legal action, row after
    /// row in the order of `legal` (row i starts at the sum of the earlier
    /// rows' lengths), and `value` (batch x max_players, final score per
    /// seat relative to the mover, in score units; when the net is
    /// `residual`, the remainder over the game's baseline).
    pub fn evaluate<G: Game>(&self, games: &[&G], legal: &[&[u16]], sc: &mut Scratch, logits: &mut Vec<f32>, value: &mut Vec<f32>) {
        self.evaluate_style(games, legal, 0, sc, logits, value)
    }

    /// `evaluate` in style slot `style` (0 = main; ignored by nets without
    /// style slots).
    pub fn evaluate_style<G: Game>(&self, games: &[&G], legal: &[&[u16]], style: u8, sc: &mut Scratch, logits: &mut Vec<f32>, value: &mut Vec<f32>) {
        let b = games.len();
        assert_eq!(legal.len(), b);
        assert!(self.ent.is_none(), "{}: entity net loaded without its table (use Net::load_for)", self.label);
        let d = self.d_obs;
        let mut obs = std::mem::take(&mut sc.obs);
        let mut sp = std::mem::take(&mut sc.sp);
        let mut off = std::mem::take(&mut sc.sp_off);
        obs.clear();
        obs.resize(b * d, 0);
        sp.clear();
        off.clear();
        off.push(0);
        for (i, g) in games.iter().enumerate() {
            g.encode(&mut obs[i * d..(i + 1) * d]);
            if self.sparse.is_some() {
                g.encode_sparse(&mut sp);
            }
            off.push(sp.len());
        }
        self.trunk(&obs, &sp, &off, b, style, sc);
        (sc.obs, sc.sp, sc.sp_off) = (obs, sp, off);

        self.v1.forward(&sc.z, b, &mut sc.vh);
        relu(&mut sc.vh);
        self.v2.forward(&sc.vh, b, value);
        for v in value.iter_mut() {
            *v *= self.score_scale;
        }

        // One logit per legal action, from its own row of the policy layer: a
        // decision has a few dozen legal actions out of thousands of ids.
        let (p, w) = (&self.policy, self.width);
        logits.clear();
        for (z, l) in sc.z.chunks_exact(w).zip(legal) {
            logits.extend(l.iter().map(|&a| p.b[a as usize] + dot(z, &p.w[a as usize * w..(a as usize + 1) * w])));
        }
        if let Some(h) = &self.act {
            let da = h.scale.len();
            let total = logits.len();
            sc.af.clear();
            sc.af.resize(total * da, 0);
            let mut o = 0;
            for (i, l) in legal.iter().enumerate() {
                games[i].action_features(l, &mut sc.af[o * da..(o + l.len()) * da]);
                o += l.len();
            }
            sc.ax.clear();
            for row in sc.af.chunks_exact(da) {
                sc.ax.extend(row.iter().zip(&h.scale).map(|(&x, &s)| x as f32 * s));
            }
            h.a1.forward(&sc.ax, total, &mut sc.a1);
            if let Some(ae) = &self.act_ent {
                let ah = h.a1.n_out;
                let mut o = 0;
                for l in legal {
                    for &id in l.iter() {
                        let src = &ae[id as usize * ah..(id as usize + 1) * ah];
                        for (x, y) in sc.a1[o * ah..(o + 1) * ah].iter_mut().zip(src) {
                            *x += y;
                        }
                        o += 1;
                    }
                }
            }
            relu(&mut sc.a1);
            h.a2.forward(&sc.a1, total, &mut sc.a2);
            h.q.forward(&sc.z, b, &mut sc.q);
            let hd = h.q.n_out;
            let mut o = 0;
            for (i, l) in legal.iter().enumerate() {
                let q = &sc.q[i * hd..(i + 1) * hd];
                for j in 0..l.len() {
                    let a = &sc.a2[(o + j) * hd..(o + j + 1) * hd];
                    logits[o + j] += q.iter().zip(a).map(|(x, y)| x * y).sum::<f32>();
                }
                o += l.len();
            }
        }
    }
}

/// Softmax of one row of legal-action logits at temperature `temp`, into `out`.
pub fn softmax(logits: &[f32], temp: f32, out: &mut Vec<f32>) {
    out.clear();
    let mx = logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let mut z = 0.0;
    for &l in logits {
        let e = ((l - mx) / temp).exp();
        out.push(e);
        z += e;
    }
    for p in out.iter_mut() {
        *p /= z;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The matrix kernel (whichever this CPU gets) against the definition,
    /// over sizes that hit every tail.
    #[test]
    fn gemm_matches_the_definition() {
        let mut s = 1u32;
        let mut r = || {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (s >> 16) as f32 / 65536.0 - 0.5
        };
        for (batch, n_in, n_out) in [(1, 1, 1), (3, 7, 5), (2, 16, 4), (5, 33, 9), (4, 256, 128), (1, 448, 256)] {
            let x: Vec<f32> = (0..batch * n_in).map(|_| r()).collect();
            let w: Vec<f32> = (0..n_out * n_in).map(|_| r()).collect();
            let y0: Vec<f32> = (0..batch * n_out).map(|_| r()).collect();
            let mut y = y0.clone();
            portable_gemm(&x, &w, batch, n_in, n_out, &mut y);
            for b in 0..batch {
                for o in 0..n_out {
                    let want: f64 = y0[b * n_out + o] as f64 + (0..n_in).map(|i| x[b * n_in + i] as f64 * w[o * n_in + i] as f64).sum::<f64>();
                    assert!((y[b * n_out + o] as f64 - want).abs() < 1e-4, "{batch}x{n_in}x{n_out} at {b},{o}: {} vs {want}", y[b * n_out + o]);
                }
            }
        }
    }
}

//! On-disk formats. Two kinds:
//!
//! **Training shard** (temporary; deleted after the PPO update). A directory
//! of flat little-endian arrays that numpy reads with `fromfile`, one file per
//! field, N = records, G = games, P = spec.max_players, A = aux count:
//!
//! | file | type | shape |
//! |---|---|---|
//! | obs.u8 | u8 | N x d_obs |
//! | hid.u8 | u8 | N x d_hidden |
//! | nlegal.u16 | u16 | N |
//! | legal.u16 | u16 | sum(nlegal) |
//! | act.u16 | u16 | N (index into the record's legal ids) |
//! | logp.f32 | f32 | N |
//! | game.u32 | u32 | N (game index within the shard) |
//! | mover.u8 | u8 | N (absolute seat) |
//! | kind.u8 | u8 | N |
//! | base.f32 | f32 | N x P (baseline, seats relative to the mover) |
//! | gscore.f32 | f32 | G x P (final score, absolute seats) |
//! | gaux.f32 | f32 | G x P x A (absolute seats) |
//! | gn.u8 | u8 | G (players) |
//!
//! Only when `spec.n_sparse > 0`: `nsp.u16` (N), `sp.u32` (sum nsp),
//! `nhsp.u16` (N), `hsp.u32` (sum nhsp): the sparse public and hidden ids.
//! Only when `spec.d_action > 0`: `afeat.u8` (sum(nlegal) x d_action), the
//! features of each legal action, aligned with `legal.u16`.
//! Always: `style.u8` (N), the style slot the record's seat played in (0 =
//! main; selfplay/LEAGUE.md D3).
//! Only in search-guided collection: `hastgt.u8` (N: 1 if the decision was
//! searched) and `target.f32` (sum(nlegal): the search's improved policy,
//! aligned with `legal.u16`; zeros where not searched).
//!
//! Records of one game appear in play order, so each (game, mover)
//! sequence is chronological.
//!
//! **Game log** (kept): `games.bin.zst`, a zstd stream of games:
//! `u64 deal, u8 n, u8 policy per seat x n, u64 tag, u32 n_actions,
//! u16 actions..., f32 score x n, f32 aux x n x A`. With the rules version
//! in the run's metadata, (deal, actions) replays the game exactly
//! (`runner::replay`). About 2 bytes per decision.

use crate::game::{Game, Spec};
use crate::runner::GameResult;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

/// Shard files are read once by the trainer and deleted seconds later. On
/// Windows they are marked temporary, so the cache manager keeps them in
/// memory instead of writing them to the SSD (hundreds of MB per iteration);
/// on macOS the trainer puts them on a RAM disk instead.
fn create_scratch(path: &Path) -> io::Result<File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.attributes(0x100); // FILE_ATTRIBUTE_TEMPORARY
    }
    o.open(path)
}

pub struct ShardWriter {
    dir: PathBuf,
    p: usize,
    files: Vec<BufWriter<File>>,
    /// Which files are real (optional ones may be /dev/null).
    real: Vec<bool>,
    pub records: u64,
    pub games: u32,
}

const SHARD_FILES: [&str; 13] =
    ["obs.u8", "hid.u8", "nlegal.u16", "legal.u16", "act.u16", "logp.f32", "game.u32", "mover.u8", "kind.u8", "base.f32", "gscore.f32", "gaux.f32", "gn.u8"];
const SPARSE_FILES: [&str; 4] = ["nsp.u16", "sp.u32", "nhsp.u16", "hsp.u32"];
const ACTION_FILES: [&str; 1] = ["afeat.u8"];
const TARGET_FILES: [&str; 2] = ["hastgt.u8", "target.f32"];
const F_STYLE: usize = 20;
// Indices of the optional files in `files`.
const F_NSP: usize = 13;
const F_AFEAT: usize = 17;
const F_TGT: usize = 18;

impl ShardWriter {
    pub fn create(dir: &Path, spec: &Spec) -> io::Result<ShardWriter> {
        Self::create_with(dir, spec, false)
    }

    /// `targets`: also write the search targets (search-guided collection).
    pub fn create_with(dir: &Path, spec: &Spec, targets: bool) -> io::Result<ShardWriter> {
        std::fs::create_dir_all(dir)?;
        let mut files = Vec::new();
        let mut names: Vec<&str> = SHARD_FILES.to_vec();
        // Keep the optional files' indices fixed: absent ones are /dev/null.
        names.extend(SPARSE_FILES.iter().map(|&f| if spec.n_sparse > 0 { f } else { "" }));
        names.extend(ACTION_FILES.iter().map(|&f| if spec.d_action > 0 { f } else { "" }));
        names.extend(TARGET_FILES.iter().map(|&f| if targets { f } else { "" }));
        names.push("style.u8");
        let real: Vec<bool> = names.iter().map(|f| !f.is_empty()).collect();
        for f in names {
            let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
            let file = if f.is_empty() { File::create(null)? } else { create_scratch(&dir.join(f))? };
            files.push(BufWriter::with_capacity(1 << 20, file));
        }
        Ok(ShardWriter { dir: dir.to_path_buf(), p: spec.max_players, files, real, records: 0, games: 0 })
    }

    pub fn add(&mut self, r: &GameResult) -> io::Result<()> {
        let g = self.games;
        for rec in &r.records {
            let f = &mut self.files;
            f[0].write_all(&rec.obs)?;
            f[1].write_all(&rec.hidden)?;
            f[2].write_all(&(rec.legal.len() as u16).to_le_bytes())?;
            for &a in &rec.legal {
                f[3].write_all(&a.to_le_bytes())?;
            }
            f[4].write_all(&rec.act.to_le_bytes())?;
            f[5].write_all(&rec.logp.to_le_bytes())?;
            f[6].write_all(&g.to_le_bytes())?;
            f[7].write_all(&[rec.mover])?;
            f[8].write_all(&[rec.kind])?;
            for &b in &rec.baseline {
                f[9].write_all(&b.to_le_bytes())?;
            }
            f[F_NSP].write_all(&(rec.sparse.len() as u16).to_le_bytes())?;
            for &x in &rec.sparse {
                f[F_NSP + 1].write_all(&x.to_le_bytes())?;
            }
            f[F_NSP + 2].write_all(&(rec.hsparse.len() as u16).to_le_bytes())?;
            for &x in &rec.hsparse {
                f[F_NSP + 3].write_all(&x.to_le_bytes())?;
            }
            f[F_AFEAT].write_all(&rec.afeat)?;
            f[F_TGT].write_all(&[!rec.target.is_empty() as u8])?;
            for i in 0..rec.legal.len() {
                f[F_TGT + 1].write_all(&rec.target.get(i).copied().unwrap_or(0.0).to_le_bytes())?;
            }
            f[F_STYLE].write_all(&[rec.style])?;
            self.records += 1;
        }
        let n = r.scores.len();
        let n_aux = r.aux.first().map_or(0, |a| a.len());
        for s in 0..self.p {
            let v = if s < n { r.scores[s] } else { 0.0 };
            self.files[10].write_all(&v.to_le_bytes())?;
        }
        for s in 0..self.p {
            for k in 0..n_aux {
                let v = if s < n { r.aux[s][k] } else { 0.0 };
                self.files[11].write_all(&v.to_le_bytes())?;
            }
        }
        self.files[12].write_all(&[n as u8])?;
        self.games += 1;
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<PathBuf> {
        for (f, &real) in self.files.iter_mut().zip(&self.real) {
            f.flush()?;
            if real {
                f.get_ref().sync_all()?;
            }
        }
        Ok(self.dir)
    }
}

pub struct GameLogWriter {
    z: zstd::stream::write::Encoder<'static, BufWriter<File>>,
    pub games: u64,
}

impl GameLogWriter {
    pub fn create(path: &Path) -> io::Result<GameLogWriter> {
        let f = BufWriter::new(File::create(path)?);
        Ok(GameLogWriter { z: zstd::stream::write::Encoder::new(f, 9)?, games: 0 })
    }

    pub fn add(&mut self, r: &GameResult) -> io::Result<()> {
        let z = &mut self.z;
        z.write_all(&r.setup.deal.to_le_bytes())?;
        // Per seat the policy index and the seat's mode (`Game::set_mode`):
        // policy in the low six bits and mode above while every mode is below
        // 4; otherwise the player count gets its top bit and each seat byte
        // holds policy in the low four bits and mode in the high four.
        let wide = r.setup.modes.iter().any(|&m| m >= 4);
        z.write_all(&[r.setup.n_players | if wide { 0x80 } else { 0 }])?;
        for (&p, &m) in r.setup.seat_policy.iter().zip(&r.setup.modes) {
            if wide {
                assert!(p < 16 && m < 16, "policy {p}, mode {m}");
                z.write_all(&[p | m << 4])?;
            } else {
                assert!(p < 64 && m < 4, "policy {p}, mode {m}");
                z.write_all(&[p | m << 6])?;
            }
        }
        z.write_all(&r.setup.tag.to_le_bytes())?;
        z.write_all(&(r.actions.len() as u32).to_le_bytes())?;
        for &a in &r.actions {
            z.write_all(&a.to_le_bytes())?;
        }
        for &s in &r.scores {
            z.write_all(&s.to_le_bytes())?;
        }
        for a in &r.aux {
            for &v in a {
                z.write_all(&v.to_le_bytes())?;
            }
        }
        self.games += 1;
        Ok(())
    }

    pub fn finish(self) -> io::Result<()> {
        let f = self.z.finish()?;
        let f = f.into_inner().map_err(|e| e.into_error())?;
        f.sync_all()
    }
}

/// One game read back from a game log.
#[derive(Clone, Debug)]
pub struct LoggedGame {
    pub deal: u64,
    pub n_players: u8,
    pub seat_policy: Vec<u8>,
    /// Per seat, how it was asked for its decisions (`Game::set_mode`).
    pub modes: Vec<u8>,
    pub tag: u64,
    pub actions: Vec<u16>,
    pub scores: Vec<f32>,
    pub aux: Vec<Vec<f32>>,
}

impl LoggedGame {
    /// The game before its first action, ready to replay `actions`.
    pub fn start<G: Game>(&self) -> G {
        let mut g = G::new(self.n_players, self.deal);
        for (s, &m) in self.modes.iter().enumerate() {
            g.set_mode(s as u8, m);
        }
        g
    }
}

/// Read every game of a game log (`n_aux` = spec.aux_names.len()).
pub fn read_game_log(path: &Path, n_aux: usize) -> io::Result<Vec<LoggedGame>> {
    let mut buf = Vec::new();
    zstd::stream::read::Decoder::new(File::open(path)?)?.read_to_end(&mut buf)?;
    let mut out = Vec::new();
    let mut i = 0;
    let take = |i: &mut usize, k: usize| -> io::Result<&[u8]> {
        if *i + k > buf.len() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "truncated game log"));
        }
        let s = &buf[*i..*i + k];
        *i += k;
        Ok(s)
    };
    while i < buf.len() {
        let deal = u64::from_le_bytes(take(&mut i, 8)?.try_into().unwrap());
        let n_byte = take(&mut i, 1)?[0];
        let (n, wide) = (n_byte & 0x7F, n_byte & 0x80 != 0);
        let seats = take(&mut i, n as usize)?;
        let (seat_policy, modes) = if wide {
            (seats.iter().map(|b| b & 15).collect(), seats.iter().map(|b| b >> 4).collect())
        } else {
            (seats.iter().map(|b| b & 63).collect(), seats.iter().map(|b| b >> 6).collect())
        };
        let tag = u64::from_le_bytes(take(&mut i, 8)?.try_into().unwrap());
        let na = u32::from_le_bytes(take(&mut i, 4)?.try_into().unwrap()) as usize;
        let actions = take(&mut i, na * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let f32s = |b: &[u8]| -> Vec<f32> { b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() };
        let scores = f32s(take(&mut i, n as usize * 4)?);
        let mut aux = Vec::new();
        for _ in 0..n {
            aux.push(f32s(take(&mut i, n_aux * 4)?));
        }
        out.push(LoggedGame { deal, n_players: n, seat_policy, modes, tag, actions, scores, aux });
    }
    Ok(out)
}

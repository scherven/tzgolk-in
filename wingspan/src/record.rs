//! Self-play records: fixed-size, little-endian, one per searched decision
//! (TRAINING.md §3).
//!
//! A shard is a bare sequence of records (no file header), so appending a game
//! is one `write_all` and a crash can only leave a torn tail, which `repair`
//! cuts off. Every record carries a magic number, the encoder version and its
//! game's id and length, so a reader can check any record on its own.
//!
//! ```text
//! off  size  field
//!   0     4  magic "WSR1"
//!   4     4  encoder_version
//!   8     8  game_uid
//!  16     2  ply            index of this record within its game
//!  18     2  n_in_game      records written for this game
//!  20     1  n_players
//!  21     1  mover          absolute seat
//!  22     2  n_cards
//!  24     2  n_pol
//!  26     2  sims           simulations behind the policy target
//!  28     4  root_value     search value for the mover (f32)
//!  32    20  win[5]         final win share, relative seats (f32)
//!  52    20  score[5]       final score, relative seats (f32)
//!  72   128  pol_id[64]     relative action ids (u16)
//! 200   128  pol_n[64]      visit counts (u16); every legal step is listed
//! 328   768  cards[384]     card rows (u16), CARD_PAD after n_cards
//! 1096 D     dense[D]       u8
//! ```

use crate::encode::{Obs, CARD_CAP, CARD_PAD, D_DENSE, ENCODER_VERSION};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub const MAGIC: u32 = u32::from_le_bytes(*b"WSR1");
pub const POL_CAP: usize = 64;
pub const OFF_POL_ID: usize = 72;
pub const OFF_POL_N: usize = OFF_POL_ID + 2 * POL_CAP;
pub const OFF_CARDS: usize = OFF_POL_N + 2 * POL_CAP;
pub const OFF_DENSE: usize = OFF_CARDS + 2 * CARD_CAP;
pub const RECORD_SIZE: usize = (OFF_DENSE + D_DENSE + 15) / 16 * 16;
pub const SHARD_EXT: &str = "wsr";

/// One decision before the game's result is known.
pub struct Pending {
    pub obs: Obs,
    pub n_players: u8,
    pub mover: u8,
    pub sims: u16,
    pub root_value: f32,
    /// (relative action id, visits), every legal step.
    pub policy: Vec<(u16, u32)>,
}

/// Serialize a finished game's records into one buffer.
pub fn encode_game(uid: u64, recs: &[Pending], win_abs: &[f32; 5], score_abs: &[u32; 5]) -> Vec<u8> {
    let mut out = vec![0u8; RECORD_SIZE * recs.len()];
    for (k, r) in recs.iter().enumerate() {
        let b = &mut out[k * RECORD_SIZE..(k + 1) * RECORD_SIZE];
        let n = r.n_players as usize;
        b[0..4].copy_from_slice(&MAGIC.to_le_bytes());
        b[4..8].copy_from_slice(&ENCODER_VERSION.to_le_bytes());
        b[8..16].copy_from_slice(&uid.to_le_bytes());
        b[16..18].copy_from_slice(&(k as u16).to_le_bytes());
        b[18..20].copy_from_slice(&(recs.len() as u16).to_le_bytes());
        b[20] = r.n_players;
        b[21] = r.mover;
        let nc = r.obs.cards.len().min(CARD_CAP);
        b[22..24].copy_from_slice(&(nc as u16).to_le_bytes());
        // Keep the most-visited steps if a decision ever has more than POL_CAP.
        let mut pol = r.policy.clone();
        if pol.len() > POL_CAP {
            pol.sort_by(|a, b| b.1.cmp(&a.1));
            pol.truncate(POL_CAP);
        }
        b[24..26].copy_from_slice(&(pol.len() as u16).to_le_bytes());
        b[26..28].copy_from_slice(&r.sims.to_le_bytes());
        b[28..32].copy_from_slice(&r.root_value.to_le_bytes());
        for rel in 0..5 {
            let (w, s) = if rel < n {
                let a = (r.mover as usize + rel) % n;
                (win_abs[a], score_abs[a] as f32)
            } else {
                (0.0, 0.0)
            };
            b[32 + 4 * rel..36 + 4 * rel].copy_from_slice(&w.to_le_bytes());
            b[52 + 4 * rel..56 + 4 * rel].copy_from_slice(&s.to_le_bytes());
        }
        for (i, &(id, visits)) in pol.iter().enumerate() {
            b[OFF_POL_ID + 2 * i..OFF_POL_ID + 2 * i + 2].copy_from_slice(&id.to_le_bytes());
            b[OFF_POL_N + 2 * i..OFF_POL_N + 2 * i + 2].copy_from_slice(&(visits.min(65535) as u16).to_le_bytes());
        }
        for i in 0..CARD_CAP {
            let c = if i < nc { r.obs.cards[i] } else { CARD_PAD };
            b[OFF_CARDS + 2 * i..OFF_CARDS + 2 * i + 2].copy_from_slice(&c.to_le_bytes());
        }
        b[OFF_DENSE..OFF_DENSE + D_DENSE].copy_from_slice(&r.obs.dense);
    }
    out
}

/// A probability target (e.g. an improved policy) as pseudo visit counts that
/// sum to `sims` (largest remainder; ties to the lower index), so it fits the
/// record's u16 `pol_n` field unchanged. Negative/NaN entries count as 0; an
/// all-zero input gives all-zero counts.
pub fn pseudo_visits(probs: &[f32], sims: u32) -> Vec<u32> {
    let p: Vec<f64> = probs.iter().map(|&x| if x.is_finite() && x > 0.0 { x as f64 } else { 0.0 }).collect();
    let total: f64 = p.iter().sum();
    if total <= 0.0 || probs.is_empty() {
        return vec![0; probs.len()];
    }
    let exact: Vec<f64> = p.iter().map(|x| x / total * sims as f64).collect();
    let mut out: Vec<u32> = exact.iter().map(|x| x.floor() as u32).collect();
    let mut left = sims.saturating_sub(out.iter().sum::<u32>());
    let mut order: Vec<usize> = (0..p.len()).collect();
    order.sort_by(|&a, &b| (exact[b] - exact[b].floor()).partial_cmp(&(exact[a] - exact[a].floor())).unwrap().then(a.cmp(&b)));
    for &i in order.iter().cycle() {
        if left == 0 {
            break;
        }
        out[i] += 1;
        left -= 1;
    }
    out
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

/// Header fields of one record.
pub struct Head {
    pub magic: u32,
    pub version: u32,
    pub uid: u64,
    pub ply: u16,
    pub n_in_game: u16,
}

pub fn head(b: &[u8]) -> Head {
    Head {
        magic: u32::from_le_bytes(b[0..4].try_into().unwrap()),
        version: u32::from_le_bytes(b[4..8].try_into().unwrap()),
        uid: u64::from_le_bytes(b[8..16].try_into().unwrap()),
        ply: u16_at(b, 16),
        n_in_game: u16_at(b, 18),
    }
}

pub fn shards(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == SHARD_EXT).unwrap_or(false)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Make a shard whole: cut a torn last record and a torn last game. Returns
/// (complete games, records) left in it.
pub fn repair(path: &Path) -> io::Result<(u64, u64)> {
    let mut f = OpenOptions::new().read(true).write(true).open(path)?;
    let len = f.metadata()?.len();
    let n_rec = len / RECORD_SIZE as u64;
    let mut buf = vec![0u8; RECORD_SIZE];
    // Walk the file game by game using each game's first record.
    let mut good = 0u64; // records in complete games
    let mut games = 0u64;
    let mut i = 0u64;
    while i < n_rec {
        f.seek(SeekFrom::Start(i * RECORD_SIZE as u64))?;
        f.read_exact(&mut buf)?;
        let h = head(&buf);
        if h.magic != MAGIC || h.ply != 0 || h.n_in_game == 0 {
            break;
        }
        let end = i + h.n_in_game as u64;
        if end > n_rec {
            break;
        }
        // Check the game's last record belongs to it.
        f.seek(SeekFrom::Start((end - 1) * RECORD_SIZE as u64))?;
        f.read_exact(&mut buf)?;
        let t = head(&buf);
        if t.magic != MAGIC || t.uid != h.uid || t.ply + 1 != h.n_in_game {
            break;
        }
        if h.version != ENCODER_VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: encoder version {} in shard, this build writes {}", path.display(), h.version, ENCODER_VERSION),
            ));
        }
        games += 1;
        good = end;
        i = end;
    }
    if good * (RECORD_SIZE as u64) != len {
        eprintln!(
            "  repair {}: cut {} bytes of torn tail ({} complete games kept)",
            path.display(),
            len - good * RECORD_SIZE as u64,
            games
        );
        f.set_len(good * RECORD_SIZE as u64)?;
        f.sync_all()?;
    }
    Ok((games, good))
}

/// Appends complete games to one shard, syncing after each.
pub struct ShardWriter {
    f: File,
}

impl ShardWriter {
    pub fn create(path: &Path) -> io::Result<ShardWriter> {
        Ok(ShardWriter { f: OpenOptions::new().create(true).append(true).open(path)? })
    }
    pub fn write_game(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.f.write_all(bytes)?;
        self.f.sync_data()
    }
}

/// Write `text` to `path` atomically (temp file + rename).
pub fn atomic_write(path: &Path, text: &str) -> io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    {
        let mut f = File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

pub fn schema_json() -> String {
    format!(
        "{{\"record_size\":{RECORD_SIZE},\"magic\":{MAGIC},\"pol_cap\":{POL_CAP},\"off_pol_id\":{OFF_POL_ID},\"off_pol_n\":{OFF_POL_N},\"off_cards\":{OFF_CARDS},\"off_dense\":{OFF_DENSE},\"encoder\":{}}}",
        crate::encode::schema_json()
    )
}

// ---------------------------------------------------------------------------
// Ctrl-C / SIGTERM
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicUsize, Ordering};

/// Number of SIGINT/SIGTERM received.
pub static SIGNALS: AtomicUsize = AtomicUsize::new(0);

extern "C" fn on_signal(_sig: i32) {
    let k = SIGNALS.fetch_add(1, Ordering::SeqCst);
    if k >= 1 {
        // Second signal: stop now. Every finished game is already on disk.
        unsafe { _exit(130) };
    }
}

extern "C" {
    fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
    fn _exit(code: i32) -> !;
}

/// First SIGINT/SIGTERM sets `SIGNALS` (finish what is in flight, then exit);
/// a second one exits immediately.
pub fn install_signal_handlers() {
    unsafe {
        signal(2, on_signal); // SIGINT
        signal(15, on_signal); // SIGTERM
    }
}

pub fn stop_requested() -> bool {
    SIGNALS.load(Ordering::SeqCst) > 0
}

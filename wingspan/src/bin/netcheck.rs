//! Check an exported net: load it, and evaluate records from a replay
//! directory with the Rust forward pass (for `train/parity.py`).
//!
//!     netcheck NET.safetensors [REPLAY_DIR K]
//!
//! Prints one JSON line per record: {"priors": [...], "value": [...], "score": [...]}
//! over the record's listed policy ids and relative seats, in shard order.
use std::io::Read;
use wingspan::encode::{Obs, CARD_CAP, CARD_PAD, D_DENSE};
use wingspan::nn::{Net, Scratch};
use wingspan::record::{self, OFF_CARDS, OFF_DENSE, OFF_POL_ID, RECORD_SIZE};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() {
        eprintln!("usage: netcheck NET.safetensors [REPLAY_DIR K]");
        std::process::exit(2);
    }
    let net = match Net::load(&a[0]) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("netcheck: {e}");
            std::process::exit(1);
        }
    };
    eprintln!("netcheck: {} loads (width {})", a[0], net.width);
    if a.len() < 3 {
        return;
    }
    let k: usize = a[2].parse().unwrap();
    let mut sc = Scratch::default();
    let mut left = k;
    for p in record::shards(std::path::Path::new(&a[1])) {
        let mut buf = Vec::new();
        std::fs::File::open(&p).unwrap().read_to_end(&mut buf).unwrap();
        for r in buf.chunks_exact(RECORD_SIZE) {
            if left == 0 {
                return;
            }
            left -= 1;
            let u16_at = |o: usize| u16::from_le_bytes([r[o], r[o + 1]]);
            let n_cards = u16_at(22) as usize;
            let n_pol = u16_at(24) as usize;
            let mut dense = [0u8; D_DENSE];
            dense.copy_from_slice(&r[OFF_DENSE..OFF_DENSE + D_DENSE]);
            let cards: Vec<u16> =
                (0..n_cards.min(CARD_CAP)).map(|i| u16_at(OFF_CARDS + 2 * i)).filter(|&c| c != CARD_PAD).collect();
            let ids: Vec<u16> = (0..n_pol).map(|i| u16_at(OFF_POL_ID + 2 * i)).collect();
            let obs = Obs { dense, cards, truncated: false };
            let (pri, v, s) = net.evaluate_ids(&obs, r[20], &ids, &mut sc);
            println!("{}", serde_json::json!({"priors": pri, "value": v, "score": s}));
        }
    }
}

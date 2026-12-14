//! Start positions for the Architecture restart test, cut from stored games.
//!
//!     archstarts OUT_PREFIX PER_CELL REPLAY_DIR ...
//!
//! Writes OUT_PREFIX-arch1.bin, -arch2.bin and -arch3.bin: the first turn start
//! at which some seat is seen to have reached that Architecture level, each a
//! raw 512-byte record (`selfplay --starts` plays on from it). Levels 2 and 3
//! count up to day 17; level 1 from day 3 to 13, since starting tiles hand out
//! most earlier ones. At most one position per game and cell, and a uniform
//! sample of PER_CELL. Byte 339 (flags) of each copy holds the seat << 4.

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::HashSet;
use std::path::PathBuf;
use tzolkin::ids::*;
use tzolkin::record::{atomic_write, read_record, read_shard, RECORD_BYTES};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    assert!(a.len() >= 3, "usage: archstarts OUT_PREFIX PER_CELL REPLAY_DIR ...");
    let per: usize = a[1].parse().expect("PER_CELL");
    let mut rng = StdRng::seed_from_u64(1);
    let mut cells: [(usize, Vec<[u8; RECORD_BYTES]>); 3] = Default::default();
    for d in &a[2..] {
        let mut fs: Vec<PathBuf> = std::fs::read_dir(d).expect("dir").filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x == "tzr")).collect();
        fs.sort();
        for f in fs {
            // Games are written whole and in order, so one game is one run of ids.
            let mut game = u64::MAX;
            let mut done: HashSet<usize> = HashSet::new();
            let mut had = [0u8; 4];
            for r in read_shard(&f).expect("shard").1 {
                let id = u64::from_le_bytes(r[320..328].try_into().unwrap());
                let x = read_record(&r);
                if id != game {
                    game = id;
                    done.clear();
                    had = [0; 4];
                }
                let lv: [u8; 4] = std::array::from_fn(|p| x.state.level(PlayerId(p as u8), Science::Architecture));
                // O_FLAGS, flags::TURN_ROOT. Extra-day nodes are not turn starts.
                if r[339] & 1 == 0 || x.turn != x.state.current {
                    continue;
                }
                for p in 0..4 {
                    let l = lv[p] as usize;
                    if lv[p] > had[p] && !done.contains(&l) {
                        let ok = if l == 1 { (3..=13).contains(&x.state.day) } else { x.state.day <= 17 };
                        if ok {
                            done.insert(l);
                            let mut c = r;
                            c[339] = (p as u8) << 4;
                            let (seen, v) = &mut cells[l - 1];
                            *seen += 1;
                            if v.len() < per {
                                v.push(c);
                            } else {
                                let j = rng.gen_range(0..*seen);
                                if j < per {
                                    v[j] = c;
                                }
                            }
                        }
                    }
                }
                had = lv;
            }
        }
    }
    for (l, (seen, v)) in cells.iter().enumerate() {
        let out = PathBuf::from(format!("{}-arch{}.bin", a[0], l + 1));
        atomic_write(&out, &v.concat()).expect("write");
        println!("level {}: {seen} positions seen, {} kept -> {}", l + 1, v.len(), out.display());
    }
}

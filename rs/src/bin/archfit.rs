//! How wrong is `eval::heuristic` about the Architecture track, by level and day?
//!
//!     archfit FIT_DIR[,FIT_DIR...] CHECK_DIR
//!
//! Over every turn start in stored self-play games, for every seat: the
//! residual `z_rel - HeuristicEvaluator's value` (both tanh(points vs the table
//! mean / 25)), averaged by the seat's Architecture level and the day, relative
//! to seats at level 0 on the same days. FIT_DIRs give the table that
//! `phase::ARCH_REPAIR` holds; CHECK_DIR, unseen by the fit, shows the residual
//! before and after applying the table in `phase.rs`.

use std::path::Path;
use tzolkin::ids::*;
use tzolkin::phase::{arch_bin, repair_architecture, Evaluator, HeuristicEvaluator, N_ARCH_BINS};
use tzolkin::record::{read_record, read_shard, z_rel};

type Cell = (f64, f64);
type Table = [[Cell; N_ARCH_BINS]; 4];

fn scan(dir: &str, fixed: bool) -> Table {
    let mut t: Table = [[(0.0, 0.0); N_ARCH_BINS]; 4];
    let mut fs: Vec<_> = std::fs::read_dir(Path::new(dir)).expect("dir").filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x == "tzr")).collect();
    fs.sort();
    for f in fs {
        for r in read_shard(&f).expect("shard").1 {
            // O_FLAGS, flags::TURN_ROOT
            if r[339] & 1 == 0 {
                continue;
            }
            let x = read_record(&r);
            let z = z_rel(x.scores);
            let mut v = HeuristicEvaluator.evaluate(&x.state, x.phase, x.turn, 0).value;
            if fixed {
                repair_architecture(&x.state, &mut v);
            }
            for p in PlayerId::ALL {
                let c = &mut t[x.state.level(p, Science::Architecture) as usize][arch_bin(x.state.day)];
                c.0 += (z[p.idx()] - v[p.idx()]) as f64;
                c.1 += 1.0;
            }
        }
    }
    t
}

fn show(name: &str, t: &Table) {
    println!("{name}");
    for l in 0..4 {
        print!("  level {l} ");
        for b in 0..N_ARCH_BINS {
            let (s, n) = t[l][b];
            print!("{:>+7.3} ({:>7}) ", s / n.max(1.0), n);
        }
        println!();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    assert!(a.len() == 2, "usage: archfit FIT_DIR[,FIT_DIR...] CHECK_DIR");
    let mut fit: Table = [[(0.0, 0.0); N_ARCH_BINS]; 4];
    for d in a[0].split(',') {
        let t = scan(d, false);
        for l in 0..4 {
            for b in 0..N_ARCH_BINS {
                fit[l][b].0 += t[l][b].0;
                fit[l][b].1 += t[l][b].1;
            }
        }
    }
    show("mean residual (turn-seats), fit", &fit);
    println!("ARCH_REPAIR (relative to level 0):");
    for l in 1..4 {
        let row: Vec<String> = (0..N_ARCH_BINS).map(|b| format!("{:.3}", fit[l][b].0 / fit[l][b].1.max(1.0) - fit[0][b].0 / fit[0][b].1.max(1.0))).collect();
        println!("    [{}],", row.join(", "));
    }
    show("check, as shipped", &scan(&a[1], false));
    show("check, repaired", &scan(&a[1], true));
}

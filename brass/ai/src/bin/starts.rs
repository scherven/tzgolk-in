//! Start-position archive (LEAGUE.md D2): replays kept training games and
//! saves, per cell, positions where something rare has just happened, so
//! `collect --starts FILE --start-prob P` can start games there.
//!
//!     starts --out FILE.jsonl [--per-cell 300] [--seed 1] [--cells A,B]
//!            RUN_DIR[:FROM-TO] ...
//!
//! --cells keeps only the named cells (default all).
//!
//! Each RUN_DIR's kept logs (RUN/games/iNNNNN.bin.zst, iterations FROM-TO,
//! default all) are replayed; every game contributes at most one position per
//! cell (the first time it holds), and each cell keeps a uniform sample of
//! --per-cell positions (reservoir). A position is (deal, action prefix):
//! games replay exactly, so nothing else is stored. Output lines:
//! {"cell", "n", "deal", "prefix": [...], "src": "RUN iNNNNN"}, written
//! atomically.
//!
//! Cells (each is the position right after the event, the game not over):
//! - pottery_I_built: a seat built Pottery I (does it go on to develop II?)
//! - pottery_II_gone: a seat's Pottery II left its mat (built or developed);
//!   Pottery III is next
//! - pottery_III_legal: a seat with Pottery II gone can build Pottery III
//!   now (it is to move)
//! - pottery_III_built: a seat built Pottery III (does it go on to sell it?)
//! - cotton_2: a seat built its second Cotton Mill
//! - manu_III: a seat built a level-3+ Manufacturer
//! - few_loans_rail: the Rail era's first decision, some seat took at most
//!   one loan in the Canal era
//! - opening_RUN: canal round 3's first decision in RUN's games (that run's
//!   openings, played on by the trained net)
//!
//! A new cell is one more arm in `events`.

use brass::data::{COTTON, MANU, MAT, POTTERY};
use brass::Step;
use brass_ai::{actions, BrassGame};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use selfplay::records::read_game_log;
use selfplay::Game;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

fn arg(a: &[String], k: &str) -> Option<String> {
    a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned()
}

struct Pos {
    n: u8,
    deal: u64,
    prefix: Vec<u16>,
    src: String,
}

/// Cells whose event happens on action `a` (applied to `before`, giving
/// `after`). `loans` counts each seat's Canal-era loans so far.
fn events(run: &str, before: &BrassGame, after: &BrassGame, a: u16, loans: &[u8], out: &mut Vec<String>) {
    let (s0, s1) = (&before.s, &after.s);
    let p = s0.current() as usize;
    if let Step::Build { ind, .. } = actions::decode(a) {
        let k = s0.players[p].mat[ind as usize] as usize;
        let lvl = MAT[ind as usize][k].level;
        match ind {
            POTTERY if lvl == 1 => out.push("pottery_I_built".into()),
            POTTERY if lvl == 3 => out.push("pottery_III_built".into()),
            COTTON if s0.players[p].mat[COTTON as usize] == 1 => out.push("cotton_2".into()),
            MANU if lvl >= 3 => out.push("manu_III".into()),
            _ => {}
        }
    }
    if s0.players[p].mat[POTTERY as usize] < 2 && s1.players[p].mat[POTTERY as usize] >= 2 {
        out.push("pottery_II_gone".into());
    }
    let q = s1.current() as usize;
    if s1.players[q].mat[POTTERY as usize] == 2 {
        let mut legal = Vec::new();
        after.legal(&mut legal);
        if legal.iter().any(|&x| matches!(actions::decode(x), Step::Build { ind: POTTERY, .. })) {
            out.push("pottery_III_legal".into());
        }
    }
    if s0.era == 0 && s1.era == 1 && loans.iter().take(s1.players.len()).any(|&l| l <= 1) {
        out.push("few_loans_rail".into());
    }
    if s1.era == 0 && s1.round == 3 && s0.round == 2 {
        out.push(format!("opening_{run}"));
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: starts --out FILE.jsonl [--per-cell 300] [--seed 1] RUN_DIR[:FROM-TO] ...";
    let out = PathBuf::from(arg(&a, "--out").unwrap_or_else(|| panic!("{usage}")));
    let per_cell: usize = arg(&a, "--per-cell").map(|v| v.parse().unwrap()).unwrap_or(300);
    let only: Option<Vec<String>> = arg(&a, "--cells").map(|v| v.split(',').map(String::from).collect());
    let mut rng = SmallRng::seed_from_u64(arg(&a, "--seed").map(|v| v.parse().unwrap()).unwrap_or(1));
    let mut runs = Vec::new();
    let mut i = 0;
    while i < a.len() {
        if a[i].starts_with("--") {
            i += 2;
            continue;
        }
        runs.push(a[i].clone());
        i += 1;
    }
    if runs.is_empty() {
        panic!("{usage}");
    }
    let spec = BrassGame::spec();
    // Per cell: (positions seen, reservoir).
    let mut cells: BTreeMap<String, (u64, Vec<Pos>)> = BTreeMap::new();
    let (mut games, mut bad) = (0u64, 0u64);
    for r in &runs {
        let (dir, range) = match r.rsplit_once(':') {
            Some((d, rg)) => {
                let (f, t) = rg.split_once('-').expect("RUN:FROM-TO");
                (PathBuf::from(d), (f.parse::<u64>().unwrap(), t.parse::<u64>().unwrap()))
            }
            None => (PathBuf::from(r), (0, u64::MAX)),
        };
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let mut files: Vec<(u64, PathBuf)> = std::fs::read_dir(dir.join("games"))
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .filter_map(|e| {
                let p = e.ok()?.path();
                let it: u64 = p.file_name()?.to_str()?.strip_prefix('i')?.split('.').next()?.parse().ok()?;
                (it >= range.0 && it <= range.1).then_some((it, p))
            })
            .collect();
        files.sort();
        let nf = files.len();
        for (fi, (it, path)) in files.into_iter().enumerate() {
            eprint!("\r{name}: {}/{nf} iterations", fi + 1);
            let Ok(logged) = read_game_log(&path, spec.aux_names.len()) else { continue };
            let mut legal = Vec::new();
            let mut ev = Vec::new();
            for lg in logged {
                games += 1;
                let mut g = BrassGame::new(lg.n_players, lg.deal);
                let mut loans = [0u8; 4];
                let mut seen: Vec<String> = Vec::new();
                for (k, &act) in lg.actions.iter().enumerate() {
                    if g.to_move().is_none() {
                        break;
                    }
                    legal.clear();
                    g.legal(&mut legal);
                    if !legal.contains(&act) {
                        bad += 1; // older rules version
                        break;
                    }
                    let before = g.clone();
                    if before.s.era == 0 && matches!(actions::decode(act), Step::Loan) {
                        loans[before.s.current() as usize] += 1;
                    }
                    g.apply(act);
                    if g.to_move().is_none() {
                        break;
                    }
                    ev.clear();
                    events(&name, &before, &g, act, &loans, &mut ev);
                    for c in ev.drain(..) {
                        if seen.contains(&c) || only.as_ref().is_some_and(|o| !o.contains(&c)) {
                            continue;
                        }
                        seen.push(c.clone());
                        let e = cells.entry(c).or_insert((0, Vec::new()));
                        e.0 += 1;
                        let pos = Pos { n: lg.n_players, deal: lg.deal, prefix: lg.actions[..=k].to_vec(), src: format!("{name} i{it:05}") };
                        if e.1.len() < per_cell {
                            e.1.push(pos);
                        } else {
                            let j = rng.gen_range(0..e.0) as usize;
                            if j < per_cell {
                                e.1[j] = pos;
                            }
                        }
                    }
                }
            }
        }
        eprintln!();
    }
    let tmp = out.with_extension("tmp");
    {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp).expect("create out"));
        for (c, (_, ps)) in &cells {
            for p in ps {
                let line = serde_json::json!({"cell": c, "n": p.n, "deal": p.deal, "prefix": p.prefix, "src": p.src});
                writeln!(f, "{line}").expect("write");
            }
        }
    }
    std::fs::rename(&tmp, &out).expect("rename");
    eprintln!("{games} games replayed ({bad} from older rules skipped); cells (seen per game / kept):");
    for (c, (seen, ps)) in &cells {
        eprintln!("  {c:24} {:>8.4} {:>5}", *seen as f64 / games.max(1) as f64, ps.len());
    }
    eprintln!("wrote {}", out.display());
}

//! Habits of a run over its training history, from the kept game logs.
//!
//!     habits RUN_DIR [--every 10] [--games 300] [--policy 0] [--fresh] [--out FILE.jsonl]
//!
//! Replays up to --games games of every --every-th iteration
//! (RUN/games/iNNNNN.bin.zst) and averages per-player-game habits over the
//! recorded seats (past-net seats are left out). One JSON line per iteration
//! is appended to --out (default RUN/habits.jsonl); iterations already there
//! are skipped, so an interrupted run resumes. Leading decisions that weren't
//! the trained policy's (start prefixes, explore windows: the log tag's
//! upper 32 bits) are not counted. --policy P counts the seats of agent P
//! instead of the trained net (0); style slot k of a --style-set run is
//! agent 2 + k. --fresh skips games with such a prefix or window entirely:
//! whole normal games only (a run with --starts: does the habit carry over?).

use brass::data::{COTTON, MANU, MAT, POTTERY};
use brass::state::Frame;
use brass::Step;
use brass_ai::{actions, BrassGame};
use selfplay::records::read_game_log;
use selfplay::Game;
use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

fn arg(a: &[String], k: &str) -> Option<String> {
    a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned()
}

/// Habit names, in output order. Most are counts per player-game; `r1_scout`
/// and `r2_develop` are shares of that round's turn-level actions.
const NAMES: [&str; 20] = [
    "r1_scout", "r2_develop", "r12_network", "loans_canal", "loans_rail", "scouts", "develops",
    "pottery_I", "pottery_II_dev", "pottery_II_built", "pottery_III_plus", "cotton", "manu_III_plus",
    "double_links", "sells", "money_end", "vp_pottery", "vp_cotton", "vp_links", "income_end",
];

fn habits(path: &Path, max_games: usize, pol: u8, fresh: bool) -> Option<(usize, usize, Vec<f64>)> {
    let spec = BrassGame::spec();
    let games = read_game_log(path, spec.aux_names.len()).ok()?;
    let mut sum = vec![0.0f64; NAMES.len()];
    // Round-share denominators.
    let (mut r1, mut r2) = (0.0f64, 0.0f64);
    let mut seats = 0usize;
    let mut legal = Vec::new();
    let mut used = 0usize;
    'game: for lg in games.iter().filter(|g| !fresh || g.tag >> 32 == 0).take(max_games) {
        let mine: Vec<bool> = lg.seat_policy.iter().map(|&p| p == pol).collect();
        // Games from older rules versions may not replay: skip them whole.
        if selfplay::runner::replay::<BrassGame>(lg.n_players, lg.deal, &lg.actions).is_err() {
            continue 'game;
        }
        used += 1;
        seats += mine.iter().filter(|&&m| m).count();
        let mut g = BrassGame::new(lg.n_players, lg.deal);
        let skip = (lg.tag >> 32) as usize;
        for (k, &a) in lg.actions.iter().enumerate() {
            if g.to_move().is_none() {
                break;
            }
            legal.clear();
            g.legal(&mut legal);
            let s = &g.s;
            let p = s.current() as usize;
            if mine[p] && k >= skip {
                let top = s.stack.top();
                let act = matches!(top, Some(Frame::Act));
                let canal = s.era == 0;
                let step = actions::decode(a);
                if act && canal && s.round == 1 {
                    r1 += 1.0;
                    sum[0] += matches!(step, Step::Scout) as u8 as f64;
                }
                if act && canal && s.round == 2 {
                    r2 += 1.0;
                    sum[1] += matches!(step, Step::Develop { .. }) as u8 as f64;
                }
                let mat = &s.players[p].mat;
                match step {
                    Step::Network { .. } if act && canal && s.round <= 2 => sum[2] += 1.0,
                    Step::Network { .. } if matches!(top, Some(Frame::NetworkMore)) => sum[13] += 1.0,
                    Step::Loan => sum[if canal { 3 } else { 4 }] += 1.0,
                    Step::Scout => sum[5] += 1.0,
                    Step::Develop { ind } => {
                        if act {
                            sum[6] += 1.0;
                        }
                        if ind == POTTERY && mat[POTTERY as usize] == 1 {
                            sum[8] += 1.0;
                        }
                    }
                    Step::Build { ind, .. } => {
                        let lvl = MAT[ind as usize][mat[ind as usize] as usize].level;
                        match (ind, lvl) {
                            (POTTERY, 1) => sum[7] += 1.0,
                            (POTTERY, 2) => sum[9] += 1.0,
                            (POTTERY, _) => sum[10] += 1.0,
                            (COTTON, _) => sum[11] += 1.0,
                            (MANU, l) if l >= 3 => sum[12] += 1.0,
                            _ => {}
                        }
                    }
                    Step::Sell { .. } => sum[14] += 1.0,
                    _ => {}
                }
            }
            g.apply(a);
        }
        let money = spec.aux_names.iter().position(|n| n == "money_end").unwrap();
        let ix = |name: &str| spec.aux_names.iter().position(|n| n == name).unwrap();
        let tail = [ix("vp_pottery"), ix("vp_cotton"), ix("vp_links"), ix("income_end")];
        for (q, &m) in mine.iter().enumerate() {
            if m {
                sum[15] += lg.aux[q][money] as f64;
                for (j, &t) in tail.iter().enumerate() {
                    sum[16 + j] += lg.aux[q][t] as f64;
                }
            }
        }
    }
    let n = seats.max(1) as f64;
    let mut out: Vec<f64> = sum.iter().map(|v| v / n).collect();
    out[0] = sum[0] / r1.max(1.0);
    out[1] = sum[1] / r2.max(1.0);
    (seats > 0).then_some((used, seats, out))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let run = PathBuf::from(a.first().expect("usage: habits RUN_DIR [--every 10] [--games 300] [--policy 0] [--out FILE]"));
    let every: usize = arg(&a, "--every").map(|v| v.parse().unwrap()).unwrap_or(10);
    let max_games: usize = arg(&a, "--games").map(|v| v.parse().unwrap()).unwrap_or(300);
    let pol: u8 = arg(&a, "--policy").map(|v| v.parse().unwrap()).unwrap_or(0);
    let fresh = a.iter().any(|x| x == "--fresh");
    let out = arg(&a, "--out").map(PathBuf::from).unwrap_or(run.join("habits.jsonl"));
    let done: HashSet<u64> = std::fs::read_to_string(&out)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()?.get("iter")?.as_u64())
        .collect();
    let mut todo: Vec<(u64, PathBuf)> = std::fs::read_dir(run.join("games"))
        .expect("RUN/games")
        .filter_map(|e| {
            let p = e.ok()?.path();
            let it: u64 = p.file_name()?.to_str()?.strip_prefix('i')?.split('.').next()?.parse().ok()?;
            (it as usize % every == 0 && !done.contains(&it)).then_some((it, p))
        })
        .collect();
    todo.sort();
    let total = todo.len();
    let threads = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(4).min(4);
    let next = std::sync::Mutex::new(todo.into_iter());
    let file = std::sync::Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(&out).expect("open out"));
    let finished = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let Some((it, p)) = next.lock().unwrap().next() else { break };
                if let Some((n, seats, h)) = habits(&p, max_games, pol, fresh) {
                    let row: BTreeMap<&str, f64> = NAMES.iter().copied().zip(h.iter().map(|v| (v * 1e5).round() / 1e5)).collect();
                    let line = serde_json::json!({"iter": it, "games": n, "seats": seats, "policy": pol, "habits": row});
                    writeln!(file.lock().unwrap(), "{line}").expect("write");
                }
                let k = finished.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                eprint!("\rhabits: {k}/{total} iterations");
            });
        }
    });
    eprintln!("\nwrote {}", out.display());
}

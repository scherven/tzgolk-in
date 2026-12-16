//! Arena: one candidate against copies of a baseline (TRAINING.md §5).
//!
//!     arena --candidate SPEC --baseline SPEC --blocks B --out FILE.jsonl
//!           [--players 4] [--threads 14] [--seed 1] [--sets core]
//!           [--beta 0.3] [--temp 8]
//!
//! A *block* is one deal played `players` times, with the candidate in each
//! seat in turn and the baseline in the others, so seat advantage cancels.
//! Every finished game is appended to FILE.jsonl at once; rerunning the same
//! command skips games already there (resume). Ctrl-C once: finish the games
//! in flight; twice: exit now. The summary (win share and centred score, with
//! 95% intervals over blocks) is printed and written to FILE.summary.json.

use rand::rngs::SmallRng;
use rand::SeedableRng;
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use wingspan::agent::{self, AgentSpec};
use wingspan::mcts::Utility;
use wingspan::record;
use wingspan::score;

fn main() {
    if let Err(e) = run() {
        eprintln!("arena: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    record::install_signal_handlers();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let num = |k: &str, d: f64| -> Result<f64, String> {
        get(k).map(|v| v.parse().map_err(|_| format!("bad {k} {v:?}"))).unwrap_or(Ok(d))
    };
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let util = Utility { beta: num("--beta", 0.3)? as f32, temp: num("--temp", 8.0)? as f32 };
    let cand = AgentSpec::parse(&get("--candidate").ok_or("--candidate SPEC required")?, util)?;
    let base = AgentSpec::parse(&get("--baseline").ok_or("--baseline SPEC required")?, util)?;
    let blocks = num("--blocks", 10.0)? as usize;
    let n = num("--players", 4.0)? as u8;
    if !agent::n_seats_ok(n) {
        return Err("--players must be 2..5".into());
    }
    let threads = num("--threads", cores as f64)? as usize;
    let seed = num("--seed", 1.0)? as u64;
    let sets = agent::parse_sets(&get("--sets").unwrap_or_else(|| "core".into()))?;
    let out = PathBuf::from(get("--out").ok_or("--out FILE.jsonl required")?);
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }

    // Resume: games already in the file.
    let mut rows: Vec<serde_json::Value> = Vec::new();
    let mut done: HashSet<(u64, u64)> = HashSet::new();
    if let Ok(txt) = std::fs::read_to_string(&out) {
        for line in txt.lines() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                if v["candidate"] == cand.spec.as_str() && v["baseline"] == base.spec.as_str() {
                    done.insert((v["block"].as_u64().unwrap_or(0), v["seat"].as_u64().unwrap_or(0)));
                    rows.push(v);
                }
            }
        }
    }
    let todo: Vec<(usize, u8)> =
        (0..blocks).flat_map(|b| (0..n).map(move |k| (b, k))).filter(|&(b, k)| !done.contains(&(b as u64, k as u64))).collect();
    eprintln!(
        "arena: {} vs {} ({n}p), {blocks} blocks = {} games, {} already done",
        cand.spec,
        base.spec,
        blocks * n as usize,
        blocks * n as usize - todo.len()
    );
    let todo = Arc::new(todo);
    let next = Arc::new(AtomicUsize::new(0));
    let file = Arc::new(Mutex::new(
        std::fs::OpenOptions::new().create(true).append(true).open(&out).map_err(|e| format!("{}: {e}", out.display()))?,
    ));
    let rows = Arc::new(Mutex::new(rows));
    let t0 = std::time::Instant::now();
    let mut hs = Vec::new();
    for _ in 0..threads {
        let (todo, next, file, rows) = (todo.clone(), next.clone(), file.clone(), rows.clone());
        let (cand, base) = (cand.clone(), base.clone());
        let failed = out.with_extension("failed.jsonl");
        hs.push(std::thread::spawn(move || loop {
            if record::stop_requested() {
                return;
            }
            let i = next.fetch_add(1, Ordering::SeqCst);
            if i >= todo.len() {
                return;
            }
            let (b, k) = todo[i];
            // A function of (seed, block, seat) only, so each game can be
            // replayed regardless of which thread played it (IMPROVEMENT-PLAN F5).
            let pseed = seed.wrapping_mul(1_000_003) ^ (b as u64) << 8 ^ k as u64;
            let mut players: Vec<_> =
                (0..n).map(|q| if q == k { cand.player(pseed ^ 0xC) } else { base.player(pseed ^ q as u64) }).collect();
            // Same deal and dice stream for every seating of a block.
            let mut rng = SmallRng::seed_from_u64(seed.wrapping_mul(7919) ^ b as u64);
            // A game that panics (an engine bug) is logged and skipped: its
            // block stays incomplete and does not count (`summarize`).
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                agent::play_game(&mut players, agent::game_config(n, sets), &mut rng)
            }));
            let s = match r {
                Ok(s) => s,
                Err(e) => {
                    let msg = e
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| e.downcast_ref::<&str>().map(|x| x.to_string()))
                        .unwrap_or_else(|| "panic".into());
                    eprintln!("arena: block {b} seat {k} failed ({msg}); skipped");
                    let v = serde_json::json!({"block": b, "seat": k, "seed": seed, "error": msg});
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&failed) {
                        let _ = writeln!(f, "{v}");
                    }
                    continue;
                }
            };
            let sc = score::scores(&s);
            let win = score::win_share(&s);
            let v = serde_json::json!({
                "candidate": cand.spec, "baseline": base.spec, "block": b, "seat": k, "players": n,
                "scores": &sc[..n as usize], "win": &win[..n as usize],
            });
            let line = v.to_string();
            {
                let mut f = file.lock().unwrap();
                let _ = writeln!(f, "{line}");
                let _ = f.flush();
            }
            rows.lock().unwrap().push(v);
        }));
    }
    let mut last = std::time::Instant::now();
    while !hs.iter().all(|h| h.is_finished()) {
        std::thread::sleep(std::time::Duration::from_millis(300));
        if last.elapsed().as_secs() >= 20 {
            let k = next.load(Ordering::SeqCst).min(todo.len());
            eprintln!("  {k}/{} games started, {:.0}s", todo.len(), t0.elapsed().as_secs_f64());
            last = std::time::Instant::now();
        }
    }
    for h in hs {
        let _ = h.join();
    }
    let rows = rows.lock().unwrap();
    let mut summary = summarize(&rows, n, &cand.spec, &base.spec, blocks);
    // Blocks with a game that failed (engine panic, logged in
    // OUT.failed.jsonl): they never complete; the ladder discounts them.
    let failed_blocks: std::collections::BTreeSet<u64> = std::fs::read_to_string(out.with_extension("failed.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| v["seed"].as_u64() == Some(seed))
        .filter_map(|v| v["block"].as_u64())
        .collect();
    summary["blocks_failed"] = serde_json::json!(failed_blocks.len());
    println!("{}", serde_json::to_string_pretty(&summary).unwrap());
    let sp = out.with_extension("summary.json");
    record::atomic_write(&sp, &summary.to_string()).map_err(|e| e.to_string())?;
    if record::stop_requested() {
        std::process::exit(130);
    }
    Ok(())
}

fn mean_ci(xs: &[f64]) -> (f64, f64) {
    let k = xs.len() as f64;
    if k == 0.0 {
        return (f64::NAN, f64::NAN);
    }
    let m = xs.iter().sum::<f64>() / k;
    if k < 2.0 {
        return (m, f64::INFINITY);
    }
    let var = xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (k - 1.0);
    (m, 1.96 * (var / k).sqrt())
}

fn summarize(rows: &[serde_json::Value], n: u8, cand: &str, base: &str, blocks: usize) -> serde_json::Value {
    // Per-block means of the candidate's win share and centred score; only
    // complete blocks count (seat balance is the point of a block).
    let mut per: std::collections::BTreeMap<u64, Vec<(f64, f64, f64)>> = Default::default();
    for r in rows {
        let k = r["seat"].as_u64().unwrap() as usize;
        let sc: Vec<f64> = r["scores"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        let w = r["win"][k].as_f64().unwrap();
        let mean = sc.iter().sum::<f64>() / sc.len() as f64;
        let others = (sc.iter().sum::<f64>() - sc[k]) / (sc.len() - 1) as f64;
        per.entry(r["block"].as_u64().unwrap()).or_default().push((w, sc[k] - mean, sc[k] - others));
    }
    let full: Vec<&Vec<(f64, f64, f64)>> = per.values().filter(|v| v.len() == n as usize).collect();
    let avg = |f: &dyn Fn(&(f64, f64, f64)) -> f64| -> Vec<f64> {
        full.iter().map(|v| v.iter().map(f).sum::<f64>() / v.len() as f64).collect()
    };
    let (w, wci) = mean_ci(&avg(&|t| t.0));
    let (c, cci) = mean_ci(&avg(&|t| t.1));
    let (d, dci) = mean_ci(&avg(&|t| t.2));
    let all_scores: Vec<f64> = rows
        .iter()
        .flat_map(|r| r["scores"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect::<Vec<_>>())
        .collect();
    let cand_scores: Vec<f64> =
        rows.iter().map(|r| r["scores"][r["seat"].as_u64().unwrap() as usize].as_f64().unwrap()).collect();
    let mean_all = all_scores.iter().sum::<f64>() / all_scores.len().max(1) as f64;
    let mean_cand = cand_scores.iter().sum::<f64>() / cand_scores.len().max(1) as f64;
    serde_json::json!({
        "candidate": cand, "baseline": base, "players": n,
        "blocks_complete": full.len(), "blocks_wanted": blocks, "games": rows.len(),
        "win_share": w, "win_share_ci95": wci, "win_null": 1.0 / n as f64,
        "centred_score": c, "centred_score_ci95": cci,
        "points_vs_baseline": d, "points_vs_baseline_ci95": dci,
        "candidate_mean_score": mean_cand, "table_mean_score": mean_all,
    })
}

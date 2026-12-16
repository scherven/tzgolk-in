//! Training diagnostics for a search agent (reports/Self play setups for board
//! games.md, checklist items 1, 3, 4 and 5), on its own self-play games.
//!
//!     diag --spec SPEC --games N --out FILE.jsonl
//!          [--p 0.04] [--reps 4] [--k 8] [--finish SPEC] [--threads 6]
//!          [--seed 1] [--beta 1] [--temp 25]
//!
//! Plays N games of SPEC against itself (2 players, core). At each decision
//! with a choice, with probability --p, it records for the mover:
//! - the raw net's value and predicted margin (`net`), if SPEC has a net;
//! - `reps` independent searches of that position (each its own
//!   determinizations): visits, child means (Q) and priors over the legal steps;
//! - `k` reseeded finishes of the game from that position by --finish (default
//!   SPEC) in both seats: the spread is the noise in one game's outcome.
//! When the game ends, every recorded position gets the real final margin and
//! the row is appended to FILE.jsonl. Rerunning skips finished games.
//! Ctrl-C once: finish the games in flight; twice: exit now.

use rand::rngs::SmallRng;
use rand::SeedableRng;
use serde_json::json;
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use rand::Rng;
use wingspan::agent::{self, AgentSpec};
use wingspan::engine::{self, Node};
use wingspan::mcts::Utility;
use wingspan::state::GameState;
use wingspan::{record, score};

fn main() {
    if let Err(e) = run() {
        eprintln!("diag: {e}");
        std::process::exit(1);
    }
}

fn frame_kind(s: &GameState) -> String {
    let f = format!("{:?}", s.stack.top().unwrap());
    let cut = f.find(|c: char| c == ' ' || c == '{').unwrap_or(f.len());
    f[..cut].trim_end_matches('(').to_string()
}

/// Finish the game from `s` with `spec` in every seat; margin for `mover`.
fn finish(s: &GameState, mover: usize, spec: &AgentSpec, seed: u64) -> f32 {
    let mut t = s.clone();
    let mut r = SmallRng::seed_from_u64(seed);
    let mut pl = spec.player(seed ^ 0x77);
    loop {
        match engine::node(&t) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&t, &mut r);
                engine::apply_chance(&mut t, o);
            }
            Node::Decision(_) => {
                let st = pl.act(&t);
                engine::apply_step(&mut t, st);
            }
        }
    }
    let sc = score::scores(&t);
    sc[mover] as f32 - sc[1 - mover] as f32
}

fn run() -> Result<(), String> {
    record::install_signal_handlers();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let num = |k: &str, d: f64| -> Result<f64, String> {
        get(k).map(|v| v.parse().map_err(|_| format!("bad {k} {v:?}"))).unwrap_or(Ok(d))
    };
    let util = Utility { beta: num("--beta", 1.0)? as f32, temp: num("--temp", 25.0)? as f32 };
    let spec = AgentSpec::parse(&get("--spec").ok_or("--spec SPEC required")?, util)?;
    let fin = match get("--finish") {
        Some(f) => AgentSpec::parse(&f, util)?,
        None => spec.clone(),
    };
    let games = num("--games", 50.0)? as usize;
    let p = num("--p", 0.04)? as f32;
    let reps = num("--reps", 4.0)? as usize;
    let k = num("--k", 8.0)? as usize;
    let threads = num("--threads", 6.0)? as usize;
    let seed = num("--seed", 1.0)? as u64;
    let out = PathBuf::from(get("--out").ok_or("--out FILE.jsonl required")?);
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut done = HashSet::new();
    if let Ok(f) = std::fs::File::open(&out) {
        for l in BufReader::new(f).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) {
                if let Some(g) = v["game"].as_u64() {
                    done.insert(g as usize);
                }
            }
        }
    }
    let todo: Arc<Vec<usize>> = Arc::new((0..games).filter(|g| !done.contains(g)).collect());
    eprintln!("diag: {} games to play ({} done), spec {}", todo.len(), done.len(), spec.spec);
    let file = Arc::new(Mutex::new(
        std::fs::OpenOptions::new().create(true).append(true).open(&out).map_err(|e| e.to_string())?,
    ));
    let next = Arc::new(AtomicUsize::new(0));
    let finished = Arc::new(AtomicUsize::new(0));
    let t0 = std::time::Instant::now();
    let mut hs = Vec::new();
    for _ in 0..threads.min(todo.len().max(1)) {
        let (todo, next, file, finished) = (todo.clone(), next.clone(), file.clone(), finished.clone());
        let (spec, fin) = (spec.clone(), fin.clone());
        hs.push(std::thread::spawn(move || {
            loop {
                if record::stop_requested() {
                    return;
                }
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= todo.len() {
                    return;
                }
                let g = todo[i];
                let gs = seed.wrapping_mul(1_000_003) ^ (g as u64) << 20;
                let mut rng = SmallRng::seed_from_u64(gs);
                let mut pick = SmallRng::seed_from_u64(gs ^ 0xD1A6);
                let mut me = spec.player(gs ^ 0x11);
                let mut probe = spec.player(gs ^ 0x22);
                let mut s = engine::new_game(agent::game_config(2, agent::parse_sets("core").unwrap()));
                let mut rows: Vec<(usize, serde_json::Value)> = Vec::new();
                let mut dec = 0usize;
                loop {
                    match engine::node(&s) {
                        Node::Terminal => break,
                        Node::Chance => {
                            let o = engine::sample_chance(&s, &mut rng);
                            engine::apply_chance(&mut s, o);
                        }
                        Node::Decision(m) => {
                            let legal = engine::legal_steps(&s);
                            if legal.len() > 1 && pick.gen::<f32>() < p {
                                let mv = m.idx();
                                let net = probe.net_value(&s).map(|(v, sc)| json!({"v": v[mv], "margin": sc[mv] - sc[1 - mv]}));
                                let mut sr = Vec::new();
                                let mut priors = Vec::new();
                                for _ in 0..reps {
                                    if let Some(r) = probe.search(&s, probe.default_sims(), false) {
                                        let v: Vec<_> = legal.iter().map(|x| r.steps.iter().find(|y| y.0 == *x).map(|y| (y.1, y.2)).unwrap_or((0, f32::NAN))).collect();
                                        if priors.is_empty() {
                                            priors = legal.iter().map(|x| r.steps.iter().position(|y| y.0 == *x).map(|j| r.priors[j]).unwrap_or(0.0)).collect();
                                        }
                                        sr.push(json!({"n": v.iter().map(|x| x.0).collect::<Vec<_>>(), "q": v.iter().map(|x| if x.1.is_nan() { None } else { Some(x.1) }).collect::<Vec<_>>()}));
                                    }
                                }
                                let fins: Vec<f32> = (0..k).map(|j| finish(&s, mv, &fin, gs ^ (dec as u64) << 32 ^ (j as u64) << 8 ^ 0xF1)).collect();
                                rows.push((mv, json!({"game": g, "dec": dec, "round": s.round, "mover": mv, "frame": frame_kind(&s),
                                    "n_legal": legal.len(), "net": net, "priors": priors, "searches": sr, "finish": fins})));
                            }
                            dec += 1;
                            let st = me.act(&s);
                            engine::apply_step(&mut s, st);
                        }
                    }
                }
                let sc = score::scores(&s);
                if let Ok(mut f) = file.lock() {
                    for (mv, mut r) in rows {
                        r["real"] = json!(sc[mv] as f32 - sc[1 - mv] as f32);
                        let _ = writeln!(f, "{r}");
                    }
                    // A marker, so a game with no sampled positions is not replayed.
                    let _ = writeln!(f, "{}", json!({"game": g, "end": true}));
                    let _ = f.flush();
                }
                let n = finished.fetch_add(1, Ordering::SeqCst) + 1;
                eprintln!("  {n} games, {:.0}s", t0.elapsed().as_secs_f32());
            }
        }));
    }
    for h in hs {
        let _ = h.join();
    }
    Ok(())
}

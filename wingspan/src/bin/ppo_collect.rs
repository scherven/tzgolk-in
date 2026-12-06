//! PPO self-play collection: games played by sampling the network's policy
//! (no search), every seat the same net, one record per decision with a
//! choice. The record format is self-play's (train/replay.py reads it): the
//! policy target lists every legal step with 0 visits except the step taken
//! (1 visit), `sims` is 1, and `root_value` is the mover's value-head share.
//!
//!     ppo_collect --net NET.safetensors --out DIR --games N
//!                 [--threads 12] [--seed 1] [--temp 1.0] [--players 2] [--sets core]
//!                 [--past NET2.safetensors --past-prob 0.2]
//!
//! --past: with probability --past-prob a game seats NET2 in one seat
//! (uniform); its decisions are not recorded (an opponent pool of earlier
//! nets). The directory is written complete or marked incomplete: DIR/done
//! appears only after every game is on disk, so a caller that finds no `done`
//! should delete DIR and collect again. Ctrl-C: stop after the games in flight.

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use wingspan::agent;
use wingspan::encode::{encode, rel_action_id};
use wingspan::engine::{self, Node};
use wingspan::nn::{BatchScratch, Net};
use wingspan::record::{self, Pending, ShardWriter};
use wingspan::score;

fn main() {
    if let Err(e) = run() {
        eprintln!("ppo_collect: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    record::install_signal_handlers();
    if std::env::var_os("VECLIB_MAXIMUM_THREADS").is_none() {
        std::env::set_var("VECLIB_MAXIMUM_THREADS", "1");
    }
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let num = |k: &str, d: f64| -> Result<f64, String> {
        get(k).map(|v| v.parse().map_err(|_| format!("bad {k} {v:?}"))).unwrap_or(Ok(d))
    };
    let net = Arc::new(Net::load(get("--net").ok_or("--net required")?).map_err(|e| e.to_string())?);
    let past = match get("--past") {
        Some(p) => Some(Arc::new(Net::load(p).map_err(|e| e.to_string())?)),
        None => None,
    };
    let past_prob = num("--past-prob", 0.0)? as f32;
    let out = PathBuf::from(get("--out").ok_or("--out required")?);
    let games = num("--games", 1000.0)? as u64;
    let threads = num("--threads", 12.0)? as u64;
    let seed = num("--seed", 1.0)? as u64;
    let temp = num("--temp", 1.0)? as f32;
    let players = num("--players", 2.0)? as u8;
    let sets = agent::parse_sets(&get("--sets").unwrap_or_else(|| "core".into()))?;
    let cfg = agent::game_config(players, sets);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    record::atomic_write(&out.join("schema.json"), &record::schema_json()).map_err(|e| e.to_string())?;
    let claimed = Arc::new(AtomicU64::new(0));
    let recs = Arc::new(AtomicU64::new(0));
    let done_games = Arc::new(AtomicU64::new(0));
    let t0 = Instant::now();
    let mut hs = Vec::new();
    for t in 0..threads {
        let (net, past, out) = (net.clone(), past.clone(), out.clone());
        let (claimed, recs, done_games) = (claimed.clone(), recs.clone(), done_games.clone());
        hs.push(std::thread::spawn(move || -> Result<(), String> {
            let mut rng = SmallRng::seed_from_u64(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ t);
            let mut sc = BatchScratch::default();
            let path = out.join(format!("shard-{seed}-{t:02}.wsr"));
            let mut w = ShardWriter::create(&path).map_err(|e| e.to_string())?;
            loop {
                if record::stop_requested() || claimed.fetch_add(1, Ordering::SeqCst) >= games {
                    return Ok(());
                }
                let game_seed: u64 = rng.gen();
                let mut g = SmallRng::seed_from_u64(game_seed);
                let mut s = engine::new_game(cfg);
                let past_seat = match &past {
                    Some(_) if g.gen::<f32>() < past_prob => Some(g.gen_range(0..players as usize)),
                    _ => None,
                };
                let mut pend: Vec<Pending> = Vec::new();
                loop {
                    match engine::node(&s) {
                        Node::Terminal => break,
                        Node::Chance => {
                            let o = engine::sample_chance(&s, &mut g);
                            engine::apply_chance(&mut s, o);
                        }
                        Node::Decision(m) => {
                            let legal = engine::legal_steps(&s);
                            if legal.len() == 1 {
                                engine::apply_step(&mut s, legal[0]);
                                continue;
                            }
                            let use_past = past_seat == Some(m.idx());
                            let nn = if use_past { past.as_ref().unwrap() } else { &net };
                            let e = nn.evaluate_batch(&[(&s, m, &legal[..])], &mut sc).pop().unwrap();
                            // Sample from priors^(1/temp).
                            let w8: Vec<f32> = e.priors.iter().map(|&p| p.max(1e-12).powf(1.0 / temp)).collect();
                            let z: f32 = w8.iter().sum();
                            let mut x = g.gen::<f32>() * z;
                            let mut i = 0;
                            while i + 1 < legal.len() && x >= w8[i] {
                                x -= w8[i];
                                i += 1;
                            }
                            if !use_past {
                                pend.push(Pending {
                                    obs: encode(&s, m),
                                    n_players: s.n(),
                                    mover: m.0,
                                    sims: 1,
                                    root_value: e.value[m.idx()],
                                    policy: legal.iter().enumerate().map(|(j, &st)| (rel_action_id(st, m, s.n()), (j == i) as u32)).collect(),
                                });
                            }
                            engine::apply_step(&mut s, legal[i]);
                        }
                    }
                }
                if !pend.is_empty() {
                    let bytes = record::encode_game(game_seed, &pend, &score::win_share(&s), &score::scores(&s));
                    w.write_game(&bytes).map_err(|e| e.to_string())?;
                    recs.fetch_add(pend.len() as u64, Ordering::Relaxed);
                }
                let d = done_games.fetch_add(1, Ordering::SeqCst) + 1;
                if d % 1000 == 0 {
                    eprintln!("  {d} games, {} records, {:.0}s", recs.load(Ordering::Relaxed), t0.elapsed().as_secs_f32());
                }
            }
        }));
    }
    for h in hs {
        h.join().map_err(|_| "a collector thread panicked".to_string())??;
    }
    let d = done_games.load(Ordering::SeqCst);
    let secs = t0.elapsed().as_secs_f64();
    let summary = format!(
        "{{\"games\":{d},\"records\":{},\"seconds\":{secs:.1},\"games_per_hour\":{:.0}}}",
        recs.load(Ordering::SeqCst),
        d as f64 / secs.max(1e-9) * 3600.0
    );
    if d >= games && !record::stop_requested() {
        record::atomic_write(&out.join("done"), &summary).map_err(|e| e.to_string())?;
    }
    eprintln!("ppo_collect: {summary}");
    Ok(())
}

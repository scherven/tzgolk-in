//! Self-play: play games with a searching agent in every seat and write one
//! record per searched decision (TRAINING.md §3).
//!
//!     selfplay --out DIR --games N --agent SPEC [--threads 14] [--players 4]
//!              [--sets core] [--seed S] [--temp-moves 40] [--full-prob 0.5]
//!              [--fast-sims K] [--beta 0.3] [--temp 8]
//!     selfplay --check-sets SETS   # validate a --sets value, print its mask name
//!     selfplay --replay SEEDHEX --agent SPEC [same flags]   # replay one game
//!
//! A game that panics (an engine bug) is logged to `DIR/failed/SEED.txt`
//! with its seed and the state, skipped, and replaced by another game; the
//! run gives up only if more than max(20, 5%) of the games fail.
//!
//! `--games` is the total wanted in DIR: rerunning the same command after an
//! interruption plays only the missing games. Each finished game is appended
//! to the thread's shard and synced before it is counted. Ctrl-C/SIGTERM once:
//! finish the games in flight and exit (code 130); twice: exit now (in-flight
//! games are lost, finished ones are not).
//!
//! Playout-cap randomization (KataGo): each decision gets a full search (with
//! root noise, recorded) with probability `--full-prob`, else a fast search
//! of `--fast-sims` (no noise, not recorded). Moves are sampled in proportion
//! to visits for the first `--temp-moves` decisions of the game, then greedy.

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use wingspan::agent::{self, AgentSpec, Kind, Player};
use wingspan::encode::{encode, rel_action_id};
use wingspan::engine::{self, Node};
use wingspan::mcts::Utility;
use wingspan::record::{self, Pending, ShardWriter};
use wingspan::score;
use wingspan::state::GameState;

struct Args {
    out: PathBuf,
    games: u64,
    agent: String,
    threads: usize,
    players: u8,
    sets: String,
    seed: u64,
    temp_moves: u32,
    full_prob: f32,
    fast_sims: Option<u32>,
    util: Utility,
}

fn parse_args() -> Result<Args, String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let num = |k: &str, d: f64| -> Result<f64, String> {
        match get(k) {
            Some(v) => v.parse().map_err(|_| format!("bad {k} {v:?}")),
            None => Ok(d),
        }
    };
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    Ok(Args {
        out: PathBuf::from(get("--out").ok_or("--out DIR required")?),
        games: num("--games", 100.0)? as u64,
        agent: get("--agent").ok_or("--agent SPEC required")?,
        threads: num("--threads", cores as f64)? as usize,
        players: num("--players", 4.0)? as u8,
        sets: get("--sets").unwrap_or_else(|| "core".into()),
        seed: num("--seed", 0.0)? as u64,
        temp_moves: num("--temp-moves", 40.0)? as u32,
        full_prob: num("--full-prob", 0.5)? as f32,
        fast_sims: get("--fast-sims").map(|v| v.parse().map_err(|_| "bad --fast-sims".to_string())).transpose()?,
        util: Utility { beta: num("--beta", 0.3)? as f32, temp: num("--temp", 8.0)? as f32 },
    })
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if let Some(i) = raw.iter().position(|x| x == "--check-sets") {
        match agent::parse_sets(raw.get(i + 1).map(|s| s.as_str()).unwrap_or("")) {
            Ok(m) => {
                println!("{}", agent::sets_name(m));
                return;
            }
            Err(e) => {
                eprintln!("selfplay: {e}");
                std::process::exit(2);
            }
        }
    }
    if let Some(i) = raw.iter().position(|x| x == "--replay") {
        // Replay one game by its seed, single-threaded, with the same flags.
        let seed = raw.get(i + 1).and_then(|v| u64::from_str_radix(v.trim_start_matches("0x"), 16).ok());
        let Some(seed) = seed else {
            eprintln!("selfplay: --replay needs the game seed in hex");
            std::process::exit(2);
        };
        match replay(seed) {
            Ok(()) => return,
            Err(e) => {
                eprintln!("selfplay: {e}");
                std::process::exit(1);
            }
        }
    }
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("selfplay: {e}");
            std::process::exit(2);
        }
    };
    if let Err(e) = run(args) {
        eprintln!("selfplay: {e}");
        std::process::exit(1);
    }
}

fn run(args: Args) -> Result<(), String> {
    record::install_signal_handlers();
    if !agent::n_seats_ok(args.players) {
        return Err("--players must be 2..5".into());
    }
    let sets = agent::parse_sets(&args.sets)?;
    let spec = AgentSpec::parse(&args.agent, args.util)?;
    if matches!(spec.kind, Kind::Random | Kind::Greedy(_) | Kind::Greedy2(_) | Kind::Greedy3(_) | Kind::Policy(_)) {
        return Err("self-play needs a searching agent (mcts:...)".into());
    }
    let fast_sims = args.fast_sims.unwrap_or((spec.cfg.sims / 4).max(8));
    std::fs::create_dir_all(&args.out).map_err(|e| format!("{}: {e}", args.out.display()))?;

    // Schema: written once; a directory written by another layout is refused.
    let schema = record::schema_json();
    let sp = args.out.join("schema.json");
    match std::fs::read_to_string(&sp) {
        Ok(old) if old != schema => {
            return Err(format!("{} was written with a different record layout or encoder; use a new --out", sp.display()))
        }
        Ok(_) => {}
        Err(_) => record::atomic_write(&sp, &schema).map_err(|e| e.to_string())?,
    }

    // Resume: repair and count what is already there.
    let mut have_games = 0u64;
    let mut have_recs = 0u64;
    for p in record::shards(&args.out) {
        let (g, r) = record::repair(&p).map_err(|e| e.to_string())?;
        have_games += g;
        have_recs += r;
    }
    let want = args.games.saturating_sub(have_games);
    eprintln!(
        "selfplay: {} has {have_games} games ({have_recs} records); playing {want} more with {} on {} threads, {}p, sets={}",
        args.out.display(),
        spec.spec,
        args.threads,
        args.players,
        args.sets
    );
    let run_json = format!(
        "{{\"agent\":{:?},\"players\":{},\"sets\":{:?},\"temp_moves\":{},\"full_prob\":{},\"sims\":{},\"fast_sims\":{},\"beta\":{},\"temp\":{},\"started\":{}}}",
        spec.spec,
        args.players,
        args.sets,
        args.temp_moves,
        args.full_prob,
        spec.cfg.sims,
        fast_sims,
        args.util.beta,
        args.util.temp,
        now_secs()
    );
    let _ = record::atomic_write(&args.out.join(format!("run-{}.json", now_secs())), &run_json);
    if want == 0 {
        write_progress(&args.out, have_games, have_recs, args.games, 0.0, "done");
        return Ok(());
    }

    let claimed = Arc::new(AtomicU64::new(0));
    let done = Arc::new(AtomicU64::new(0));
    let recs = Arc::new(AtomicU64::new(0));
    let decisions = Arc::new(AtomicU64::new(0));
    let errors = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let fails = Arc::new(AtomicU64::new(0));
    // A systematic bug fails many games: stop rather than burn the run.
    let max_fails = (want / 20).max(20);
    let tag = format!("{}-{}", now_secs(), std::process::id());
    let t0 = Instant::now();
    let mut handles = Vec::new();
    for tid in 0..args.threads {
        let (claimed, done, recs, decisions, errors) =
            (claimed.clone(), done.clone(), recs.clone(), decisions.clone(), errors.clone());
        let spec = spec.clone();
        let path = args.out.join(format!("shard-{tag}-{tid:02}.{}", record::SHARD_EXT));
        let cfg = agent::game_config(args.players, sets);
        let seed = args.seed ^ (tid as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ now_secs().wrapping_mul(0x2545_F491_4F6C_DD1D);
        let (temp_moves, full_prob) = (args.temp_moves, args.full_prob);
        let fails = fails.clone();
        let out_dir = args.out.clone();
        handles.push(std::thread::spawn(move || {
            let mut rng = SmallRng::seed_from_u64(seed);
            let mut player = spec.player(rng.gen());
            let mut writer: Option<ShardWriter> = None;
            loop {
                // Claim a game only while some are left: a failed game gives
                // its claim back, so the total stays exact.
                if record::stop_requested()
                    || claimed.try_update(Ordering::SeqCst, Ordering::SeqCst, |c| (c < want).then_some(c + 1)).is_err()
                {
                    break;
                }
                // Each game is a function of its seed alone (`--replay SEED`).
                let game_seed: u64 = rng.gen();
                let (s, pend, dec) = match play_one(game_seed, cfg, &mut player, fast_sims, temp_moves, full_prob) {
                    Ok(x) => x,
                    Err((msg, s)) => {
                        // One broken game must not take the generation down:
                        // log it, skip it, and let another game take its place.
                        let n = fails.fetch_add(1, Ordering::SeqCst) + 1;
                        log_failure(&out_dir, game_seed, &msg, &s);
                        eprintln!("selfplay: game {game_seed:#018x} failed ({msg}); skipped (failure {n}, see failed/)");
                        if n > max_fails {
                            errors.lock().unwrap().push(format!("{n} games failed; giving up (see {}/failed)", out_dir.display()));
                            break;
                        }
                        claimed.fetch_sub(1, Ordering::SeqCst);
                        continue;
                    }
                };
                decisions.fetch_add(dec as u64, Ordering::Relaxed);
                if pend.is_empty() {
                    // Nothing recorded (no full search): not a game of the
                    // total; give the claim back so the total is reached.
                    claimed.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                let bytes = record::encode_game(game_seed, &pend, &score::win_share(&s), &score::scores(&s));
                if writer.is_none() {
                    match ShardWriter::create(&path) {
                        Ok(w) => writer = Some(w),
                        Err(e) => {
                            errors.lock().unwrap().push(format!("{}: {e}", path.display()));
                            break;
                        }
                    }
                }
                if let Err(e) = writer.as_mut().unwrap().write_game(&bytes) {
                    errors.lock().unwrap().push(format!("{}: {e}", path.display()));
                    break;
                }
                recs.fetch_add(pend.len() as u64, Ordering::SeqCst);
                done.fetch_add(1, Ordering::SeqCst);
            }
        }));
    }

    let mut last_print = Instant::now();
    let mut announced = false;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let finished = handles.iter().all(|h| h.is_finished());
        let d = done.load(Ordering::SeqCst);
        let el = t0.elapsed().as_secs_f64();
        let gph = d as f64 / el * 3600.0;
        if record::stop_requested() && !announced {
            eprintln!("\nselfplay: stop requested; finishing the games in flight (signal again to exit now)");
            announced = true;
        }
        if finished || last_print.elapsed() > Duration::from_secs(15) {
            let r = recs.load(Ordering::SeqCst);
            eprintln!(
                "  {:>6}/{} games  {:>8} records  {:.0} games/h  {:.0} decisions/game  {:.0}s",
                have_games + d,
                args.games,
                have_recs + r,
                gph,
                decisions.load(Ordering::Relaxed) as f64 / d.max(1) as f64,
                el
            );
            write_progress(&args.out, have_games + d, have_recs + r, args.games, gph, if finished { "stopped" } else { "running" });
            last_print = Instant::now();
        }
        if finished {
            break;
        }
    }
    for h in handles {
        let _ = h.join();
    }
    let errs = errors.lock().unwrap();
    if !errs.is_empty() {
        return Err(errs.join("; "));
    }
    let nf = fails.load(Ordering::SeqCst);
    if nf > 0 {
        eprintln!("selfplay: {nf} game(s) failed and were skipped; see {}/failed", args.out.display());
    }
    let total = have_games + done.load(Ordering::SeqCst);
    write_progress(&args.out, total, have_recs + recs.load(Ordering::SeqCst), args.games, 0.0, if total >= args.games { "done" } else { "interrupted" });
    if total < args.games {
        eprintln!("selfplay: interrupted at {total}/{} games; rerun the same command to continue", args.games);
        std::process::exit(130);
    }
    Ok(())
}

/// Play one self-play game from `game_seed` (chance, move sampling and the
/// searches are all seeded from it). A panic anywhere in the game is caught
/// and returned with the state it happened at.
fn play_one(
    game_seed: u64,
    cfg: wingspan::Config,
    player: &mut Player,
    fast_sims: u32,
    temp_moves: u32,
    full_prob: f32,
) -> Result<(GameState, Vec<Pending>, u32), (String, GameState)> {
    let mut rng = SmallRng::seed_from_u64(game_seed);
    player.rng = SmallRng::seed_from_u64(game_seed ^ 0x5EA2_C4ED_0F5E_ED00);
    let mut s = engine::new_game(cfg);
    let mut pend: Vec<Pending> = Vec::new();
    let mut dec = 0u32;
    let r = std::panic::catch_unwind(AssertUnwindSafe(|| loop {
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, o);
            }
            Node::Decision(m) => {
                let full = rng.gen::<f32>() < full_prob;
                let sims = if full { player.default_sims() } else { fast_sims };
                let res = player.search(&s, sims, full).expect("searching agent");
                let temp = if dec < temp_moves { 1.0 } else { 0.0 };
                let step = res.sample(temp, &mut rng);
                if full {
                    pend.push(Pending {
                        obs: encode(&s, m),
                        n_players: s.n(),
                        mover: m.0,
                        sims: sims.min(65535) as u16,
                        root_value: res.root_value,
                        policy: res.steps.iter().map(|&(st, n, _)| (rel_action_id(st, m, s.n()), n)).collect(),
                    });
                }
                engine::apply_step(&mut s, step);
                dec += 1;
            }
        }
    }));
    match r {
        Ok(()) => Ok((s, pend, dec)),
        Err(e) => {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|x| x.to_string()))
                .unwrap_or_else(|| "panic".into());
            Err((msg, s))
        }
    }
}

/// `failed/<seed>.txt`: the seed, the message and the state at the decision.
fn log_failure(dir: &Path, seed: u64, msg: &str, s: &GameState) {
    let d = dir.join("failed");
    let _ = std::fs::create_dir_all(&d);
    let txt = format!(
        "seed {seed:#018x}\nreplay: selfplay --replay {seed:x} {}\nmessage: {msg}\nstack: {:?}\nstate: {s:?}\n",
        std::env::args().skip(1).collect::<Vec<_>>().join(" "),
        s.stack
    );
    let _ = std::fs::write(d.join(format!("{seed:016x}.txt")), txt);
}

/// `--replay SEED` with the run's `--agent`/`--players`/`--sets`/... flags:
/// replay that one game and report how it ends.
fn replay(seed: u64) -> Result<(), String> {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| raw.iter().position(|x| x == k).and_then(|i| raw.get(i + 1)).cloned();
    let util = Utility {
        beta: get("--beta").map(|v| v.parse().unwrap_or(0.3)).unwrap_or(0.3),
        temp: get("--temp").map(|v| v.parse().unwrap_or(8.0)).unwrap_or(8.0),
    };
    let spec = AgentSpec::parse(&get("--agent").ok_or("--agent SPEC required")?, util)?;
    let players: u8 = get("--players").map(|v| v.parse().unwrap_or(4)).unwrap_or(4);
    let sets = agent::parse_sets(&get("--sets").unwrap_or_else(|| "core".into()))?;
    let temp_moves = get("--temp-moves").map(|v| v.parse().unwrap_or(40)).unwrap_or(40);
    let full_prob = get("--full-prob").map(|v| v.parse().unwrap_or(0.5)).unwrap_or(0.5);
    let fast_sims = get("--fast-sims").and_then(|v| v.parse().ok()).unwrap_or((spec.cfg.sims / 4).max(8));
    let mut player = spec.player(0);
    match play_one(seed, agent::game_config(players, sets), &mut player, fast_sims, temp_moves, full_prob) {
        Ok((s, pend, dec)) => {
            eprintln!("game {seed:#x}: ok, {dec} decisions, {} records, scores {:?}", pend.len(), &score::scores(&s)[..players as usize]);
            Ok(())
        }
        Err((msg, s)) => Err(format!("game {seed:#x} failed: {msg}\nstack: {:?}", s.stack)),
    }
}

fn write_progress(dir: &Path, games: u64, recs: u64, target: u64, gph: f64, state: &str) {
    let txt = format!(
        "{{\"state\":{state:?},\"games\":{games},\"records\":{recs},\"target\":{target},\"games_per_hour\":{gph:.1},\"updated\":{}}}",
        now_secs()
    );
    let _ = record::atomic_write(&dir.join("progress.json"), &txt);
}

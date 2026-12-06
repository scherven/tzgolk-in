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
//!
//! Optional modes (IMPROVEMENT-PLAN.md); each is off by default, and with all
//! of them off a game is byte-for-byte what it was before they existed. Their
//! randomness comes from streams of their own (seeded from the game seed), so
//! they never shift the default game's draws.
//!
//!   --value-only K        V1(b): record only K non-forced decisions per game,
//!                         chosen uniformly (reservoir, from the game seed),
//!                         with NO policy target: every legal step is listed
//!                         with 0 visits and `sims` is 0. Use with e.g.
//!                         `--full-prob 0 --fast-sims 16` for many cheap games.
//!   --full-by-kind        I6: full search always on ChooseAction, PlayPick and
//!                         bonus-card choices (a legal `Step::Bonus`); every
//!                         other decision is full with `--full-prob-minor P`
//!                         (default `--full-prob`).
//!   --skip-confident X    I6: do not record a full search whose root prior's
//!                         top probability exceeds X (net prior; uniform 1/k
//!                         for rollout/uniform evaluators). The move is played.
//!   --opponent SPEC --opponent-prob P
//!                         Tier 3: each game, with probability P, 1 or 2 seats
//!                         (uniform; at most players-1) are played by SPEC
//!                         (`Player::act`); their decisions are not recorded.
//!   --policy-target visits|improved
//!                         `visits` (default) records root visit counts.
//!                         `improved` needs `SearchResult::improved_policy`
//!                         (Gumbel completed-Q), not in this build: refused.
//!   `reuse=1` in --agent (or --opponent)
//!                         I7: each seat keeps its own search tree between its
//!                         decisions, within a game. A search that continues a
//!                         tree adds its sims to the carried visits, so the
//!                         recorded policy target (and move sampling) counts
//!                         both, and its mass exceeds `sims`. Root noise is
//!                         still added to a full search's root, but the
//!                         carried visits were made without it.
//!   --fixed-seed          (testing) thread seeds ignore the clock, so the same
//!                         command with --threads 1 writes the same shards.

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
use wingspan::frame::{Frame, Step};
use wingspan::ids::Seat;
use wingspan::mcts::{self, Event, SearchResult, Utility};
use wingspan::nn::Scratch;
use wingspan::record::{self, Pending, ShardWriter};
use wingspan::score;
use wingspan::state::GameState;

#[derive(Clone, Copy, PartialEq, Debug)]
enum PolicyTarget {
    Visits,
    Improved,
}

/// The optional modes (see the header). `Mode::default()` is today's self-play.
#[derive(Clone)]
struct Mode {
    value_only: Option<u32>,
    full_by_kind: bool,
    /// Full-search probability for decisions that are not a "major" kind
    /// under `--full-by-kind` (unused otherwise).
    full_prob_minor: f32,
    skip_confident: Option<f32>,
    opponent: Option<AgentSpec>,
    opponent_prob: f32,
    policy_target: PolicyTarget,
    fixed_seed: bool,
    /// --explore-eps E: at an action choice, a habitat-bonus upgrade or a brown
    /// power offer, play a uniform legal step with probability E (the record
    /// keeps the search's policy target). Its own random stream.
    explore_eps: Option<f32>,
    /// --plan-eps E (agents with planner=1): a uniformly random plan with
    /// probability E at each seat's per-round plan choice.
    plan_eps: f32,
}

/// Parse the optional modes from the command line (shared by runs and `--replay`).
fn parse_mode(a: &[String], full_prob: f32, util: Utility) -> Result<Mode, String> {
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let has = |k: &str| a.iter().any(|x| x == k);
    let f = |k: &str| -> Result<Option<f32>, String> {
        get(k).map(|v| v.parse::<f32>().map_err(|_| format!("bad {k} {v:?}"))).transpose()
    };
    let value_only = match get("--value-only") {
        None => None,
        Some(v) => match v.parse::<u32>() {
            Ok(k) if k >= 1 => Some(k),
            _ => return Err(format!("bad --value-only {v:?} (records per game, >= 1)")),
        },
    };
    let full_by_kind = has("--full-by-kind");
    let full_prob_minor = f("--full-prob-minor")?.unwrap_or(full_prob);
    if has("--full-prob-minor") && !full_by_kind {
        return Err("--full-prob-minor needs --full-by-kind".into());
    }
    let skip_confident = f("--skip-confident")?;
    let opponent = get("--opponent").map(|s| AgentSpec::parse(&s, util)).transpose()?;
    let opponent_prob = match (opponent.is_some(), f("--opponent-prob")?) {
        (true, Some(p)) if (0.0..=1.0).contains(&p) => p,
        (true, _) => return Err("--opponent needs --opponent-prob P in [0, 1]".into()),
        (false, Some(_)) => return Err("--opponent-prob needs --opponent SPEC".into()),
        (false, None) => 0.0,
    };
    let policy_target = match get("--policy-target").as_deref() {
        None | Some("visits") => PolicyTarget::Visits,
        Some("improved") => PolicyTarget::Improved,
        Some(v) => return Err(format!("bad --policy-target {v:?} (visits|improved)")),
    };
    Ok(Mode {
        value_only,
        full_by_kind,
        full_prob_minor,
        skip_confident,
        opponent,
        opponent_prob,
        policy_target,
        fixed_seed: has("--fixed-seed"),
        plan_eps: f("--plan-eps")?.unwrap_or(0.0),
        explore_eps: match f("--explore-eps")? {
            None => None,
            Some(e) if (0.0..=1.0).contains(&e) => Some(e),
            Some(e) => return Err(format!("bad --explore-eps {e} (0..1)")),
        },
    })
}

impl Mode {
    /// The run-json fragment recording the modes (always written, defaults included).
    fn json(&self) -> String {
        let opt = |x: Option<String>| x.unwrap_or_else(|| "null".into());
        format!(
            "\"value_only\":{},\"full_by_kind\":{},\"full_prob_minor\":{},\"skip_confident\":{},\"opponent\":{},\"opponent_prob\":{},\"policy_target\":{:?},\"fixed_seed\":{},\"explore_eps\":{},\"plan_eps\":{}",
            opt(self.value_only.map(|k| k.to_string())),
            self.full_by_kind,
            self.full_prob_minor,
            opt(self.skip_confident.map(|x| x.to_string())),
            opt(self.opponent.as_ref().map(|o| format!("{:?}", o.spec))),
            self.opponent_prob,
            match self.policy_target {
                PolicyTarget::Visits => "visits",
                PolicyTarget::Improved => "improved",
            },
            self.fixed_seed,
            opt(self.explore_eps.map(|x| x.to_string())),
            self.plan_eps,
        )
    }
}

/// Per-thread state the optional modes need.
struct Extra {
    scratch: Scratch,
    opponent: Option<Player>,
}

impl Extra {
    fn new(mode: &Mode) -> Extra {
        Extra { scratch: Scratch::default(), opponent: mode.opponent.as_ref().map(|o| o.player(0)) }
    }
}

/// What one game produced besides its records.
#[derive(Default, Clone, Copy)]
struct GameStats {
    decisions: u32,
    /// Full searches not recorded by `--skip-confident`.
    skipped: u32,
    /// Seats played by `--opponent`.
    opp_seats: u32,
    /// `reuse=1`: searches that continued the seat's previous tree.
    reused: u32,
}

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
    mode: Mode,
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
    let full_prob = num("--full-prob", 0.5)? as f32;
    let util = Utility { beta: num("--beta", 0.3)? as f32, temp: num("--temp", 8.0)? as f32 };
    let mode = parse_mode(&a, full_prob, util)?;
    Ok(Args {
        out: PathBuf::from(get("--out").ok_or("--out DIR required")?),
        games: num("--games", 100.0)? as u64,
        agent: get("--agent").ok_or("--agent SPEC required")?,
        threads: num("--threads", cores as f64)? as usize,
        players: num("--players", 4.0)? as u8,
        sets: get("--sets").unwrap_or_else(|| "core".into()),
        seed: num("--seed", 0.0)? as u64,
        temp_moves: num("--temp-moves", 40.0)? as u32,
        full_prob,
        fast_sims: get("--fast-sims").map(|v| v.parse().map_err(|_| "bad --fast-sims".to_string())).transpose()?,
        util,
        mode,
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
        "{{\"agent\":{:?},\"players\":{},\"sets\":{:?},\"temp_moves\":{},\"full_prob\":{},\"sims\":{},\"fast_sims\":{},\"beta\":{},\"temp\":{},{},\"started\":{}}}",
        spec.spec,
        args.players,
        args.sets,
        args.temp_moves,
        args.full_prob,
        spec.cfg.sims,
        fast_sims,
        args.util.beta,
        args.util.temp,
        args.mode.json(),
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
    let skipped = Arc::new(AtomicU64::new(0));
    let opp_games = Arc::new(AtomicU64::new(0));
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
        let clock = if args.mode.fixed_seed { 0 } else { now_secs() };
        let seed = args.seed ^ (tid as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ clock.wrapping_mul(0x2545_F491_4F6C_DD1D);
        let (temp_moves, full_prob) = (args.temp_moves, args.full_prob);
        let fails = fails.clone();
        let (skipped, opp_games) = (skipped.clone(), opp_games.clone());
        let out_dir = args.out.clone();
        let mode = args.mode.clone();
        handles.push(std::thread::spawn(move || {
            let mut rng = SmallRng::seed_from_u64(seed);
            let mut player = spec.player(rng.gen());
            let mut extra = Extra::new(&mode);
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
                let (s, pend, st) = match play_one(game_seed, cfg, &mut player, fast_sims, temp_moves, full_prob, &mode, &mut extra) {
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
                decisions.fetch_add(st.decisions as u64, Ordering::Relaxed);
                skipped.fetch_add(st.skipped as u64, Ordering::Relaxed);
                if st.opp_seats > 0 {
                    opp_games.fetch_add(1, Ordering::Relaxed);
                }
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
    if args.mode.skip_confident.is_some() {
        eprintln!("selfplay: --skip-confident left {} full searches unrecorded", skipped.load(Ordering::SeqCst));
    }
    if args.mode.opponent.is_some() {
        eprintln!("selfplay: --opponent played in {} games (incl. any not counted)", opp_games.load(Ordering::SeqCst));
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
#[allow(clippy::too_many_arguments)]
fn play_one(
    game_seed: u64,
    cfg: wingspan::Config,
    player: &mut Player,
    fast_sims: u32,
    temp_moves: u32,
    full_prob: f32,
    mode: &Mode,
    extra: &mut Extra,
) -> Result<(GameState, Vec<Pending>, GameStats), (String, GameState)> {
    let mut rng = SmallRng::seed_from_u64(game_seed);
    player.rng = SmallRng::seed_from_u64(game_seed ^ 0x5EA2_C4ED_0F5E_ED00);
    player.plan_eps = mode.plan_eps;
    // The optional modes draw from streams of their own: with every mode off,
    // `rng` and `player.rng` see exactly the draws they always did.
    let mut side = SmallRng::seed_from_u64(game_seed ^ 0x51DE_57EA_0D00_0001);
    let mut xrng = SmallRng::seed_from_u64(game_seed ^ 0xE4B1_0BE5_0D00_0003);
    // reuse=1: never continue another game's tree (or a panicked game's).
    player.reset_tree();
    if let Some(opp) = extra.opponent.as_mut() {
        opp.reset_tree();
    }
    let (hits0, tell) =
        (player.reuse_hits, player.spec.cfg.reuse || extra.opponent.as_ref().is_some_and(|o| o.spec.cfg.reuse));
    let mut s = engine::new_game(cfg);
    let mut pend: Vec<Pending> = Vec::new();
    let mut st = GameStats::default();
    // Seats played by the opponent (bit per seat).
    let mut opp_mask = 0u32;
    if let Some(opp) = extra.opponent.as_mut() {
        opp.rng = SmallRng::seed_from_u64(game_seed ^ 0x0FF0_5EA7_0D00_0002);
        if side.gen::<f32>() < mode.opponent_prob {
            let n = cfg.n_players as usize;
            let k = side.gen_range(1..=2usize).min(n - 1);
            let mut seats: Vec<usize> = (0..n).collect();
            for i in 0..k {
                let j = side.gen_range(i..n);
                seats.swap(i, j);
                opp_mask |= 1 << seats[i];
            }
        }
    }
    st.opp_seats = opp_mask.count_ones();
    // --value-only: a reservoir of (decision index, record) of size K.
    let mut vo_seen = 0u32;
    let mut vo: Vec<(u32, Pending)> = Vec::new();
    let mut dec = 0u32;
    let r = std::panic::catch_unwind(AssertUnwindSafe(|| loop {
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                if tell {
                    observe(player, extra, Event::Chance { frame: *s.stack.top().unwrap(), outcome: o });
                }
                engine::apply_chance(&mut s, o);
            }
            Node::Decision(m) => {
                if opp_mask >> m.idx() & 1 == 1 {
                    let step = extra.opponent.as_mut().unwrap().act(&s);
                    if tell {
                        observe(player, extra, Event::Decision { sig: mcts::state_signature(&s), step });
                    }
                    engine::apply_step(&mut s, step);
                    dec += 1;
                    continue;
                }
                // With --full-by-kind a major decision has p = 1 (the draw is
                // still made, so the stream stays aligned with the default).
                let p = if !mode.full_by_kind {
                    full_prob
                } else if major_decision(&s) {
                    1.0
                } else {
                    mode.full_prob_minor
                };
                let full = rng.gen::<f32>() < p;
                let sims = if full { player.default_sims() } else { fast_sims };
                // planner=1: the mover's committed plan is part of what it sees.
                let sp = player.planned(&s);
                let res = player.search(&s, sims, full).expect("searching agent");
                let temp = if dec < temp_moves { 1.0 } else { 0.0 };
                let mut step = res.sample(temp, &mut rng);
                if let Some(e) = mode.explore_eps {
                    if res.steps.len() > 1 && explore_frame(&s) && xrng.gen::<f32>() < e {
                        step = res.steps[xrng.gen_range(0..res.steps.len())].0;
                    }
                }
                if let Some(k) = mode.value_only {
                    if res.steps.len() > 1 {
                        vo_seen += 1;
                        let slot = if (vo.len() as u32) < k {
                            Some(vo.len())
                        } else {
                            let j = side.gen_range(0..vo_seen);
                            (j < k).then_some(j as usize)
                        };
                        if let Some(slot) = slot {
                            let rec = Pending {
                                obs: encode(&sp, m),
                                n_players: s.n(),
                                mover: m.0,
                                sims: 0,
                                root_value: res.root_value,
                                policy: res.steps.iter().map(|&(st, _, _)| (rel_action_id(st, m, s.n()), 0)).collect(),
                            };
                            if slot == vo.len() {
                                vo.push((dec, rec));
                            } else {
                                vo[slot] = (dec, rec);
                            }
                        }
                    }
                } else if full {
                    let skip = match mode.skip_confident {
                        Some(x) => root_top_prior(player, &s, m, &res, &mut extra.scratch) > x,
                        None => false,
                    };
                    if skip {
                        st.skipped += 1;
                    } else {
                        pend.push(Pending {
                            obs: encode(&sp, m),
                            n_players: s.n(),
                            mover: m.0,
                            sims: sims.min(65535) as u16,
                            root_value: res.root_value,
                            policy: policy_target(&res, m, s.n(), mode.policy_target),
                        });
                    }
                }
                if tell {
                    observe(player, extra, Event::Decision { sig: mcts::state_signature(&s), step });
                }
                engine::apply_step(&mut s, step);
                dec += 1;
            }
        }
    }));
    st.decisions = dec;
    st.reused = player.reuse_hits - hits0;
    if mode.value_only.is_some() {
        vo.sort_by_key(|x| x.0);
        pend = vo.into_iter().map(|x| x.1).collect();
    }
    match r {
        Ok(()) => Ok((s, pend, st)),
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

/// Tell the searchers an event (`reuse=1`; a no-op for a player without it).
fn observe(player: &mut Player, extra: &mut Extra, e: Event) {
    player.observe(e);
    if let Some(o) = extra.opponent.as_mut() {
        o.observe(e);
    }
}

/// `--full-by-kind`: decisions that always get a full search: the turn's
/// action choice, which bird to play, and any bonus-card choice.
/// The decisions --explore-eps perturbs: the turn's action, the habitat-bonus
/// upgrades and brown-power offers.
fn explore_frame(s: &GameState) -> bool {
    let f = format!("{:?}", s.stack.top().unwrap());
    ["ChooseAction", "FoodBonus", "EggBonus", "CardBonus"].iter().any(|k| f.starts_with(k)) || f.contains("OfferBrown")
}

fn major_decision(s: &GameState) -> bool {
    match s.stack.top() {
        Some(Frame::ChooseAction) | Some(Frame::PlayPick { .. }) | Some(Frame::SetupKeepBonus { .. }) => true,
        _ => engine::legal_steps(s).iter().any(|st| matches!(st, Step::Bonus(_))),
    }
}

/// The root prior's top probability (before root noise): the net's prior for
/// a net evaluator, uniform otherwise (rollout/uniform evaluators).
fn root_top_prior(player: &Player, s: &GameState, m: Seat, res: &SearchResult, scratch: &mut Scratch) -> f32 {
    match &player.spec.kind {
        Kind::MctsNet(net) => {
            let legal: Vec<Step> = res.steps.iter().map(|x| x.0).collect();
            net.evaluate(s, m, &legal, scratch).priors.iter().cloned().fold(0.0, f32::max)
        }
        _ => 1.0 / res.steps.len().max(1) as f32,
    }
}

/// The recorded policy target: (relative action id, count) per legal step.
fn policy_target(res: &SearchResult, m: Seat, n: u8, t: PolicyTarget) -> Vec<(u16, u32)> {
    match t {
        PolicyTarget::Visits => res.steps.iter().map(|&(st, v, _)| (rel_action_id(st, m, n), v)).collect(),
        // Gumbel completed-Q target (IMPROVEMENT-PLAN I5) as pseudo visit
        // counts summing to the search's root visits, so the record layout is
        // unchanged.
        PolicyTarget::Improved => {
            let total: u32 = res.steps.iter().map(|x| x.1).sum::<u32>().max(1);
            let pv = record::pseudo_visits(&res.improved_policy(), total);
            res.steps.iter().zip(pv).map(|(&(st, _, _), v)| (rel_action_id(st, m, n), v)).collect()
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
    let mode = parse_mode(&raw, full_prob, util)?;
    let mut player = spec.player(0);
    let mut extra = Extra::new(&mode);
    match play_one(seed, agent::game_config(players, sets), &mut player, fast_sims, temp_moves, full_prob, &mode, &mut extra) {
        Ok((s, pend, st)) => {
            eprintln!(
                "game {seed:#x}: ok, {} decisions, {} reused, {} records, scores {:?}",
                st.decisions,
                st.reused,
                pend.len(),
                &score::scores(&s)[..players as usize]
            );
            // `--dump FILE`: the game's record bytes (determinism checks).
            if let Some(path) = get("--dump") {
                let bytes = record::encode_game(seed, &pend, &score::win_share(&s), &score::scores(&s));
                std::fs::write(&path, bytes).map_err(|e| format!("{path}: {e}"))?;
            }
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

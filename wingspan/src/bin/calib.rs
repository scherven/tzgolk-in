//! Calibration diagnostics (IMPROVEMENT-PLAN.md Tier 0 / Tier 2).
//!
//! ```text
//! calib playout --policies random,greedy3,greedy3:0.1,greedy2:0.25 [--positions 500] [--k 64]
//!               [--source-agent greedy3:0.1] [--sets all] [--players 4] [--seed 1] [--threads 2] [--out FILE.json]
//! calib time --agents "mcts:200:rollout" "mcts:200:rollout,greedy3=0" ... [--decisions 300]
//!               [--sets all] [--players 4] [--seed 1] [--threads 1] [--out FILE.json]
//! calib cardcap --agent greedy3 [--games 200] [--sets all] [--players 4] [--seed 1] [--threads 2]
//!               [--non-forced] [--out FILE.json]
//! ```
//!
//! `cardcap` (Tier 0): plays `games` games with the agent in every seat and, at
//! every decision (or only non-forced ones), encodes the mover's observation
//! and counts `Obs::truncated` (encode cut its card section at CARD_CAP=384,
//! discard pile first). Reports the share of decisions and of games truncated,
//! by round, and the rows the section would need without the cap.
//!
//! `playout` (I4 calibration): plays `positions` games with the source agent in
//! every seat, keeps one decision state per game chosen uniformly among its
//! non-forced decisions (reservoir sampling), and the game's realized final
//! utility and score per seat. For each playout policy it runs `k` playouts,
//! each from its own `determinize(state, mover)` (as search does), and compares
//! the mover's mean playout utility / score with the realized ones.
//! Realized outcomes come from the source agent's continuation, so "bias" is
//! relative to that player, not to perfect play.
//!
//! `time` (Tier 2 time calibration): collects `decisions` states from greedy3
//! self-play and times each agent's decision on every state on one thread
//! (`Player::search` at the spec's sims for searching agents, `Player::act`
//! otherwise). Searching agents are also timed at sims/2 to fit
//! t = a + b*sims, from which the sims count matching the first agent's time
//! is solved.

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use wingspan::agent::{self, AgentSpec, Kind};
use wingspan::determinize::determinize;
use wingspan::engine::{self, Node};
use wingspan::ids::*;
use wingspan::mcts::{self, Playout, Utility};
use wingspan::score;
use wingspan::state::GameState;

struct Args {
    raw: Vec<String>,
}

impl Args {
    fn get(&self, k: &str) -> Option<String> {
        self.raw.iter().position(|x| x == k).and_then(|i| self.raw.get(i + 1)).cloned()
    }
    fn num<T: std::str::FromStr>(&self, k: &str, d: T) -> T {
        match self.get(k) {
            Some(v) => v.parse().unwrap_or_else(|_| die(&format!("bad value for {k}: {v:?}"))),
            None => d,
        }
    }
    /// Every value after `k` up to the next `--flag`.
    fn multi(&self, k: &str) -> Vec<String> {
        match self.raw.iter().position(|x| x == k) {
            None => vec![],
            Some(i) => self.raw[i + 1..].iter().take_while(|x| !x.starts_with("--")).cloned().collect(),
        }
    }
}

fn die(msg: &str) -> ! {
    eprintln!("calib: {msg}");
    std::process::exit(2)
}

fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let cmd = raw.first().cloned().unwrap_or_default();
    let a = Args { raw };
    match cmd.as_str() {
        "playout" => cmd_playout(&a),
        "time" => cmd_time(&a),
        "cardcap" => cmd_cardcap(&a),
        _ => die("usage: calib playout ... | calib time ... | calib cardcap ... (see the source header)"),
    }
}

/// One decision state with its game's realized outcome.
struct Position {
    state: GameState,
    mover: Seat,
    n: u8,
    real_util: [f32; MAX_PLAYERS],
    real_score: [u32; MAX_PLAYERS],
}

/// Play one game with `spec` in every seat; keep one non-forced decision chosen
/// uniformly at random (reservoir of size 1).
fn sample_position(spec: &AgentSpec, cfg: wingspan::Config, util: Utility, seed: u64) -> Option<Position> {
    let mut rng = SmallRng::seed_from_u64(seed);
    let n = cfg.n_players;
    let mut players: Vec<_> = (0..n).map(|q| spec.player(rng.gen::<u64>() ^ q as u64)).collect();
    let mut pick_rng = SmallRng::seed_from_u64(seed ^ 0x9e37_79b9_7f4a_7c15);
    let mut s = engine::new_game(cfg);
    let mut seen = 0u64;
    let mut kept: Option<(GameState, Seat)> = None;
    loop {
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, o);
            }
            Node::Decision(m) => {
                if engine::legal_steps(&s).len() > 1 {
                    seen += 1;
                    if pick_rng.gen_range(0..seen) == 0 {
                        kept = Some((s, m));
                    }
                }
                let st = players[m.idx()].act(&s);
                engine::apply_step(&mut s, st);
            }
        }
    }
    let (state, mover) = kept?;
    Some(Position { state, mover, n, real_util: util.terminal(&s), real_score: score::scores(&s) })
}

/// Generate `count` positions (game i seeded from `seed` and i) on `threads` threads.
fn gen_positions(spec: &AgentSpec, cfg: wingspan::Config, util: Utility, count: usize, seed: u64, threads: usize) -> Vec<Position> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<(usize, Position)>> = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= count {
                    return;
                }
                // A game with no non-forced decision cannot happen in practice; try a fresh seed.
                let mut j = 0u64;
                let p = loop {
                    let gs = seed.wrapping_mul(1_000_003).wrapping_add(i as u64).wrapping_add(j << 40);
                    if let Some(p) = sample_position(spec, cfg, util, gs) {
                        break p;
                    }
                    j += 1;
                };
                out.lock().unwrap().push((i, p));
            });
        }
    });
    let mut v = out.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

fn playout_of_spec(spec: &str) -> Playout {
    match AgentSpec::parse(spec, Utility::default()).unwrap_or_else(|e| die(&e)).kind {
        Kind::Random => Playout::Random,
        Kind::Greedy(e) => Playout::Greedy(e),
        Kind::Greedy2(e) => Playout::Greedy2(e),
        Kind::Greedy3(e) => Playout::Greedy3(e),
        _ => die(&format!("{spec:?} is not a playout policy (random, greedy[:E], greedy2[:E], greedy3[:E])")),
    }
}

fn mean(x: &[f64]) -> f64 {
    if x.is_empty() {
        return f64::NAN;
    }
    x.iter().sum::<f64>() / x.len() as f64
}

fn corr(x: &[f64], y: &[f64]) -> f64 {
    let (mx, my) = (mean(x), mean(y));
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (a, b) in x.iter().zip(y) {
        sxy += (a - mx) * (b - my);
        sxx += (a - mx) * (a - mx);
        syy += (b - my) * (b - my);
    }
    sxy / (sxx * syy).sqrt()
}

/// bias, RMSE, correlation of predictions vs realized values.
fn compare(pred: &[f64], real: &[f64]) -> Value {
    let d: Vec<f64> = pred.iter().zip(real).map(|(p, r)| p - r).collect();
    json!({
        "bias": mean(&d),
        "rmse": mean(&d.iter().map(|x| x * x).collect::<Vec<_>>()).sqrt(),
        "corr": corr(pred, real),
        "pred_mean": mean(pred),
        "real_mean": mean(real),
    })
}

fn cmd_playout(a: &Args) {
    let policies: Vec<String> = a
        .get("--policies")
        .unwrap_or_else(|| "random,greedy3,greedy3:0.1,greedy2:0.25".into())
        .split(',')
        .map(|s| s.to_string())
        .collect();
    let pols: Vec<Playout> = policies.iter().map(|p| playout_of_spec(p)).collect();
    let count: usize = a.num("--positions", 500);
    let k: usize = a.num("--k", 64);
    let source = a.get("--source-agent").unwrap_or_else(|| "greedy3:0.1".into());
    let sets_s = a.get("--sets").unwrap_or_else(|| "all".into());
    let sets = agent::parse_sets(&sets_s).unwrap_or_else(|e| die(&e));
    let n: u8 = a.num("--players", 4);
    if !agent::n_seats_ok(n) {
        die("bad --players");
    }
    let seed: u64 = a.num("--seed", 1);
    let threads: usize = a.num("--threads", 2).max(1);
    let util = Utility::default();
    let spec = AgentSpec::parse(&source, util).unwrap_or_else(|e| die(&e));
    let cfg = agent::game_config(n, sets);

    let t0 = Instant::now();
    let pos = gen_positions(&spec, cfg, util, count, seed, threads);
    eprintln!("calib: {} positions from {source} in {:.1}s", pos.len(), t0.elapsed().as_secs_f64());

    let real_u: Vec<f64> = pos.iter().map(|p| p.real_util[p.mover.idx()] as f64).collect();
    let real_s: Vec<f64> = pos.iter().map(|p| p.real_score[p.mover.idx()] as f64).collect();
    // Reference predictor: the equal share 1/n.
    let eq: Vec<f64> = pos.iter().map(|p| 1.0 / p.n as f64).collect();

    let mut rows = Vec::new();
    let mut table = Vec::new();
    for (pi, (name, &pol)) in policies.iter().zip(&pols).enumerate() {
        // Per position: (mean util, sd util, mean score, sd score, total seconds).
        let next = AtomicUsize::new(0);
        let res: Mutex<Vec<(usize, [f64; 5])>> = Mutex::new(Vec::new());
        std::thread::scope(|sc| {
            for _ in 0..threads {
                sc.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= pos.len() {
                        return;
                    }
                    let p = &pos[i];
                    let mut rng = SmallRng::seed_from_u64(
                        seed.wrapping_mul(0x2545_f491_4f6c_dd1d) ^ (i as u64) << 8 ^ pi as u64,
                    );
                    let (mut su, mut suu, mut ss, mut sss) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
                    let t = Instant::now();
                    for _ in 0..k {
                        let mut s = determinize(&p.state, p.mover, &mut rng);
                        mcts::playout(&mut s, &mut rng, pol);
                        let u = util.terminal(&s)[p.mover.idx()] as f64;
                        let sc = score::scores(&s)[p.mover.idx()] as f64;
                        su += u;
                        suu += u * u;
                        ss += sc;
                        sss += sc * sc;
                    }
                    let secs = t.elapsed().as_secs_f64();
                    let kf = k as f64;
                    let sd = |s: f64, s2: f64| if k > 1 { ((s2 - s * s / kf) / (kf - 1.0)).max(0.0).sqrt() } else { 0.0 };
                    res.lock().unwrap().push((i, [su / kf, sd(su, suu), ss / kf, sd(ss, sss), secs]));
                });
            }
        });
        let mut r = res.into_inner().unwrap();
        r.sort_by_key(|x| x.0);
        let col = |j: usize| r.iter().map(|x| x.1[j]).collect::<Vec<f64>>();
        let (pu, sdu, ps, sds, secs) = (col(0), col(1), col(2), col(3), col(4));
        let ms = 1000.0 * secs.iter().sum::<f64>() / (pos.len() * k) as f64;
        let cu = compare(&pu, &real_u);
        let cs = compare(&ps, &real_s);
        table.push((name.clone(), cu.clone(), mean(&sdu), cs.clone(), mean(&sds), ms));
        rows.push(json!({
            "policy": name,
            "playout": format!("{pol:?}"),
            "utility": cu,
            "utility_playout_sd": mean(&sdu),
            "score": cs,
            "score_playout_sd": mean(&sds),
            "ms_per_playout": ms,
        }));
        eprintln!("calib: {name} done ({:.1}s elapsed)", t0.elapsed().as_secs_f64());
    }

    println!(
        "playout calibration: {} positions from {source}, k={k}, {n}p, sets {}, seed {seed}",
        pos.len(),
        agent::sets_name(sets)
    );
    println!("caveat: realized outcomes are the {source} continuation; bias is relative to that player.");
    println!(
        "{:<16} {:>8} {:>7} {:>6} {:>7} | {:>7} {:>6} {:>5} {:>6} | {:>8}",
        "policy", "u.bias", "u.rmse", "u.corr", "u.sd1", "s.bias", "s.rmse", "s.corr", "s.sd1", "ms/play"
    );
    let f = |v: &Value, k: &str| v[k].as_f64().unwrap_or(f64::NAN);
    for (name, cu, sdu, cs, sds, ms) in &table {
        println!(
            "{:<16} {:>+8.4} {:>7.4} {:>6.3} {:>7.4} | {:>+7.2} {:>6.2} {:>5.3} {:>6.2} | {:>8.3}",
            name,
            f(cu, "bias"),
            f(cu, "rmse"),
            f(cu, "corr"),
            sdu,
            f(cs, "bias"),
            f(cs, "rmse"),
            f(cs, "corr"),
            sds,
            ms
        );
    }
    let eqc = compare(&eq, &real_u);
    println!(
        "{:<16} {:>+8.4} {:>7.4}    (predict 1/n; realized mover utility mean {:.4}, score mean {:.2})",
        "[equal share]",
        f(&eqc, "bias"),
        f(&eqc, "rmse"),
        mean(&real_u),
        mean(&real_s)
    );

    let out = json!({
        "command": "playout",
        "args": {
            "policies": policies, "positions": count, "k": k, "source_agent": source,
            "sets": agent::sets_name(sets), "players": n, "seed": seed, "threads": threads,
            "utility": {"beta": util.beta, "temp": util.temp},
            "position_sampling": "one non-forced decision per source game, uniform (reservoir)",
        },
        "caveat": "realized outcomes come from source-agent play; bias is relative to that player's continuation",
        "realized": {"utility_mean": mean(&real_u), "score_mean": mean(&real_s)},
        "equal_share_baseline": eqc,
        "policies": rows,
        "definitions": {
            "bias": "mean over positions of (mean of k playouts for the mover) - realized",
            "rmse": "root mean square of that difference",
            "corr": "Pearson correlation across positions of playout mean vs realized",
            "playout_sd": "mean over positions of the SD of single playouts (per-leaf noise)",
            "ms_per_playout": "wall time per playout incl. determinize, single-thread equivalent",
        },
    });
    write_out(a, &out);
}

fn write_out(a: &Args, v: &Value) {
    if let Some(path) = a.get("--out") {
        std::fs::write(&path, serde_json::to_string_pretty(v).unwrap()).unwrap_or_else(|e| die(&format!("{path}: {e}")));
        eprintln!("calib: wrote {path}");
    }
}

fn median(mut x: Vec<f64>) -> f64 {
    x.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if x.is_empty() {
        f64::NAN
    } else if x.len() % 2 == 1 {
        x[x.len() / 2]
    } else {
        0.5 * (x[x.len() / 2 - 1] + x[x.len() / 2])
    }
}

fn is_search(spec: &AgentSpec) -> bool {
    matches!(spec.kind, Kind::MctsRollout | Kind::MctsUniform | Kind::MctsNet(_))
}

/// ms per decision for each state, single thread.
fn time_states(spec: &AgentSpec, states: &[GameState], sims: Option<u32>, seed: u64) -> Vec<f64> {
    let mut pl = spec.player(seed);
    states
        .iter()
        .map(|s| {
            let t = Instant::now();
            match sims {
                Some(n) => {
                    std::hint::black_box(pl.search(s, n, false));
                }
                None => {
                    std::hint::black_box(pl.act(s));
                }
            }
            1000.0 * t.elapsed().as_secs_f64()
        })
        .collect()
}

fn cmd_time(a: &Args) {
    let agents = a.multi("--agents");
    if agents.is_empty() {
        die("--agents SPEC [SPEC ...] required");
    }
    let count: usize = a.num("--decisions", 300);
    let sets_s = a.get("--sets").unwrap_or_else(|| "all".into());
    let sets = agent::parse_sets(&sets_s).unwrap_or_else(|e| die(&e));
    let n: u8 = a.num("--players", 4);
    let seed: u64 = a.num("--seed", 1);
    let threads: usize = a.num("--threads", 1).max(1);
    if threads != 1 {
        eprintln!("calib: note: timing always runs on one thread; --threads only parallelizes state generation");
    }
    let util = Utility::default();
    let specs: Vec<AgentSpec> = agents.iter().map(|s| AgentSpec::parse(s, util).unwrap_or_else(|e| die(&e))).collect();
    let src = AgentSpec::parse("greedy3", util).unwrap();
    let pos = gen_positions(&src, agent::game_config(n, sets), util, count, seed, threads);
    let states: Vec<GameState> = pos.iter().map(|p| p.state).collect();
    eprintln!("calib: {} decision states from greedy3 self-play", states.len());

    // Warm-up (caches, lazy statics) on a few states, discarded.
    for sp in &specs {
        let w = &states[..states.len().min(3)];
        time_states(sp, w, if is_search(sp) { Some(sp.cfg.sims.min(16)) } else { None }, seed);
    }

    struct Row {
        spec: String,
        sims: Option<u32>,
        mean: f64,
        median: f64,
        half: Option<(u32, f64)>,
        fit: Option<(f64, f64)>,
    }
    let mut rows: Vec<Row> = Vec::new();
    for (i, sp) in specs.iter().enumerate() {
        let sims = if is_search(sp) { Some(sp.cfg.sims) } else { None };
        let t = time_states(sp, &states, sims, seed ^ i as u64);
        let (mut half, mut fit) = (None, None);
        if let Some(s1) = sims {
            let s2 = (s1 / 2).max(1);
            if s2 < s1 {
                let t2 = mean(&time_states(sp, &states, Some(s2), seed ^ i as u64 ^ 0xabc));
                let b = (mean(&t) - t2) / (s1 - s2) as f64;
                let a0 = mean(&t) - b * s1 as f64;
                half = Some((s2, t2));
                fit = Some((a0, b));
            }
        }
        eprintln!("calib: timed {}", sp.spec);
        rows.push(Row { spec: sp.spec.clone(), sims, mean: mean(&t), median: median(t), half, fit });
    }

    let target = rows[0].mean;
    println!(
        "time calibration: {} states (greedy3 self-play, {n}p, sets {}), single thread, seed {seed}",
        states.len(),
        agent::sets_name(sets)
    );
    println!(
        "{:<36} {:>6} {:>9} {:>9} {:>14} {:>16} {:>10}",
        "agent", "sims", "ms.mean", "ms.median", "ms@sims/2", "fit a+b*sims", "eq.sims"
    );
    let mut jrows = Vec::new();
    for r in &rows {
        let eq = r.fit.map(|(a0, b)| if b > 0.0 { ((target - a0) / b).round().max(1.0) } else { f64::NAN });
        let lin = match (r.half, r.fit) {
            // Linearity: ratio of measured time at sims/2 to half the time at sims (1 = proportional).
            (Some((_, t2)), Some(_)) => Some(t2 / (r.mean / 2.0)),
            _ => None,
        };
        println!(
            "{:<36} {:>6} {:>9.2} {:>9.2} {:>14} {:>16} {:>10}",
            r.spec,
            r.sims.map(|s| s.to_string()).unwrap_or("-".into()),
            r.mean,
            r.median,
            r.half.map(|(s, t)| format!("{t:.2}@{s}")).unwrap_or("-".into()),
            r.fit.map(|(a0, b)| format!("{a0:.2}+{b:.4}s")).unwrap_or("-".into()),
            eq.map(|x| format!("{x:.0}")).unwrap_or("-".into()),
        );
        jrows.push(json!({
            "agent": r.spec, "sims": r.sims, "ms_mean": r.mean, "ms_median": r.median,
            "ms_mean_half_sims": r.half.map(|x| json!({"sims": x.0, "ms_mean": x.1})),
            "fit_ms": r.fit.map(|(a0, b)| json!({"intercept": a0, "per_sim": b})),
            "half_vs_proportional": lin,
            "sims_matching_first_agent": eq,
        }));
    }
    println!("eq.sims: sims at which this agent's fitted time equals the first agent's mean ({target:.2} ms).");
    let out = json!({
        "command": "time",
        "args": {"agents": agents, "decisions": count, "sets": agent::sets_name(sets), "players": n,
                 "seed": seed, "threads": threads, "state_source": "greedy3 self-play, one non-forced decision per game"},
        "target_ms": target,
        "agents": jrows,
    });
    write_out(a, &out);
}

// ---------------------------------------------------------------------------
// cardcap (Tier 0): how often encode's card section hits CARD_CAP
// ---------------------------------------------------------------------------

/// Per-round tallies of encoded decisions.
#[derive(Default, Clone)]
struct CapTally {
    decisions: u64,
    truncated: u64,
    /// Sum and max of the card rows the section would hold without the cap.
    rows_sum: u64,
    rows_max: u64,
}

impl CapTally {
    fn add(&mut self, o: &CapTally) {
        self.decisions += o.decisions;
        self.truncated += o.truncated;
        self.rows_sum += o.rows_sum;
        self.rows_max = self.rows_max.max(o.rows_max);
    }
}

/// Card rows `encode(s, me)` would hold without CARD_CAP. Exact when not
/// truncated (`o.cards.len()`); when truncated, the kept non-discard rows plus
/// the whole discard section (bird discard pile + hummingbird discards), which
/// is the section encode cuts. (If the non-discard rows alone overflowed, the
/// final cut also dropped some of them and this is a lower bound.)
fn rows_uncapped(s: &GameState, o: &wingspan::encode::Obs) -> u64 {
    use wingspan::encode::{HSEC_DISCARD, N_BIRD_SECS, N_BONUS_SECS, SEC_DISCARD};
    use wingspan::frame::{N_BONUS_IDS, N_CARD_IDS};
    if !o.truncated {
        return o.cards.len() as u64;
    }
    let n_hum = wingspan::data::N_HUM;
    let bird_lo = (SEC_DISCARD * N_CARD_IDS) as u16;
    let bird_hi = ((SEC_DISCARD + 1) * N_CARD_IDS) as u16;
    let hum_lo = (N_BIRD_SECS * N_CARD_IDS + N_BONUS_SECS * N_BONUS_IDS + HSEC_DISCARD * n_hum) as u16;
    let hum_hi = hum_lo + n_hum as u16;
    let kept_other = o.cards.iter().filter(|&&r| !((bird_lo..bird_hi).contains(&r) || (hum_lo..hum_hi).contains(&r))).count();
    let hum = (0..n_hum).filter(|&i| s.hum_discard >> i & 1 == 1).count();
    (kept_other + s.discard.len() as usize + hum) as u64
}

/// One game with `spec` in every seat; tally every decision's encoding by round.
fn cardcap_game(spec: &AgentSpec, cfg: wingspan::Config, seed: u64, all: bool) -> (Vec<CapTally>, bool) {
    let mut rng = SmallRng::seed_from_u64(seed);
    let n = cfg.n_players;
    let mut players: Vec<_> = (0..n).map(|q| spec.player(rng.gen::<u64>() ^ q as u64)).collect();
    let mut s = engine::new_game(cfg);
    let mut by_round = vec![CapTally::default(); 8];
    let mut any = false;
    loop {
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, o);
            }
            Node::Decision(m) => {
                if all || engine::legal_steps(&s).len() > 1 {
                    let o = wingspan::encode::encode(&s, m);
                    let rows = rows_uncapped(&s, &o);
                    let t = &mut by_round[(s.round as usize).min(7)];
                    t.decisions += 1;
                    t.truncated += o.truncated as u64;
                    t.rows_sum += rows;
                    t.rows_max = t.rows_max.max(rows);
                    any |= o.truncated;
                }
                let st = players[m.idx()].act(&s);
                engine::apply_step(&mut s, st);
            }
        }
    }
    (by_round, any)
}

fn cmd_cardcap(a: &Args) {
    use wingspan::encode::CARD_CAP;
    let spec_s = a.get("--agent").unwrap_or_else(|| "greedy3".into());
    let games: usize = a.num("--games", 200);
    let sets_s = a.get("--sets").unwrap_or_else(|| "all".into());
    let sets = agent::parse_sets(&sets_s).unwrap_or_else(|e| die(&e));
    let n: u8 = a.num("--players", 4);
    let seed: u64 = a.num("--seed", 1);
    let threads: usize = a.num("--threads", 2).max(1);
    // Selfplay records forced decisions too; --non-forced counts only the rest.
    let all = !a.raw.iter().any(|x| x == "--non-forced");
    let spec = AgentSpec::parse(&spec_s, Utility::default()).unwrap_or_else(|e| die(&e));
    let cfg = agent::game_config(n, sets);
    let next = AtomicUsize::new(0);
    let acc: Mutex<(Vec<CapTally>, u64)> = Mutex::new((vec![CapTally::default(); 8], 0));
    let t0 = Instant::now();
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= games {
                    return;
                }
                let gs = seed.wrapping_mul(1_000_003).wrapping_add(i as u64);
                let (t, any) = cardcap_game(&spec, cfg, gs, all);
                let mut g = acc.lock().unwrap();
                for (x, y) in g.0.iter_mut().zip(t.iter()) {
                    x.add(y);
                }
                g.1 += any as u64;
            });
        }
    });
    let (by_round, games_trunc) = acc.into_inner().unwrap();
    let mut tot = CapTally::default();
    for t in &by_round {
        tot.add(t);
    }
    let share = |a: u64, b: u64| if b == 0 { 0.0 } else { a as f64 / b as f64 };
    println!(
        "CARD_CAP ({CARD_CAP}) truncation: {games} games, {} ({n}p, sets {}), {} decisions{}, {:.0}s",
        spec.spec,
        agent::sets_name(sets),
        tot.decisions,
        if all { "" } else { " (non-forced)" },
        t0.elapsed().as_secs_f64()
    );
    println!(
        "  decisions truncated {} ({:.3}%)   games with any truncation {games_trunc} ({:.2}%)   max rows {}",
        tot.truncated,
        100.0 * share(tot.truncated, tot.decisions),
        100.0 * share(games_trunc, games as u64),
        tot.rows_max
    );
    println!("  {:<6} {:>10} {:>10} {:>8} {:>10} {:>9}", "round", "decisions", "truncated", "share%", "mean.rows", "max.rows");
    let mut jr = Vec::new();
    for (r, t) in by_round.iter().enumerate() {
        if t.decisions == 0 {
            continue;
        }
        println!(
            "  {:<6} {:>10} {:>10} {:>8.3} {:>10.1} {:>9}",
            r,
            t.decisions,
            t.truncated,
            100.0 * share(t.truncated, t.decisions),
            t.rows_sum as f64 / t.decisions as f64,
            t.rows_max
        );
        jr.push(json!({"round": r, "decisions": t.decisions, "truncated": t.truncated,
                       "share": share(t.truncated, t.decisions),
                       "mean_rows": t.rows_sum as f64 / t.decisions as f64, "max_rows": t.rows_max}));
    }
    println!("  round = GameState::round, 0-based (0 includes setup; 4 = decisions after round 4 ends); rows = card rows without the cap.");
    let out = json!({
        "command": "cardcap",
        "args": {"agent": spec.spec, "games": games, "sets": agent::sets_name(sets), "players": n,
                 "seed": seed, "threads": threads, "decisions": if all { "all" } else { "non-forced" }},
        "card_cap": CARD_CAP,
        "decisions": tot.decisions, "truncated": tot.truncated, "share": share(tot.truncated, tot.decisions),
        "games_truncated": games_trunc, "games_share": share(games_trunc, games as u64),
        "max_rows": tot.rows_max,
        "by_round": jr,
        "method": "Obs::truncated from encode() at every decision; rows without the cap = kept non-discard rows + discard pile + hummingbird discards",
    });
    write_out(a, &out);
}

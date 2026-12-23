//! The commands a game layer exposes. Each is generic over the game, so a
//! layer's binary is one line: `fn main() { selfplay::cli::main::<MyGame>() }`.
//!
//! ```text
//! <bin> spec
//! <bin> collect --net NET --out DIR --games N [--players 2] [--threads 12]
//!               [--lanes 64] [--seed 1] [--temp 1] [--past NET2 --past-prob 0.2]
//!               [--plan P --plan-prob F --plan-seats 1]   (in a fraction F of
//!               games, that many recorded seats follow forced plan P:
//!               `Game::plan_moves`)
//!               [--opp SPEC --opp-seats N --opp-prob 1]   (in that share of
//!               games, N random seats (default all but one) are played by
//!               SPEC and not recorded: exploiter runs)
//!               [--explore-prob F --explore-len 12 --explore-temp inf
//!                --explore-mid 0]   (untrained windows: in a share F of
//!               games the first r decisions, r ~ exponential with mean
//!               --explore-len, are played at --explore-temp (inf = uniform)
//!               and not recorded; with --explore-mid M > 0, instead 1-3
//!               decisions starting at a random decision below M)
//!               [--styles K --style-prob P]   (style slots: in a share P
//!               of games one recorded seat plays the net's slot 1..K-1,
//!               uniformly; its records carry the slot)
//!               [--starts FILE.jsonl --start-prob P]   (a share P of games
//!               start from an archived position: lines {"cell","n","deal",
//!               "prefix":[actions]}; a cell is picked uniformly, then a
//!               position in it)
//! <bin> arena --a SPEC --b SPEC [--deals 200] [--players 2] [--threads 12]
//!             [--seed 7] [--out FILE.json] [--log GAMES.bin.zst] [--quiet]
//!             [--a-until PHASE --a-then SPEC]   (A's seat is played by the
//!             --a-then agent from game phase PHASE on: `Game::phase`)
//!             [--results FILE.jsonl]   (every game's deal, seat of A, scores)
//!             [--resume]   (games already in FILE.jsonl count and aren't played again)
//!             [--once]   (each deal once, A in seat 0: for an agent against
//!             itself, whose other seatings repeat the same game)
//! <bin> bank --net NET --out FILE.jsonl --games N ... (see `bank`)
//! <bin> replay-check --log GAMES.bin.zst [--players 2]
//! <bin> stats --log GAMES.bin.zst [--max N] [--every K] [--threads 1]
//! ```
//!
//! Policy SPEC: `net:PATH` (argmax), `net:PATH@T` (sample at temperature T),
//! `net:PATH~K` plays the net's style slot K (with @T after it if wanted),
//! `net:PATH^M` asks the net in the game's mode M instead of the one it was
//! trained in (`Game::set_mode`; after ~K, before @T),
//! each with `#GROUP=MULT,...` appended to scale the odds of the game's
//! action groups (`spec.action_groups`; MULT 0 removes them),
//! `search:PATH@SIMS[,K]` or `search:PATH@key=v,...` (Gumbel root search;
//! keys in `SearchCfg::parse`),
//! `bot:NAME` (the game's scripted bots), `random`.
//!
//! **collect** writes DIR/sNN/ (training shards, one per thread),
//! DIR/games-NN.bin.zst (game logs), DIR/notes.jsonl (the game's
//! diagnostic lines, e.g. refused actions; only if there are any) and,
//! last, DIR/done (JSON). A DIR
//! without `done` is incomplete and should be deleted. A logged game's tag
//! is its index, plus (in the upper 32 bits) how many leading decisions
//! were not the trained policy's (a start prefix, an explore window from
//! the start), so tools can skip them.
//!
//! **stats** replays logged games (every K-th, at most N of them) and
//! prints one JSON line per game, in log order: {"i" (index in the log),
//! "deal", "tag", "pre" (the tag's upper 32 bits: leading decisions not the
//! trained policy's), "policies", "scores", "game" (`Game::stats`, if the
//! game has any)}; "unfinished": true if the game was not over after its
//! last logged action (it was stopped by something replay does not
//! reproduce, e.g. a wall-clock cap); "error" instead of "game" if the
//! replay failed. The player count comes from the log.
//!
//! **arena** plays paired deals: each deal is played once per seat
//! rotation, with A in one seat and B in every other, so both sides get the
//! same cards. The unit of the confidence interval is the deal.

use crate::game::{Game, Spec};
use crate::nn::Net;
use crate::progress::Bar;
use crate::records::{read_game_log, GameLogWriter, ShardWriter};
use crate::runner::{play, replay_from, GameResult, Policy, Pool, Setup};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// Stack of every thread that plays games. MTG's engine recurses deeply, more
/// so inside a look-ahead: the default 2 MB overflowed in training on Windows.
pub const STACK: usize = 256 << 20;

pub struct Args {
    kv: HashMap<String, String>,
    flags: Vec<String>,
}

impl Args {
    pub fn parse(v: &[String]) -> Args {
        let mut kv = HashMap::new();
        let mut flags = Vec::new();
        let mut i = 0;
        while i < v.len() {
            let a = &v[i];
            if let Some(k) = a.strip_prefix("--") {
                if i + 1 < v.len() && !v[i + 1].starts_with("--") {
                    kv.insert(k.to_string(), v[i + 1].clone());
                    i += 2;
                    continue;
                }
                flags.push(k.to_string());
            }
            i += 1;
        }
        Args { kv, flags }
    }
    pub fn get(&self, k: &str) -> Option<&str> {
        self.kv.get(k).map(String::as_str)
    }
    pub fn num<T: std::str::FromStr>(&self, k: &str, d: T) -> T {
        self.get(k).and_then(|s| s.parse().ok()).unwrap_or(d)
    }
    pub fn req(&self, k: &str) -> &str {
        self.get(k).unwrap_or_else(|| die(&format!("--{k} is required")))
    }
    pub fn flag(&self, k: &str) -> bool {
        self.flags.iter().any(|f| f == k)
    }
}

pub fn die(msg: &str) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(2)
}

pub fn main<G: Game>() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let cmd = v.first().cloned().unwrap_or_default();
    let a = Args::parse(&v[1.min(v.len())..]);
    match cmd.as_str() {
        "spec" => {
            let mut j = G::spec().to_json();
            if let Some(e) = G::entities() {
                j["entity"] = e.header_json();
            }
            if let Some(b) = G::built_from() {
                j["sources"] = b;
            }
            println!("{}", serde_json::to_string_pretty(&j).unwrap())
        }
        "entities" => {
            // <bin> entities OUT: the entity rows as f32 (header: `spec`'s "entity").
            let out = v.get(1).unwrap_or_else(|| die("usage: <bin> entities OUT"));
            let e = G::entities().unwrap_or_else(|| die("this game has no entity table"));
            e.write(std::path::Path::new(out)).unwrap_or_else(|err| die(&format!("{out}: {err}")));
        }
        "collect" => collect::<G>(&a),
        "arena" => {
            let r = arena::<G>(&a);
            println!("{}", serde_json::to_string(&r).unwrap());
        }
        "bank" => crate::bank::main::<G>(&a),
        "replay-check" => replay_check::<G>(&a),
        "stats" => stats::<G>(&a),
        _ => die("usage: <bin> spec | entities OUT | collect | arena | bank | replay-check | stats (see selfplay/src/cli.rs)"),
    }
}

/// `GROUP=MULT,...` -> per action id log-multipliers.
fn parse_bias(s: &str, spec: &Spec) -> Vec<f32> {
    let mut bias = vec![0.0f32; spec.n_actions];
    for part in s.split(',') {
        let (g, m) = part.split_once('=').unwrap_or_else(|| die(&format!("bad bias {part:?} (GROUP=MULT)")));
        let m: f32 = m.parse().unwrap_or_else(|_| die(&format!("bad multiplier in {part:?}")));
        let ids = &spec.action_groups.iter().find(|(n, _)| n == g).unwrap_or_else(|| die(&format!("no action group {g:?}"))).1;
        for &a in ids {
            bias[a as usize] += m.ln();
        }
    }
    bias
}

/// A parsed policy SPEC (nets loaded once, shared by threads).
pub enum Agent<G: Game> {
    /// Net, temperature, action-group bias, style slot.
    Net(Net, f32, Option<Vec<f32>>, u8),
    Search(Net, crate::search::SearchCfg),
    /// Bot, and how the game asks it (`Game::bot_mode`).
    Bot(crate::game::BotFn<G>, u8),
    Random,
}

impl<G: Game> Agent<G> {
    pub fn parse(s: &str, spec: &Spec) -> Agent<G> {
        if let Some(rest) = s.strip_prefix("net:") {
            let (rest, bias) = match rest.split_once('#') {
                Some((r, b)) => (r, Some(parse_bias(b, spec))),
                None => (rest, None),
            };
            let (path, temp) = match rest.rsplit_once('@') {
                Some((p, t)) => (p, t.parse().unwrap_or_else(|_| die(&format!("bad temperature in {s}")))),
                None => (rest, 0.0),
            };
            let (path, mode) = match path.rsplit_once('^') {
                Some((p, m)) => (p, Some(m.parse().unwrap_or_else(|_| die(&format!("bad mode in {s}"))))),
                None => (path, None),
            };
            let (path, style) = match path.rsplit_once('~').and_then(|(p, k)| Some((p, k.parse::<u8>().ok()?))) {
                Some((p, k)) => (p, k),
                None => (path, 0u8),
            };
            let mut net = Net::load_for::<G>(path, spec).unwrap_or_else(|e| die(&e.to_string()));
            net.mode = mode.unwrap_or(net.mode);
            if style as usize >= net.n_styles.max(1) {
                die(&format!("{s}: the net has {} style slots", net.n_styles));
            }
            Agent::Net(net, temp, bias, style)
        } else if let Some(rest) = s.strip_prefix("search:") {
            // search:PATH@SIMS[,K] or search:PATH@sims=64,k=8,norm=10,same=1,end=0
            let (path, opt) = rest.rsplit_once('@').unwrap_or((rest, "64"));
            let cfg = crate::search::SearchCfg::parse(opt).unwrap_or_else(|e| die(&format!("{e} in {s}")));
            let net = Net::load_for::<G>(path, spec).unwrap_or_else(|e| die(&e.to_string()));
            Agent::Search(net, cfg)
        } else if let Some(name) = s.strip_prefix("bot:") {
            Agent::Bot(G::bot(name).unwrap_or_else(|| die(&format!("no bot {name:?} in {}", spec.game))), G::bot_mode(name))
        } else if s == "random" {
            Agent::Random
        } else {
            die(&format!("bad policy spec {s:?}"))
        }
    }
    /// How the game should ask this agent (`Game::set_mode`).
    pub fn mode(&self) -> u8 {
        match self {
            Agent::Net(n, ..) | Agent::Search(n, _) => n.mode,
            Agent::Bot(_, m) => *m,
            Agent::Random => G::bot_mode("random"),
        }
    }
    pub fn policy(&self) -> Policy<'_, G> {
        match self {
            Agent::Net(n, t, b, k) => Policy::Net { net: n, temp: *t, bias: b.as_deref(), style: *k },
            Agent::Search(n, c) => Policy::Search { net: n, cfg: *c },
            Agent::Bot(f, _) => Policy::Bot(*f),
            Agent::Random => Policy::Random,
        }
    }
}

/// Run `setups` over `threads` threads; `done` gets every finished game. The
/// threads share one queue, and each game has its own random streams (see
/// `runner::Pool`), so the games played depend on `seed` and the setups only,
/// not on `threads` or `lanes`. `lanes` (games in flight per thread) is cut to
/// a quarter of a thread's share, so that games are still queued while the
/// first ones finish.
pub fn run_parallel<G: Game>(
    spec: &Spec,
    agents: &[&Agent<G>],
    mut setups: Vec<Setup>,
    threads: usize,
    lanes: usize,
    seed: u64,
    done: &(dyn Fn(usize, GameResult) + Sync),
) {
    let threads = threads.max(1);
    let lanes = lanes.min(setups.len().div_ceil(4 * threads)).max(1);
    for s in &mut setups {
        s.modes = s.seat_policy.iter().map(|&p| agents[p as usize].mode()).collect();
    }
    let pool = Pool::<G>::new(setups, seed);
    std::thread::scope(|sc| {
        for t in 0..threads {
            let pool = &pool;
            std::thread::Builder::new().stack_size(STACK).spawn_scoped(sc, move || {
                let pols: Vec<Policy<G>> = agents.iter().map(|a| a.policy()).collect();
                play(spec, &pols, pool, lanes, |r| done(t, r), &|| false);
            }).expect("spawn");
        }
    });
}

fn collect<G: Game>(a: &Args) {
    let spec = G::spec();
    let out = PathBuf::from(a.req("out"));
    let games: usize = a.num("games", 1000);
    let n: u8 = a.num("players", 2);
    let threads: usize = a.num("threads", 12);
    let lanes: usize = a.num("lanes", 64);
    let seed: u64 = a.num("seed", 1);
    let temp: f32 = a.num("temp", 1.0);
    if temp != 1.0 {
        // ppo.py computes old log-probs at temperature 1.
        die("collect records PPO data, which needs --temp 1");
    }
    let past_prob: f64 = a.num("past-prob", 0.0);
    let plan: u8 = a.num("plan", 0);
    let plan_prob: f64 = a.num("plan-prob", 0.0);
    let plan_seats: usize = a.num("plan-seats", 1);
    if out.join("done").exists() {
        die(&format!("{} is already complete", out.display()));
    }
    // --search OPTS: every recorded decision is played by search (search.rs
    // options), and the search's improved policy is recorded as a target.
    let search = a.get("search").map(|o| crate::search::SearchCfg::parse(o).unwrap_or_else(|e| die(&e)));
    let cur_net = Net::load_for::<G>(a.req("net"), &spec).unwrap_or_else(|e| die(&e.to_string()));
    let cur = match search {
        Some(cfg) => Agent::<G>::Search(cur_net, cfg),
        None => Agent::<G>::Net(cur_net, temp, None, 0),
    };
    let past = a.get("past").map(|p| Agent::<G>::Net(Net::load_for::<G>(p, &spec).unwrap_or_else(|e| die(&e.to_string())), temp, None, 0));
    let opp = a.get("opp").map(|s| Agent::<G>::parse(s, &spec));
    let opp_seats: usize = a.num("opp-seats", n as usize - 1).min(n as usize - 1);
    let opp_prob: f64 = a.num("opp-prob", 1.0);
    let explore_prob: f64 = a.num("explore-prob", 0.0);
    let explore_len: f64 = a.num("explore-len", 12.0);
    let explore_temp: f32 = a.num("explore-temp", f32::INFINITY);
    let explore_mid: u32 = a.num("explore-mid", 0);
    let start_prob: f64 = a.num("start-prob", 0.0);
    let n_styles: u8 = a.num("styles", 1);
    let style_prob: f64 = a.num("style-prob", 0.0);
    let starts = a.get("starts").map(|p| load_starts(p, n)).unwrap_or_default();
    if start_prob > 0.0 && starts.is_empty() {
        die("--start-prob needs --starts with positions for this player count");
    }
    let mut rng = SmallRng::seed_from_u64(seed);
    let setups: Vec<Setup> = (0..games)
        .map(|i| {
            let mut seat_policy = vec![0u8; n as usize];
            let mut record = vec![true; n as usize];
            if opp.is_some() && rng.gen_bool(opp_prob) {
                let mut seats: Vec<usize> = (0..n as usize).collect();
                for _ in 0..opp_seats {
                    let s = seats.swap_remove(rng.gen_range(0..seats.len()));
                    seat_policy[s] = 2;
                    record[s] = false;
                }
            } else if past.is_some() && rng.gen_bool(past_prob) {
                let s = rng.gen_range(0..n as usize);
                seat_policy[s] = 1;
                record[s] = false;
            }
            let mut plans = vec![0u8; n as usize];
            if plan != 0 && rng.gen_bool(plan_prob) {
                let mut mine: Vec<usize> = (0..n as usize).filter(|&s| record[s]).collect();
                for _ in 0..plan_seats.min(mine.len()) {
                    let s = mine.swap_remove(rng.gen_range(0..mine.len()));
                    plans[s] = plan;
                }
            }
            if n_styles > 1 && rng.gen_bool(style_prob) {
                let mine: Vec<usize> = (0..n as usize).filter(|&s| seat_policy[s] == 0).collect();
                if !mine.is_empty() {
                    let s = mine[rng.gen_range(0..mine.len())];
                    seat_policy[s] = 3 + rng.gen_range(0..n_styles - 1);
                }
            }
            let mut s = Setup::new(rng.gen(), n, seat_policy, record, i as u64);
            s.plan = plans;
            if start_prob > 0.0 && rng.gen_bool(start_prob) {
                let cell = &starts[rng.gen_range(0..starts.len())];
                let (deal, prefix) = &cell[rng.gen_range(0..cell.len())];
                s.deal = *deal;
                s.prefix = prefix.clone();
            }
            let p0 = s.prefix.len() as u32;
            let mut skip = p0;
            if explore_prob > 0.0 && rng.gen_bool(explore_prob) {
                let (from, len) = if explore_mid > 0 {
                    (p0 + rng.gen_range(0..explore_mid), rng.gen_range(1..=3))
                } else {
                    (p0, (-explore_len * (1.0 - rng.gen::<f64>()).ln()).ceil().max(1.0) as u32)
                };
                s.explore = Some((from, from + len, explore_temp));
                if from == p0 {
                    skip = from + len;
                }
            }
            s.tag |= (skip as u64) << 32;
            s
        })
        .collect();
    // Agent indices are fixed: 0 = the current net, 1 = the past net,
    // 2 = --opp, 3.. = the current net in style slots 1..K-1. Absent ones are
    // placeholders that no seat uses.
    let unused = Agent::<G>::Random;
    let mut agents: Vec<&Agent<G>> = vec![&cur, past.as_ref().unwrap_or(&unused), opp.as_ref().unwrap_or(&unused)];
    // Agents 3.. = the current net in style slots 1..K-1.
    let styled: Vec<Agent<G>> = (1..n_styles)
        .map(|k| {
            let net = Net::load_for::<G>(a.req("net"), &spec).unwrap_or_else(|e| die(&e.to_string()));
            if net.n_styles < n_styles as usize {
                die(&format!("--styles {n_styles}: the net has {} style slots", net.n_styles));
            }
            Agent::Net(net, temp, None, k)
        })
        .collect();
    agents.extend(styled.iter());
    if search.is_some() && n_styles > 1 {
        die("--styles doesn't work with --search");
    }
    std::fs::create_dir_all(&out).unwrap_or_else(|e| die(&e.to_string()));
    let writers: Vec<Mutex<(ShardWriter, GameLogWriter)>> = (0..threads)
        .map(|t| {
            let sw = ShardWriter::create_with(&out.join(format!("s{t:02}")), &spec, search.is_some()).unwrap_or_else(|e| die(&e.to_string()));
            let gw = GameLogWriter::create(&out.join(format!("games-{t:02}.bin.zst"))).unwrap_or_else(|e| die(&e.to_string()));
            Mutex::new((sw, gw))
        })
        .collect();
    let t0 = Instant::now();
    let scores = Mutex::new(Vec::<f32>::new());
    let notes: Mutex<Option<std::io::BufWriter<std::fs::File>>> = Mutex::new(None);
    // Planned seats: (games, forced decisions, summed margin over the others).
    let planned = Mutex::new((0u64, 0u64, 0.0f64));
    // Opponent games: (games, summed mean margin of the recorded seats);
    // explore and start game counts.
    let opp_stat = Mutex::new((0u64, 0.0f64, 0u64, 0u64, 0.0f64));
    // Per style slot: (seat-games, summed margin).
    let style_stat = Mutex::new(vec![(0u64, 0.0f64); n_styles as usize]);
    run_parallel::<G>(&spec, &agents, setups, threads, lanes, seed, &|t, r: GameResult| {
        let mut w = writers[t].lock().unwrap();
        w.0.add(&r).unwrap_or_else(|e| die(&e.to_string()));
        w.1.add(&r).unwrap_or_else(|e| die(&e.to_string()));
        drop(w);
        if !r.notes.is_empty() {
            use std::io::Write;
            let mut n = notes.lock().unwrap();
            let f = n.get_or_insert_with(|| {
                let file = std::fs::File::create(out.join("notes.jsonl")).unwrap_or_else(|e| die(&e.to_string()));
                std::io::BufWriter::new(file)
            });
            for line in &r.notes {
                writeln!(f, "{line}").unwrap_or_else(|e| die(&e.to_string()));
            }
        }
        scores.lock().unwrap().extend(r.scores.iter().copied());
        // Planned seats' margins, averaged within each game.
        {
            let mut o = opp_stat.lock().unwrap();
            if r.setup.seat_policy.contains(&2) {
                let mine: Vec<usize> = (0..r.scores.len()).filter(|&s| r.setup.record[s]).collect();
                o.0 += 1;
                o.1 += mine.iter().map(|&s| margin(&r.scores, s)).sum::<f64>() / mine.len().max(1) as f64;
                let theirs: Vec<usize> = (0..r.scores.len()).filter(|&s| r.setup.seat_policy[s] == 2).collect();
                o.4 += theirs.iter().map(|&s| margin(&r.scores, s)).sum::<f64>() / theirs.len().max(1) as f64;
            }
            o.2 += r.setup.explore.is_some() as u64;
            o.3 += !r.setup.prefix.is_empty() as u64;
        }
        {
            let mut st = style_stat.lock().unwrap();
            for (s, &p) in r.setup.seat_policy.iter().enumerate() {
                let k = if p >= 3 { (p - 2) as usize } else if p == 0 { 0 } else { continue };
                st[k].0 += 1;
                st[k].1 += margin(&r.scores, s);
            }
        }
        let seats: Vec<usize> = (0..r.setup.plan.len()).filter(|&s| r.setup.plan[s] != 0).collect();
        if !seats.is_empty() {
            let mut pl = planned.lock().unwrap();
            pl.0 += 1;
            pl.1 += r.forced as u64;
            pl.2 += seats.iter().map(|&s| margin(&r.scores, s)).sum::<f64>() / seats.len() as f64;
        }
    });
    if let Some(mut f) = notes.into_inner().unwrap() {
        use std::io::Write;
        f.flush().unwrap_or_else(|e| die(&e.to_string()));
    }
    let (pg, pf, pm) = planned.into_inner().unwrap();
    let (og, om, eg, sg, os) = opp_stat.into_inner().unwrap();
    let (mut recs, mut gs) = (0u64, 0u64);
    for w in writers {
        let (sw, gw) = w.into_inner().unwrap();
        recs += sw.records;
        gs += sw.games as u64;
        sw.finish().unwrap_or_else(|e| die(&e.to_string()));
        gw.finish().unwrap_or_else(|e| die(&e.to_string()));
    }
    let secs = t0.elapsed().as_secs_f64();
    let sc = scores.into_inner().unwrap();
    let done = serde_json::json!({
        "games": gs, "records": recs, "secs": secs, "games_per_s": gs as f64 / secs,
        "threads": threads, "players": n, "mean_score": sc.iter().sum::<f32>() / sc.len().max(1) as f32,
        "rules_version": spec.rules_version, "encoder_version": spec.encoder_version,
        "plan_games": pg, "plan_forced": pf, "plan_margin": if pg > 0 { pm / pg as f64 } else { 0.0 },
        "opp_games": og, "opp_margin": if og > 0 { om / og as f64 } else { 0.0 },
        "opp_seat_margin": if og > 0 { os / og as f64 } else { 0.0 },
        "explore_games": eg, "start_games": sg,
        "style_seats": style_stat.lock().unwrap().iter().map(|x| x.0).collect::<Vec<_>>(),
        "style_margin": style_stat.lock().unwrap().iter().map(|x| if x.0 > 0 { x.1 / x.0 as f64 } else { 0.0 }).collect::<Vec<_>>(),
    });
    std::fs::write(out.join("done"), serde_json::to_string(&done).unwrap()).unwrap_or_else(|e| die(&e.to_string()));
}

/// Archived start positions for this player count, grouped by cell:
/// JSONL lines {"cell", "n", "deal", "prefix": [actions]}.
fn load_starts(path: &str, n: u8) -> Vec<Vec<(u64, Vec<u16>)>> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| die(&format!("{path}: {e}")));
    let mut cells: std::collections::BTreeMap<String, Vec<(u64, Vec<u16>)>> = Default::default();
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let v: serde_json::Value = serde_json::from_str(line).unwrap_or_else(|e| die(&format!("{path}:{}: {e}", i + 1)));
        if v["n"].as_u64() != Some(n as u64) {
            continue;
        }
        let deal = v["deal"].as_u64().unwrap_or_else(|| die(&format!("{path}:{}: no deal", i + 1)));
        let prefix = v["prefix"].as_array().unwrap_or_else(|| die(&format!("{path}:{}: no prefix", i + 1))).iter().map(|x| x.as_u64().unwrap_or(0) as u16).collect();
        cells.entry(v["cell"].as_str().unwrap_or("").to_string()).or_default().push((deal, prefix));
    }
    cells.into_values().collect()
}

/// Games of an arena stopped halfway: scores by deal and seat of A, from its
/// `--results` file. A half-written last line is left out.
fn finished_games(path: &str) -> std::collections::HashMap<(u64, usize), Vec<f32>> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|v| {
            let scores = v["scores"].as_array()?.iter().map(|x| x.as_f64().map(|x| x as f32)).collect::<Option<Vec<f32>>>()?;
            Some(((v["deal"].as_u64()?, v["a_seat"].as_u64()? as usize), scores))
        })
        .collect()
}

/// Margin of seat `s`: its score minus the mean of the others.
pub fn margin(scores: &[f32], s: usize) -> f64 {
    let n = scores.len();
    let others: f32 = scores.iter().enumerate().filter(|&(i, _)| i != s).map(|(_, &v)| v).sum();
    (scores[s] - others / (n - 1) as f32) as f64
}

pub fn arena<G: Game>(a: &Args) -> serde_json::Value {
    let spec = G::spec();
    let deals: usize = a.num("deals", 200);
    let n: u8 = a.num("players", 2);
    let threads: usize = a.num("threads", 12);
    let lanes: usize = a.num("lanes", 64);
    let seed: u64 = a.num("seed", 7);
    let quiet = a.flag("quiet");
    let ag_a = Agent::<G>::parse(a.req("a"), &spec);
    let ag_b = Agent::<G>::parse(a.req("b"), &spec);
    let a_until: Option<u32> = a.get("a-until").map(|v| v.parse().unwrap_or_else(|_| die("bad --a-until")));
    let ag_then = a_until.map(|_| Agent::<G>::parse(a.req("a-then"), &spec));
    if ag_then.as_ref().is_some_and(|t| t.mode() != ag_a.mode()) {
        die("--a-then needs an agent of the same mode as --a");
    }
    let mut rng = SmallRng::seed_from_u64(seed);
    let deal_seeds: Vec<u64> = (0..deals).map(|_| rng.gen()).collect();
    let mut setups = Vec::new();
    let seatings = if a.flag("once") { 1 } else { n as usize };
    for (d, &deal) in deal_seeds.iter().enumerate() {
        for rot in 0..seatings {
            let mut seat_policy = vec![1u8; n as usize];
            seat_policy[rot] = 0;
            let mut switch = vec![None; n as usize];
            if let Some(p) = a_until {
                switch[rot] = Some((p, 2u8));
            }
            let mut s = Setup::new(deal, n, seat_policy, vec![false; n as usize], (d * n as usize + rot) as u64);
            s.switch = switch;
            setups.push(s);
        }
    }
    let total = setups.len() as u64;
    // --results FILE: one JSON line per game ({"deal", "a_seat", "scores"}),
    // so tools get each game's result without replaying the log.
    let kept = a.get("results").filter(|_| a.flag("resume")).map(finished_games).unwrap_or_default();
    let per_deal = Mutex::new(vec![(0.0f64, 0.0f64, 0u32); deals]);
    let count = |d: usize, s: usize, scores: &[f32]| {
        let best_other = scores.iter().enumerate().filter(|&(i, _)| i != s).map(|(_, &v)| v).fold(f32::MIN, f32::max);
        let win = if scores[s] > best_other { 1.0 } else if scores[s] == best_other { 0.5 } else { 0.0 };
        let mut pd = per_deal.lock().unwrap();
        pd[d].0 += margin(scores, s);
        pd[d].1 += win;
        pd[d].2 += 1;
    };
    let row = |deal: u64, s: usize, scores: &[f32]| serde_json::json!({"deal": deal, "a_seat": s, "scores": scores}).to_string();
    let results = a.get("results").map(|p| Mutex::new(std::io::LineWriter::new(std::fs::File::create(p).unwrap_or_else(|e| die(&e.to_string())))));
    let write_row = |line: String| {
        if let Some(w) = &results {
            use std::io::Write;
            writeln!(w.lock().unwrap(), "{line}").unwrap_or_else(|e| die(&e.to_string()));
        }
    };
    setups.retain(|s| {
        let (d, rot) = (s.tag as usize / n as usize, s.tag as usize % n as usize);
        let Some(scores) = kept.get(&(s.deal, rot)).filter(|v| v.len() == n as usize) else { return true };
        count(d, rot, scores);
        write_row(row(s.deal, rot, scores));
        false
    });
    let log = a.get("log").map(|p| Mutex::new(GameLogWriter::create(Path::new(p)).unwrap_or_else(|e| die(&e.to_string()))));
    let finished = AtomicU64::new(total - setups.len() as u64);
    let bar = Mutex::new(Bar::new("arena", total));
    let mut ags: Vec<&Agent<G>> = vec![&ag_a, &ag_b];
    if let Some(t) = &ag_then {
        ags.push(t);
    }
    run_parallel::<G>(&spec, &ags, setups, threads, lanes, seed, &|_, r: GameResult| {
        let s = r.setup.seat_policy.iter().position(|&p| p == 0).unwrap();
        count(r.setup.tag as usize / n as usize, s, &r.scores);
        if let Some(l) = &log {
            l.lock().unwrap().add(&r).unwrap_or_else(|e| die(&e.to_string()));
        }
        write_row(row(r.setup.deal, s, &r.scores));
        let k = finished.fetch_add(1, Ordering::Relaxed) + 1;
        if !quiet {
            bar.lock().unwrap().tick(k, "");
        }
    });
    if !quiet {
        bar.lock().unwrap().finish(total);
    }
    if let Some(l) = log {
        l.into_inner().unwrap().finish().unwrap_or_else(|e| die(&e.to_string()));
    }
    let pd = per_deal.lock().unwrap();
    let ms: Vec<f64> = pd.iter().map(|&(m, _, k)| m / k as f64).collect();
    let ws: Vec<f64> = pd.iter().map(|&(_, w, k)| w / k as f64).collect();
    let (mm, mci) = mean_ci(&ms);
    let (wm, wci) = mean_ci(&ws);
    serde_json::json!({
        "a": a.req("a"), "b": a.req("b"), "players": n, "deals": deals, "games": total,
        "margin": mm, "margin_ci95": mci, "win": wm, "win_ci95": wci,
        "rules_version": spec.rules_version,
    })
}

/// Mean and 95% half-width (normal approximation).
pub fn mean_ci(x: &[f64]) -> (f64, f64) {
    let n = x.len() as f64;
    let m = x.iter().sum::<f64>() / n;
    let v = x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / (n - 1.0).max(1.0);
    (m, 1.96 * (v / n).sqrt())
}

fn replay_check<G: Game>(a: &Args) {
    let spec = G::spec();
    let games = read_game_log(Path::new(a.req("log")), spec.aux_names.len()).unwrap_or_else(|e| die(&e.to_string()));
    let mut bad = 0;
    for (i, lg) in games.iter().enumerate() {
        match replay_from(lg.start::<G>(), &lg.actions) {
            Ok(g) if g.scores() == lg.scores => {}
            Ok(g) => {
                bad += 1;
                eprintln!("game {i}: replayed scores {:?} != logged {:?}", g.scores(), lg.scores);
            }
            Err(e) => {
                bad += 1;
                eprintln!("game {i}: {e}");
            }
        }
    }
    println!("{} games replayed, {bad} mismatches", games.len());
    if bad > 0 {
        std::process::exit(1);
    }
}

/// Replay one logged game and describe it (see **stats** above). Engine
/// panics become an "error".
fn game_stats<G: Game>(i: usize, lg: &crate::records::LoggedGame) -> serde_json::Value {
    let mut j = serde_json::json!({
        "i": i, "deal": lg.deal, "tag": lg.tag, "pre": lg.tag >> 32,
        "policies": lg.seat_policy, "scores": lg.scores,
    });
    let run = || -> Result<(Option<serde_json::Value>, bool), String> {
        let mut g: G = lg.start();
        let mut legal = Vec::new();
        for (k, &a) in lg.actions.iter().enumerate() {
            if g.to_move().is_none() {
                return Err(format!("game over before action {k}"));
            }
            legal.clear();
            g.legal(&mut legal);
            if !legal.contains(&a) {
                return Err(format!("action {k} ({a}) is not legal"));
            }
            g.apply(a);
        }
        let unfinished = g.to_move().is_some();
        Ok((g.stats(), unfinished))
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(Ok((stats, unfinished))) => {
            if let Some(s) = stats {
                j["game"] = s;
            }
            if unfinished {
                j["unfinished"] = true.into();
            }
        }
        Ok(Err(e)) => j["error"] = e.into(),
        Err(p) => {
            let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()));
            j["error"] = format!("panic: {}", msg.unwrap_or_default()).into();
        }
    }
    j
}

fn stats<G: Game>(a: &Args) {
    let spec = G::spec();
    let games = read_game_log(Path::new(a.req("log")), spec.aux_names.len()).unwrap_or_else(|e| die(&e.to_string()));
    let every = a.num("every", 1usize).max(1);
    let max = a.num("max", usize::MAX);
    let threads = a.num("threads", 1usize).max(1);
    let picked: Vec<usize> = (0..games.len()).step_by(every).take(max).collect();
    let out: Vec<Mutex<Option<String>>> = picked.iter().map(|_| Mutex::new(None)).collect();
    let next = AtomicU64::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads.min(picked.len().max(1)) {
            std::thread::Builder::new().stack_size(STACK).spawn_scoped(sc, || loop {
                let k = next.fetch_add(1, Ordering::Relaxed) as usize;
                if k >= picked.len() {
                    break;
                }
                let i = picked[k];
                let line = serde_json::to_string(&game_stats::<G>(i, &games[i])).unwrap();
                *out[k].lock().unwrap() = Some(line);
            }).expect("spawn");
        }
    });
    use std::io::Write;
    let mut w = std::io::BufWriter::new(std::io::stdout().lock());
    for o in out {
        if let Some(line) = o.into_inner().unwrap() {
            let _ = writeln!(w, "{line}");
        }
    }
}

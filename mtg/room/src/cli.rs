//! The `room` command line: run draft events on phase-rs and audit them.
//!
//!   room run    --format set:M10 --agents heuristic*8 --rooms 100 --out runs/x.jsonl
//!   room audit  runs/x.jsonl [--out audit.json]
//!   room replay runs/x.jsonl [--games N]
//!   room refusals runs/x.jsonl | RUN/notes/ | notes.jsonl ...
//!   room probe  runs/x.jsonl --seed S [--at K]
//!   room format --format set:M10
//!
//! `run` appends one JSON line per finished room and flushes it, so an
//! interrupted run loses only the rooms in flight; rerunning with the same
//! arguments skips rooms already in the file.

use std::collections::{BTreeMap, HashSet};
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::agent::{Agent, Built, Decided};
use crate::cards::{CardPool, DataPaths};
use crate::format::{BanPolicy, Format, FormatSpec};
use crate::game::{play_game, Choice, EndReason, GameSetup};
use crate::obs::{BuildObs, MatchMemory, PickObs, PlayObs};
use crate::record::EventRecord;
use crate::room::{derive_seed, run_room, RoomSpec};
use rand_chacha::ChaCha8Rng;
use serde::Serialize;

/// The `room` command line. Other binaries (e.g. `mtg/ai`'s, which adds
/// net agents through [`crate::agent::register_agent_factory`]) call this too.
pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("run") => cmd_run(&args[1..]),
        Some("audit") => cmd_audit(&args[1..]),
        Some("replay") => cmd_replay(&args[1..]),
        Some("refusals") => cmd_refusals(&args[1..]),
        Some("probe") => cmd_probe(&args[1..]),
        Some("format") => cmd_format(&args[1..]),
        Some("puzzles") => cmd_puzzles(&args[1..]),
        Some("games") => cmd_games(&args[1..]),
        _ => Err(USAGE.to_string()),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

const USAGE: &str = "usage:
  room run    --format F --agents A[,A...] [--rooms N] [--seed S] [--threads T]
              [--rounds 3] [--best-of 1] [--allow-unsupported] [--ban-file F]
              [--phase DIR] [--draft-pools FILE] --out FILE.jsonl
  room audit  FILE.jsonl [--out FILE.json]
  room replay FILE.jsonl [--games N] [--phase DIR]
  room refusals PATH... [--out FILE.json]   (room event files, training notes
              files or RUN/notes directories: what the engine offered, then refused)
  room probe  FILE.jsonl --seed GAME_SEED [--room R] [--at K] [--phase DIR]
              (replay a game to decision K — default: the first with a refusal,
              else the last — and try every candidate there on a copy;
              --why DIFFICULTY adds phase's ranked scores and decision trace)
  room format --format F [--phase DIR] [--draft-pools FILE] [--allow-unsupported]
  room puzzles --format F --file PUZZLES.json --agents A[,A...] [--runs 3]
              [--seed S] [--threads T] --out-dir DIR   (traced; see puzzle.rs)
  room games  --format F --a SPEC --b SPEC --decks-a FILE [--decks-b FILE]
              [--games N] [--seed S] [--threads T] [--trace] [--only K] --out FILE.jsonl
              (fixed decks from JSON lines, seats alternate; one event per game)
formats: set:M10 | cube:NAME:LIST_PATH[:CARDS_PER_PACK]
agents:  random | heuristic; NAME*K repeats
`run --trace` records weights and a board snapshot at every decision (for the viewer)";

struct Opts {
    flags: BTreeMap<String, String>,
    switches: HashSet<String>,
    positional: Vec<String>,
}

fn parse_opts(args: &[String], switches: &[&str]) -> Opts {
    let mut flags = BTreeMap::new();
    let mut on = HashSet::new();
    let mut positional = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if let Some(name) = arg.strip_prefix("--") {
            if switches.contains(&name) {
                on.insert(name.to_string());
            } else if let Some(value) = args.get(i + 1) {
                flags.insert(name.to_string(), value.clone());
                i += 1;
            }
        } else {
            positional.push(arg.clone());
        }
        i += 1;
    }
    Opts {
        flags,
        switches: on,
        positional,
    }
}

impl Opts {
    fn has(&self, name: &str) -> bool {
        self.switches.contains(name)
    }
    fn get(&self, name: &str) -> Option<&str> {
        self.flags.get(name).map(String::as_str)
    }
    fn num<T: std::str::FromStr>(&self, name: &str, default: T) -> Result<T, String> {
        match self.get(name) {
            Some(v) => v.parse().map_err(|_| format!("--{name}: bad number '{v}'")),
            None => Ok(default),
        }
    }
    fn phase_root(&self) -> PathBuf {
        self.get("phase").map(PathBuf::from).unwrap_or_else(default_phase_root)
    }
    fn data_paths(&self) -> DataPaths {
        let mut paths = DataPaths::under(&self.phase_root());
        if let Some(pools) = self.get("draft-pools") {
            paths.draft_pools = PathBuf::from(pools);
        } else if !paths.draft_pools.exists() {
            paths.draft_pools = mtg_dir().join("data").join("draft-pools.json");
        }
        paths
    }
    fn bans(&self) -> Result<BanPolicy, String> {
        let mut bans = BanPolicy {
            unsupported: !self.switches.contains("allow-unsupported"),
            ..Default::default()
        };
        if let Some(file) = self.get("ban-file") {
            let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            bans.names.extend(
                text.lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                    .map(String::from),
            );
        }
        Ok(bans)
    }
}

fn mtg_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn default_phase_root() -> PathBuf {
    mtg_dir().join("phase.nosync")
}

fn phase_commit(root: &Path) -> String {
    std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--short=12", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown".into())
}

fn expand_agents(text: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.rsplit_once('*') {
            Some((name, count)) => {
                let k: usize = count.parse().map_err(|_| format!("bad repeat in '{part}'"))?;
                out.extend(std::iter::repeat_n(name.to_string(), k));
            }
            None => out.push(part.to_string()),
        }
    }
    Ok(out)
}

fn load(opts: &Opts) -> Result<(Arc<CardPool>, Format), String> {
    let spec = FormatSpec::parse(opts.get("format").ok_or("--format is required")?)?;
    let paths = opts.data_paths();
    let t = Instant::now();
    let cards = Arc::new(CardPool::load(&paths)?);
    let format = Format::load(&spec, &paths, &cards, &opts.bans()?)?;
    eprintln!(
        "loaded {} in {:.1}s: {} draftable cards, {} banned, {}-card packs",
        spec.label(),
        t.elapsed().as_secs_f64(),
        format.card_list.len(),
        format.banned.len(),
        format.cards_per_pack
    );
    Ok((cards, format))
}

// ── run ─────────────────────────────────────────────────────────────────────

fn cmd_run(args: &[String]) -> Result<(), String> {
    let opts = parse_opts(args, &["allow-unsupported", "trace"]);
    let trace = opts.has("trace");
    let out = PathBuf::from(opts.get("out").ok_or("--out is required")?);
    let agents = expand_agents(opts.get("agents").ok_or("--agents is required")?)?;
    let rooms: u64 = opts.num("rooms", 1)?;
    let seed: u64 = opts.num("seed", 1)?;
    let threads: usize = opts.num(
        "threads",
        std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1)),
    )?;
    let rounds: u8 = opts.num("rounds", 3)?;
    let best_of: u8 = opts.num("best-of", 1)?;
    let (cards, format) = load(&opts)?;
    let commit = phase_commit(&opts.phase_root());

    let done = existing_rooms(&out);
    if !done.is_empty() {
        eprintln!("resuming: {} rooms already in {}", done.len(), out.display());
    }
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&out)
        .map_err(|e| format!("{}: {e}", out.display()))?;
    let writer = Mutex::new(std::io::BufWriter::new(file));
    let todo: Vec<u64> = (0..rooms).filter(|r| !done.contains(r)).collect();
    let next = AtomicUsize::new(0);
    let finished = AtomicU64::new(0);
    let games = AtomicU64::new(0);
    let failures = AtomicU64::new(0);
    let started = Instant::now();

    std::thread::scope(|scope| {
        for _ in 0..threads.min(todo.len().max(1)) {
            // phase's search AI recurses deeply: the default 2 MB thread stack overflowed.
            std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(scope, || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(&room) = todo.get(i) else { break };
                let spec = RoomSpec {
                    room,
                    seed: derive_seed(seed, 0, room, 0),
                    agents: agents.clone(),
                    rounds,
                    best_of,
                    min_deck_size: 40,
                    phase_commit: commit.clone(),
                    trace,
                };
                match run_room(&spec, &format, &cards) {
                    Ok(record) => {
                        let n_games = record.games().count() as u64;
                        let line = serde_json::to_string(&record).expect("record serializes");
                        let mut w = writer.lock().expect("writer lock");
                        let _ = writeln!(w, "{line}");
                        let _ = w.flush();
                        drop(w);
                        games.fetch_add(n_games, Ordering::Relaxed);
                        let f = finished.fetch_add(1, Ordering::Relaxed) + 1;
                        let secs = started.elapsed().as_secs_f64();
                        eprintln!(
                            "room {room} done ({f}/{}), {:.1}s; {:.2} rooms/min, {:.2} games/s",
                            todo.len(),
                            record.ms as f64 / 1000.0,
                            f as f64 * 60.0 / secs,
                            games.load(Ordering::Relaxed) as f64 / secs
                        );
                    }
                    Err(error) => {
                        failures.fetch_add(1, Ordering::Relaxed);
                        eprintln!("room {room} failed: {error}");
                    }
                }
            }).expect("spawn a room thread");
        }
    });
    eprintln!(
        "finished {} rooms ({} failed) in {:.0}s → {}",
        finished.load(Ordering::Relaxed),
        failures.load(Ordering::Relaxed),
        started.elapsed().as_secs_f64(),
        out.display()
    );
    Ok(())
}

fn existing_rooms(path: &Path) -> HashSet<u64> {
    #[derive(serde::Deserialize)]
    struct Key {
        room: u64,
    }
    let Ok(file) = std::fs::File::open(path) else {
        return HashSet::new();
    };
    BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .filter_map(|line| serde_json::from_str::<Key>(&line).ok())
        .map(|k| k.room)
        .collect()
}

fn read_events(path: &str) -> Result<Vec<EventRecord>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut out = Vec::new();
    for (i, line) in BufReader::new(file).lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str(&line) {
            Ok(record) => out.push(record),
            // A line cut off by an interrupted run is skipped, not fatal.
            Err(e) => eprintln!("{path}:{}: skipping unreadable line ({e})", i + 1),
        }
    }
    Ok(out)
}

// ── audit ───────────────────────────────────────────────────────────────────

#[derive(Default, Serialize)]
struct CardStats {
    picked: u64,
    in_deck_games: u64,
    in_deck_wins: u64,
    drawn_games: u64,
    drawn_wins: u64,
}

#[derive(Default, Serialize)]
struct Audit {
    rooms: u64,
    games: u64,
    refused: u64,
    refusals: Vec<crate::refusal::RefusalRow>,
    ends: BTreeMap<String, u64>,
    stuck_or_rejected: BTreeMap<String, u64>,
    panics: BTreeMap<String, u64>,
    build_errors: u64,
    mean_turns: f64,
    mean_decisions: f64,
    mean_game_ms: f64,
    first_player_win_rate: f64,
    cards: BTreeMap<String, CardStats>,
}

fn cmd_audit(args: &[String]) -> Result<(), String> {
    let opts = parse_opts(args, &[]);
    let path = opts.positional.first().ok_or("audit: give an events file")?;
    let events = read_events(path)?;
    let mut audit = Audit::default();
    let mut refusals: Vec<crate::refusal::Refusal> = Vec::new();
    let (mut turns, mut decisions, mut ms) = (0u64, 0u64, 0u64);
    let (mut decided, mut first_wins) = (0u64, 0u64);
    for event in &events {
        audit.rooms += 1;
        audit.build_errors += event.build_errors.iter().filter(|e| e.is_some()).count() as u64;
        for seat_picks in &event.picks {
            for pick in seat_picks {
                audit.cards.entry(pick.card.clone()).or_default().picked += 1;
            }
        }
        for game in event.games() {
            audit.games += 1;
            turns += u64::from(game.turns);
            decisions += game.decisions.len() as u64;
            audit.refused += game.decisions.iter().map(|d| u64::from(d.r)).sum::<u64>();
            refusals.extend(game.refusals.iter().cloned());
            ms += game.ms;
            let (label, detail) = match &game.end {
                EndReason::GameOver => ("game_over", None),
                EndReason::DecisionCap => ("decision_cap", None),
                EndReason::ObjectCap => ("object_cap", None),
                EndReason::TurnLimit => ("turn_limit", None),
                EndReason::Stuck(d) => ("stuck", Some(d)),
                EndReason::Rejected(d) => ("rejected", Some(d)),
                EndReason::Panic(d) => ("panic", Some(d)),
            };
            *audit.ends.entry(label.into()).or_default() += 1;
            if let Some(detail) = detail {
                let key: String = detail.chars().take(120).collect();
                let bucket = if label == "panic" {
                    &mut audit.panics
                } else {
                    &mut audit.stuck_or_rejected
                };
                *bucket.entry(key).or_default() += 1;
            }
            if let (Some(w), Some(f)) = (game.winner, game.first) {
                decided += 1;
                first_wins += u64::from(w == f);
            }
            for (p, &seat) in game.seats.iter().enumerate() {
                let won = game.winner == Some(seat);
                let deck: HashSet<&String> = event.decks[seat as usize].iter().collect();
                for name in deck {
                    let s = audit.cards.entry(name.clone()).or_default();
                    s.in_deck_games += 1;
                    s.in_deck_wins += u64::from(won);
                }
                let drawn: HashSet<&String> = game.drawn[p].iter().collect();
                for name in drawn {
                    let s = audit.cards.entry(name.clone()).or_default();
                    s.drawn_games += 1;
                    s.drawn_wins += u64::from(won);
                }
            }
        }
    }
    let g = audit.games.max(1) as f64;
    audit.mean_turns = turns as f64 / g;
    audit.mean_decisions = decisions as f64 / g;
    audit.mean_game_ms = ms as f64 / g;
    audit.first_player_win_rate = first_wins as f64 / decided.max(1) as f64;

    println!("rooms {}  games {}  build errors {}", audit.rooms, audit.games, audit.build_errors);
    println!("ends: {:?}", audit.ends);
    let rows = crate::refusal::summarize(&refusals);
    crate::refusal::print_rows(&rows);
    audit.refusals = rows;
    println!(
        "mean turns {:.1}  decisions {:.0}  ms/game {:.0}  first-player win rate {:.3}",
        audit.mean_turns, audit.mean_decisions, audit.mean_game_ms, audit.first_player_win_rate
    );
    for (title, map) in [("panics", &audit.panics), ("stuck/rejected", &audit.stuck_or_rejected)] {
        if !map.is_empty() {
            println!("{title}:");
            let mut rows: Vec<_> = map.iter().collect();
            rows.sort_by(|a, b| b.1.cmp(a.1));
            for (msg, n) in rows.into_iter().take(15) {
                println!("  {n:5}  {msg}");
            }
        }
    }
    let never_drawn: Vec<&String> = audit
        .cards
        .iter()
        .filter(|(name, s)| s.in_deck_games > 0 && s.drawn_games == 0 && !is_basic(name))
        .map(|(n, _)| n)
        .collect();
    println!("cards in decks but never drawn: {}", never_drawn.len());
    if let Some(out) = opts.get("out") {
        let json = serde_json::to_string_pretty(&audit).map_err(|e| e.to_string())?;
        std::fs::write(out, json).map_err(|e| format!("{out}: {e}"))?;
        println!("wrote {out}");
    }
    Ok(())
}

fn is_basic(name: &str) -> bool {
    crate::build::BASICS.contains(&name)
}

// ── replay ──────────────────────────────────────────────────────────────────

/// Plays back recorded choices. Privileged so it receives the full contract.
struct ReplayAgent {
    queue: std::collections::VecDeque<Choice>,
}

impl Agent for ReplayAgent {
    fn label(&self) -> String {
        "replay".into()
    }
    fn pick(&mut self, _: &PickObs, _: &mut ChaCha8Rng) -> Decided {
        Decided::bare(0)
    }
    fn build(&mut self, _: &BuildObs, _: &mut ChaCha8Rng) -> Built {
        Built::default()
    }
    fn act(&mut self, _: &PlayObs, _: &mut ChaCha8Rng) -> Decided {
        Decided::bare(0)
    }
    fn privileged(&self) -> bool {
        true
    }
    fn act_privileged(
        &mut self,
        _full: &engine::types::game_state::GameState,
        contract: &engine::ai_support::AiDecisionContract,
        _rng: &mut ChaCha8Rng,
    ) -> Option<(engine::types::actions::GameAction, Vec<f32>)> {
        let action = match self.queue.pop_front()? {
            Choice::Index(i) => contract.candidates.get(i as usize).map(|c| c.action.clone()),
            Choice::Action(a) => Some(*a),
        }?;
        Some((action, Vec::new()))
    }
}

/// Ends match; a stuck game's message may differ (the replay agent is
/// privileged and words it differently).
fn same_end(a: &EndReason, b: &EndReason) -> bool {
    match (a, b) {
        (EndReason::Stuck(_), EndReason::Stuck(_)) => true,
        _ => a == b,
    }
}

/// Replays recorded choices until decision `at`, then tries every candidate
/// there on a copy of the state and prints what the engine says.
struct ProbeAgent {
    queue: std::collections::VecDeque<Choice>,
    /// Decisions left (both seats) before the probed one.
    left: usize,
    shared: std::rc::Rc<std::cell::Cell<usize>>,
    /// `--why DIFFICULTY`: also ask phase's search (full state) for its
    /// ranked candidates at the probed decision, with its decision trace.
    why: Option<phase_ai::config::AiConfig>,
}

impl Agent for ProbeAgent {
    fn label(&self) -> String {
        "probe".into()
    }
    fn pick(&mut self, _: &PickObs, _: &mut ChaCha8Rng) -> Decided {
        Decided::bare(0)
    }
    fn build(&mut self, _: &BuildObs, _: &mut ChaCha8Rng) -> Built {
        Built::default()
    }
    fn act(&mut self, _: &PlayObs, _: &mut ChaCha8Rng) -> Decided {
        Decided::bare(0)
    }
    fn privileged(&self) -> bool {
        true
    }
    fn act_privileged(
        &mut self,
        full: &engine::types::game_state::GameState,
        contract: &engine::ai_support::AiDecisionContract,
        _rng: &mut ChaCha8Rng,
    ) -> Option<(engine::types::actions::GameAction, Vec<f32>)> {
        use engine::ai_support::{apply_ai_action_proposal, AiProposalApplication};
        let done = self.shared.get();
        if done < self.left {
            self.shared.set(done + 1);
            let action = match self.queue.pop_front()? {
                Choice::Index(i) => contract.candidates.get(i as usize).map(|c| c.action.clone()),
                Choice::Action(a) => Some(*a),
            }?;
            return Some((action, Vec::new()));
        }
        let step = crate::trace::snapshot(full, &[]);
        println!("decision {done}: turn {} {} (active P{})", step.turn, step.phase, step.active);
        let mut waiting = format!("{:#?}", full.waiting_for);
        waiting.truncate(4000);
        println!("waiting_for:\n{waiting}");
        for (p, pl) in step.players.iter().enumerate() {
            println!("P{p}: life {} hand {:?} library {} graveyard {:?}", pl.life, pl.hand, pl.library, pl.graveyard);
        }
        for o in &step.battlefield {
            println!("  bf P{} {}{}", o.controller, o.name, if o.tapped { " (tapped)" } else { "" });
        }
        if !step.stack.is_empty() {
            println!("stack: {:?}", step.stack);
        }
        println!("{} candidates:", contract.candidates.len());
        let mut refused = 0;
        for (i, c) in contract.candidates.iter().enumerate() {
            let mut copy = full.clone();
            let actor = contract.authorized_actor;
            let verdict = match apply_ai_action_proposal(&mut copy, contract, actor, c.action.clone(), 0) {
                AiProposalApplication::AppliedAction { .. } | AiProposalApplication::AppliedStackPass { .. } => {
                    format!("ok → {}", short_debug_kind(&copy.waiting_for))
                }
                AiProposalApplication::Stale => "STALE".to_string(),
                AiProposalApplication::Rejected { rejection } => {
                    refused += 1;
                    // The contract boundary hides the engine's own message;
                    // apply directly on another copy to show it.
                    let mut raw = full.clone();
                    let engine_says = match engine::game::engine::apply_as_current(&mut raw, c.action.clone()) {
                        Ok(_) => "engine accepts it directly".to_string(),
                        Err(e) => format!("{e:?}"),
                    };
                    format!("REFUSED {} | engine: {engine_says}", rejection.message)
                }
            };
            println!("  [{i:3}] {}  →  {verdict}", crate::trace::describe(full, &c.action));
        }
        println!("{refused} of {} refused", contract.candidates.len());
        if let Some(config) = &self.why {
            let session = phase_ai::session::AiSession::arc_from_game(full);
            let mut rng = <ChaCha8Rng as rand::SeedableRng>::seed_from_u64(1);
            let sel = phase_ai::search::choose_action_with_session_diagnostic(full, config, &mut rng, &session, contract);
            // Static eval after each candidate (stack passed until empty).
            let w = config.weights.for_turn(full.turn_number);
            let me = contract.semantic_owner;
            for c in &contract.candidates {
                let mut copy = full.clone();
                if engine::game::engine::apply_as_current(&mut copy, c.action.clone()).is_err() {
                    continue;
                }
                let mut guard = 0;
                while !copy.stack.is_empty() && guard < 20 && matches!(copy.waiting_for, engine::types::game_state::WaitingFor::Priority { .. }) {
                    guard += 1;
                    if engine::game::engine::apply_as_current(&mut copy, engine::types::actions::GameAction::PassPriority).is_err() {
                        break;
                    }
                }
                match phase_ai::eval::evaluate_state_breakdown(&copy, me, w) {
                    Ok(b) => println!("  eval after {}: {:?} (then waiting {})", crate::trace::describe(full, &c.action), b, short_debug_kind(&copy.waiting_for)),
                    Err(x) => println!("  eval after {}: terminal {x}", crate::trace::describe(full, &c.action)),
                }
            }
            if let Some(r) = sel.receipt {
                println!("phase: {:?} — {}", r.status, r.selection_explanation);
                for c in &r.candidates {
                    let d: Vec<String> = c.details.iter().map(|f| format!("{}={}", f.label, f.value)).collect();
                    println!(
                        "  rank {:?} score {:?} p {:?}{} {}  {}",
                        c.rank,
                        c.score,
                        c.probability.map(|p| (p * 1000.0).round() / 1000.0),
                        if c.is_selected { " SELECTED" } else { "" },
                        crate::trace::describe(full, &c.action),
                        d.join(" ")
                    );
                }
            }
        }
        None
    }
}

fn short_debug_kind(w: &engine::types::game_state::WaitingFor) -> String {
    format!("{w:?}").chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()
}

fn cmd_probe(args: &[String]) -> Result<(), String> {
    let opts = parse_opts(args, &[]);
    let path = opts.positional.first().ok_or("probe: give an events file")?;
    let seed: u64 = opts.get("seed").ok_or("probe: give --seed GAME_SEED")?.parse().map_err(|_| "probe: bad --seed")?;
    let room: Option<u64> = opts.get("room").map(|r| r.parse()).transpose().map_err(|_| "probe: bad --room")?;
    let events = read_events(path)?;
    let (event, game) = events
        .iter()
        .filter(|e| room.is_none_or(|r| e.room as u64 == r))
        .find_map(|e| e.games().find(|g| g.seed == seed).map(|g| (e, g)))
        .ok_or("probe: no game with that seed")?;
    let default_at = game.decisions.iter().position(|d| d.r > 0).unwrap_or(game.decisions.len().saturating_sub(1));
    let at: usize = opts.num("at", default_at)?;
    println!("room {} seed {}: {} decisions recorded, ended {:?}; probing decision {at}", event.room, game.seed, game.decisions.len(), game.end);
    let why = match opts.get("why") {
        None => None,
        Some(d) => {
            let agent = crate::phase_agent::PhaseAgent::parse(&format!("phase:{d}:play"), &std::sync::Arc::new(CardPool::load(&opts.data_paths())?))?;
            agent.play_config().cloned()
        }
    };
    if why.is_some() {
        // phase's decision trace (top policy contributions for its choice).
        let _ = tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::new("phase_ai::decision_trace=debug"))
            .with_writer(std::io::stdout)
            .try_init();
    }
    let cards = CardPool::load(&opts.data_paths())?;
    let shared = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let mut agents: Vec<ProbeAgent> = (0..2)
        .map(|p| ProbeAgent {
            queue: game.decisions.iter().filter(|d| d.p == p).map(|d| d.c.clone()).collect(),
            left: at,
            shared: std::rc::Rc::clone(&shared),
            why: why.clone(),
        })
        .collect();
    let memory = MatchMemory::default();
    let (a, b) = agents.split_at_mut(1);
    play_game(
        GameSetup {
            cards: &cards,
            decks: [&event.decks[game.seats[0] as usize], &event.decks[game.seats[1] as usize]],
            seats: game.seats,
            memories: [&memory, &memory],
            seed: game.seed,
            trace: false,
            start: None,
            until_turn: None,
        },
        [&mut a[0], &mut b[0]],
    );
    Ok(())
}

/// Summarize refusals from room event files (their games' `refusals`) and
/// training notes (`RUN/notes/*.jsonl`, one refusal per line).
fn cmd_refusals(args: &[String]) -> Result<(), String> {
    let opts = parse_opts(args, &[]);
    if opts.positional.is_empty() {
        return Err("refusals: give event files, notes files or notes directories".into());
    }
    let mut files = Vec::new();
    for p in &opts.positional {
        let path = std::path::Path::new(p);
        if path.is_dir() {
            let mut inside: Vec<_> = std::fs::read_dir(path)
                .map_err(|e| format!("{p}: {e}"))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|f| f.extension().is_some_and(|x| x == "jsonl"))
                .collect();
            inside.sort();
            files.extend(inside);
        } else {
            files.push(path.to_path_buf());
        }
    }
    let mut refusals: Vec<crate::refusal::Refusal> = Vec::new();
    let (mut games, mut skipped) = (0u64, 0u64);
    for f in &files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            if let Ok(r) = serde_json::from_str::<crate::refusal::Refusal>(line) {
                refusals.push(r);
            } else if let Ok(event) = serde_json::from_str::<EventRecord>(line) {
                for game in event.games() {
                    games += 1;
                    refusals.extend(game.refusals.iter().cloned());
                }
            } else {
                skipped += 1;
            }
        }
    }
    println!("{} files, {} refusals{}", files.len(), refusals.len(), if games > 0 { format!(" in {games} room games") } else { String::new() });
    if skipped > 0 {
        println!("({skipped} unreadable lines skipped)");
    }
    let rows = crate::refusal::summarize(&refusals);
    crate::refusal::print_rows(&rows);
    if let Some(out) = opts.get("out") {
        let json = serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?;
        std::fs::write(out, json).map_err(|e| format!("{out}: {e}"))?;
        println!("wrote {out}");
    }
    Ok(())
}

fn cmd_replay(args: &[String]) -> Result<(), String> {
    let opts = parse_opts(args, &[]);
    let path = opts.positional.first().ok_or("replay: give an events file")?;
    let limit: usize = opts.num("games", 20)?;
    let cards = CardPool::load(&opts.data_paths())?;
    let events = read_events(path)?;
    let (mut checked, mut matched) = (0, 0);
    'outer: for event in &events {
        for game in event.games() {
            if checked >= limit {
                break 'outer;
            }
            let mut agents: Vec<ReplayAgent> = (0..2)
                .map(|p| ReplayAgent {
                    queue: game
                        .decisions
                        .iter()
                        .filter(|d| d.p == p)
                        .map(|d| d.c.clone())
                        .collect(),
                })
                .collect();
            let memory = MatchMemory::default();
            let (a, b) = agents.split_at_mut(1);
            let replayed = play_game(
                GameSetup {
                    cards: &cards,
                    decks: [&event.decks[game.seats[0] as usize], &event.decks[game.seats[1] as usize]],
                    seats: game.seats,
                    memories: [&memory, &memory],
                    seed: game.seed,
                    trace: false,
                    start: None,
                    until_turn: None,
                },
                [&mut a[0], &mut b[0]],
            );
            checked += 1;
            let same = replayed.winner == game.winner
                && replayed.turns == game.turns
                && replayed.decisions.len() == game.decisions.len()
                && replayed.decisions.iter().zip(&game.decisions).all(|(x, y)| (x.p, &x.c, x.n) == (y.p, &y.c, y.n))
                && same_end(&replayed.end, &game.end);
            if same {
                matched += 1;
            } else {
                println!(
                    "room {} seed {}: recorded winner {:?} turns {} decisions {}; replay {:?} {} {} ({:?})",
                    event.room,
                    game.seed,
                    game.winner,
                    game.turns,
                    game.decisions.len(),
                    replayed.winner,
                    replayed.turns,
                    replayed.decisions.len(),
                    replayed.end
                );
            }
        }
    }
    println!("replay: {matched}/{checked} games reproduced exactly");
    if matched == checked {
        Ok(())
    } else {
        Err("replay mismatch".into())
    }
}

// ── format ──────────────────────────────────────────────────────────────────

fn cmd_format(args: &[String]) -> Result<(), String> {
    let opts = parse_opts(args, &["allow-unsupported"]);
    let (_, format) = load(&opts)?;
    println!("{}: {} cards", format.spec.label(), format.card_list.len());
    println!("banned ({}):", format.banned.len());
    for name in &format.banned {
        println!("  {name}");
    }
    let packs = format.open_packs(1, 8)?;
    println!("sample pack:");
    for card in &packs[0][0] {
        println!("  {:9} {}", card.rarity, card.name);
    }
    Ok(())
}


// ── puzzles and fixed-deck games ────────────────────────────────────────────

fn event_of(spec: &FormatSpec, commit: &str, room: u64, seed: u64, agents: Vec<String>, decks: Vec<Vec<String>>, seats: [u8; 2], games: Vec<crate::game::GameRecord>, ms: u64) -> crate::record::EventRecord {
    let winner = games.first().and_then(|g| g.winner);
    crate::record::EventRecord {
        version: crate::record::RECORD_VERSION,
        room,
        seed,
        phase_commit: commit.to_string(),
        format: spec.clone(),
        banned: Vec::new(),
        agents,
        best_of: 1,
        packs: vec![Vec::new(), Vec::new()],
        picks: vec![Vec::new(), Vec::new()],
        decks,
        build_errors: vec![None, None],
        builds: Vec::new(),
        matches: vec![crate::record::MatchRecord { round: 0, seats, games, winner }],
        standings: Vec::new(),
        ms,
    }
}

fn file_safe(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

fn cmd_puzzles(args: &[String]) -> Result<(), String> {
    use crate::puzzle::{build, grade, load_puzzles};
    let opts = parse_opts(args, &[]);
    let puzzles = load_puzzles(opts.get("file").ok_or("--file is required")?)?;
    let agents: Vec<String> = opts.get("agents").ok_or("--agents is required")?.split(',').map(String::from).collect();
    let runs: u64 = opts.num("runs", 3)?;
    let seed: u64 = opts.num("seed", 1)?;
    let threads: usize = opts.num("threads", 8)?;
    let dir = PathBuf::from(opts.get("out-dir").ok_or("--out-dir is required")?);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let spec = FormatSpec::parse(opts.get("format").ok_or("--format is required")?)?;
    let (cards, _format) = load(&opts)?;
    let commit = phase_commit(&opts.phase_root());
    let jobs: Vec<(usize, usize)> = (0..agents.len()).flat_map(|a| (0..puzzles.len()).map(move |p| (a, p))).collect();
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, usize, crate::record::EventRecord, u64, Vec<(String, u64)>)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads.min(jobs.len()).max(1) {
            std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(scope, || loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                let Some(&(a, p)) = jobs.get(k) else { break };
                let pz = &puzzles[p];
                let started = Instant::now();
                let (mut games, mut passed, mut goals) = (Vec::new(), 0u64, Vec::<(String, u64)>::new());
                let mut decks = vec![Vec::new(), Vec::new()];
                for r in 0..runs {
                    let s = seed.wrapping_mul(1_000_003).wrapping_add(r * 7919 + p as u64);
                    let (state, d) = match build(&cards, pz, s) {
                        Ok(x) => x,
                        Err(e) => {
                            eprintln!("{e}");
                            break;
                        }
                    };
                    let opp = pz.opp_agent.clone().unwrap_or_else(|| "heuristic".into());
                    let (Ok(mut x), Ok(mut y)) = (crate::agent::make_agent(&agents[a], &cards, s), crate::agent::make_agent(&opp, &cards, s)) else {
                        eprintln!("bad agent");
                        break;
                    };
                    let memory = MatchMemory::default();
                    let g = play_game(
                        GameSetup {
                            cards: &cards,
                            decks: [&d[0], &d[1]],
                            seats: [0, 1],
                            memories: [&memory, &memory],
                            seed: s,
                            trace: true,
                            start: Some(state),
                            until_turn: Some(pz.turn + pz.until),
                        },
                        [x.as_mut(), y.as_mut()],
                    );
                    let marks = grade(pz, &g, &cards);
                    if goals.is_empty() {
                        goals = marks.iter().map(|(g, _)| (g.clone(), 0)).collect();
                    }
                    for (i, (_, ok)) in marks.iter().enumerate() {
                        goals[i].1 += u64::from(*ok);
                    }
                    passed += u64::from(marks.iter().all(|m| m.1));
                    decks = d.to_vec();
                    games.push(g);
                }
                let label = format!("{} | {}: {}/{} | {}", agents[a], pz.name, passed, runs, pz.about);
                let opp = pz.opp_agent.clone().unwrap_or_else(|| "heuristic".into());
                let ev = event_of(&spec, &commit, p as u64, seed, vec![label, opp], decks, [0, 1], games, started.elapsed().as_millis() as u64);
                eprintln!("{} {}: {passed}/{runs}", agents[a], pz.name);
                results.lock().expect("lock").push((a, p, ev, passed, goals));
            }).expect("spawn");
        }
    });
    let mut results = results.into_inner().expect("lock");
    results.sort_by_key(|r| (r.0, r.1));
    let mut summary = serde_json::Map::new();
    for (a, agent) in agents.iter().enumerate() {
        let path = dir.join(format!("puzzles-{}.jsonl", file_safe(agent)));
        let mut w = std::io::BufWriter::new(std::fs::File::create(&path).map_err(|e| e.to_string())?);
        let mut rows = Vec::new();
        for r in results.iter().filter(|r| r.0 == a) {
            writeln!(w, "{}", serde_json::to_string(&r.2).expect("serialize")).map_err(|e| e.to_string())?;
            rows.push(serde_json::json!({"puzzle": puzzles[r.1].name, "passed": r.3, "runs": runs, "goals": r.4}));
        }
        let solved = results.iter().filter(|r| r.0 == a && r.3 == runs).count();
        eprintln!("{agent}: {solved}/{} puzzles solved every run -> {}", puzzles.len(), path.display());
        summary.insert(agent.clone(), serde_json::json!({"solved": solved, "puzzles": rows}));
    }
    let text = serde_json::to_string_pretty(&summary).expect("serialize");
    std::fs::write(dir.join("puzzles-summary.json"), &text).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}

fn cmd_games(args: &[String]) -> Result<(), String> {
    use rand::Rng;
    let opts = parse_opts(args, &["trace"]);
    let a_spec = opts.get("a").ok_or("--a is required")?.to_string();
    let b_spec = opts.get("b").ok_or("--b is required")?.to_string();
    let decks_a = crate::puzzle::load_decks(opts.get("decks-a").ok_or("--decks-a is required")?)?;
    let decks_b = match opts.get("decks-b") {
        Some(p) => crate::puzzle::load_decks(p)?,
        None => decks_a.clone(),
    };
    let n: u64 = opts.num("games", 100)?;
    let seed: u64 = opts.num("seed", 1)?;
    let threads: usize = opts.num("threads", 14)?;
    let trace = opts.has("trace");
    let only: Option<u64> = match opts.get("only") {
        Some(v) => Some(v.parse().map_err(|_| format!("bad --only {v}"))?),
        None => None,
    };
    let out = PathBuf::from(opts.get("out").ok_or("--out is required")?);
    let spec = FormatSpec::parse(opts.get("format").ok_or("--format is required")?)?;
    let (cards, _format) = load(&opts)?;
    let commit = phase_commit(&opts.phase_root());
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let writer = Mutex::new(std::io::BufWriter::new(std::fs::File::create(&out).map_err(|e| e.to_string())?));
    let next = AtomicU64::new(0);
    let tally = Mutex::new([0u64; 4]); // a wins, b wins, draws, games
    let ends: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());
    let started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(scope, || loop {
                let mut i = next.fetch_add(1, Ordering::Relaxed);
                if let Some(k) = only {
                    // --only K: just game K of the N, for a replay.
                    if i > 0 {
                        break;
                    }
                    i = k;
                } else if i >= n {
                    break;
                }
                let s = derive_seed(seed, 7, i, 0);
                let mut rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(s);
                let da = &decks_a[rng.random_range(0..decks_a.len())];
                let db = &decks_b[rng.random_range(0..decks_b.len())];
                // Room seat 0 is agent a with deck a; they swap PlayerIds every other game.
                let flip = i % 2 == 1;
                let (Ok(mut x), Ok(mut y)) = (crate::agent::make_agent(&a_spec, &cards, s), crate::agent::make_agent(&b_spec, &cards, s ^ 1)) else {
                    eprintln!("bad agent");
                    break;
                };
                let memory = MatchMemory::default();
                let t = Instant::now();
                let (seats, decks, agents): ([u8; 2], [&[String]; 2], [&mut dyn Agent; 2]) =
                    if flip { ([1, 0], [db, da], [y.as_mut(), x.as_mut()]) } else { ([0, 1], [da, db], [x.as_mut(), y.as_mut()]) };
                let g = play_game(GameSetup { cards: &cards, decks, seats, memories: [&memory, &memory], seed: s, trace, start: None, until_turn: None }, agents);
                {
                    let mut c = tally.lock().expect("lock");
                    match g.winner {
                        Some(0) => c[0] += 1,
                        Some(_) => c[1] += 1,
                        None => c[2] += 1,
                    }
                    c[3] += 1;
                    let kind = serde_json::to_value(&g.end).ok().and_then(|v| v.get("kind").and_then(|k| k.as_str()).map(String::from)).unwrap_or_default();
                    *ends.lock().expect("lock").entry(kind).or_default() += 1;
                    if c[3] % 50 == 0 {
                        eprintln!("{} games, a {} b {} draws {}, {:.0}s", c[3], c[0], c[1], c[2], started.elapsed().as_secs_f64());
                    }
                }
                let ev = event_of(&spec, &commit, i, s, vec![a_spec.clone(), b_spec.clone()], vec![da.clone(), db.clone()], [0, 1], vec![g], t.elapsed().as_millis() as u64);
                let line = serde_json::to_string(&ev).expect("serialize");
                let mut w = writer.lock().expect("lock");
                let _ = writeln!(w, "{line}");
            }).expect("spawn");
        }
    });
    writer.into_inner().expect("lock").flush().map_err(|e| e.to_string())?;
    let c = tally.into_inner().expect("lock");
    let wr = (c[0] as f64 + 0.5 * c[2] as f64) / c[3].max(1) as f64;
    let summary = serde_json::json!({"a": a_spec, "b": b_spec, "games": c[3], "a_wins": c[0], "b_wins": c[1], "draws": c[2],
        "a_score": wr, "se": (wr * (1.0 - wr) / c[3].max(1) as f64).sqrt(), "ends": ends.into_inner().expect("lock"),
        "secs": started.elapsed().as_secs_f64(), "out": out.display().to_string()});
    println!("{summary}");
    Ok(())
}

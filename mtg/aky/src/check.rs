//! `aky-play check WHAT ...`: the large versions of the tests, for proof runs and
//! experiment records. Each prints one JSON line of counts, then "ok" or the first
//! differences, and ends with exit code 1 if anything differs (`speed` never does). Work
//! is done by several threads (`--threads`); games are numbered from `--seed`, so a run
//! can be done in parts. What each option means is told at the function; one that a
//! check doesn't know ends the program.
//!
//! | WHAT | what it proves | options besides `--seed`, `--threads` |
//! |---|---|---|
//! | `encoder` | encoding a view made from phase gives phase's own bytes, ids and rows, over real phase games (heuristic, random and floor players, both seats); it prints whether MTG_COMBAT_OBS is on, and is run once with it and once without | `--games N` |
//! | `golden` | writes `tests/golden/encoder.jsonl` from such games | `--games N` |
//! | `reader` | the positions of `tests/positions.json` give equal views from both engines | `--only NAME` (no seed or threads) |
//! | `leaks` | a world with other hidden cards, read anew from the engine, looks the same to the seat, at every decision of N games ([`leaks`]) | `--games N --bots random,floor_random` |
//! | `replay` | the same seed and actions give the same decisions, inputs and end; and a game from its action ids alone ([`replay`]) | `--games N --bots random,floor_random` |
//! | `sound` | N games: no panic, no unforeseen question, nothing unknown, no option without id while there is a free place, no refusal, under 1% cut off ([`sound`]); its `hash` is the same on every computer | `--games N --pairs A/B,C/D` |
//! | `rules` | on phase's games and with phase's look-aheads the floor's rules here say what phase's floor says (`floor/against.rs`) | `--games N` |
//! | `floors` | both floors on the same positions: facts and advice side by side | `--only NAME` |
//! | `truth` | what the floor bans or plays by force is right: each is played out, on games and on boards made for it (`floor/truth.rs`) | `--games N --bare N --crowded N --wild N --tell yes or no` |
//! | `games` | questions by kind, win rates, length and combat of the same players here and on phase | `--games N --a SPEC --b SPEC --engine aky or phase --take-back yes or no` |
//! | `show` | nothing: one game in words, to look at what another check found | `--seed DEAL --a SPEC --b SPEC --from K --most N` |
//! | `speed` | milliseconds a game and microseconds of each part, one thread, against the targets of the README | `--games N --floor-games N --rounds N` |
//!
//! `encoder` wants every byte equal to phase's own, with `Decision::like_phase` on,
//! and nothing "nearly" equal. It counts apart, and prints: rows in which a number is
//! dropped only by phase (`support::dropped_numbers`), and decisions a view can't
//! hold, by kind. A kind that isn't in [`EXPECTED`] makes it fail.
//!
//! selfplay's own `replay-check` compares final scores only: it isn't enough here.
//!
//! `encoder` and `golden` are in `check_encoder.rs`, `rules` and `floors` in
//! `floor/against.rs`, the others here.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use mtg_ai::play::{PlayGame, D_ACT, D_HIDDEN, D_OBS, N_POS};
use rand08::rngs::SmallRng;
use rand08::{Rng, SeedableRng};
use selfplay::cli::Agent;
use selfplay::game::Game;

use crate::act::Act;
use crate::encode::Decision;
use crate::game::{AkyGame, Clock};
use crate::speed::mix;
use crate::support::Inputs;
use crate::view::View;
use crate::waiting::Waiting;

/// Decisions of phase's a view can't hold: the text of `from_phase`'s error before
/// the ":", and why that is no loss.
pub const EXPECTED: [(&str, &str); 3] = [
    ("payment_mode", "phase stops before a Treasure is used up; here mana is paid without asking"),
    ("mana_payment", "phase asks how to pay; here mana is paid without asking"),
    ("whole_declaration", "a list of whole attacks or blocks: only seats that aren't asked in steps, and after a refusal"),
];

pub fn main(args: &[String]) {
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("encoder") => crate::check_encoder::encoder(rest),
        Some("golden") => crate::check_encoder::golden(rest),
        Some("rules") => done(crate::floor::against::check_rules(rest)),
        Some("floors") => done(crate::floor::against::check_floors(rest)),
        Some("truth") => done(truth(rest)),
        Some("reader") => done(reader(rest)),
        Some("leaks") => done(all_leaks(rest)),
        Some("replay") => done(all_replays(rest)),
        Some("sound") => done(all_sound(rest)),
        Some("games") => done(all_games(rest)),
        Some("speed") => done(speed(rest)),
        Some("show") => show(rest),
        other => selfplay::cli::die(&format!("check {}? It takes encoder, golden, reader, leaks, replay, sound, rules, floors, truth, games, speed or show", other.unwrap_or(""))),
    }
}

fn done(well: bool) {
    if !well {
        std::process::exit(1);
    }
}

/// What a check was called with: "--name VALUE" for each of its names, else the default.
/// Anything else ends the program, so that no misspelt option goes unnoticed.
struct Given(Vec<(&'static str, String)>);

impl Given {
    fn read(args: &[String], names: &[(&'static str, &str)]) -> Result<Given, String> {
        let mut out: Vec<(&'static str, String)> = names.iter().map(|(n, d)| (*n, d.to_string())).collect();
        let mut args = args.iter();
        while let Some(a) = args.next() {
            let known = out.iter_mut().find(|o| a.strip_prefix("--") == Some(o.0));
            match (known, args.next()) {
                (Some(o), Some(v)) => o.1.clone_from(v),
                _ => return Err(format!("check: {a}? It takes {}, each with a value", names.iter().map(|n| format!("--{}", n.0)).collect::<Vec<_>>().join(", "))),
            }
        }
        Ok(Given(out))
    }

    fn of(args: &[String], names: &[(&'static str, &str)]) -> Given {
        Given::read(args, names).unwrap_or_else(|e| selfplay::cli::die(&e))
    }

    fn text(&self, name: &str) -> &str {
        &self.0.iter().find(|o| o.0 == name).expect("one of the names").1
    }

    fn num(&self, name: &str) -> u64 {
        self.text(name).parse().unwrap_or_else(|_| selfplay::cli::die(&format!("check: --{name} {} is no number", self.text(name))))
    }
}

/// Runs `one` for games `seed..seed + games` on `threads` threads; `each` gets every
/// result, one at a time. A game that panics is an `Err`.
fn in_parts<T: Send>(seed: u64, games: u64, threads: u64, one: impl Fn(u64) -> T + Sync, each: impl FnMut(u64, Result<T, String>) + Send) {
    let (next, each) = (AtomicU64::new(seed), Mutex::new(each));
    let work = || loop {
        let deal = next.fetch_add(1, Ordering::Relaxed);
        if deal >= seed + games {
            break;
        }
        let r = catch_unwind(AssertUnwindSafe(|| one(deal))).map_err(|e| format!("panic: {}", crate::floor::panic_text(&*e)));
        (each.lock().expect("counting doesn't panic"))(deal, r);
    };
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            std::thread::Builder::new().stack_size(selfplay::cli::STACK).spawn_scoped(s, work).expect("a thread");
        }
    });
}

/// Failures by game, the first of them in words; how a check ends.
#[derive(Default)]
struct Faults {
    games: u64,
    first: Vec<String>,
}

impl Faults {
    fn add(&mut self, deal: u64, what: String) {
        self.games += 1;
        eprintln!("game {deal}: {what}");
        if self.first.len() < 10 {
            self.first.push(format!("game {deal}: {what}"));
        }
    }

    /// Prints "ok" or what is wrong.
    fn end(self, games: u64, more: Vec<String>) -> bool {
        if self.games == 0 && more.is_empty() {
            println!("ok");
            return true;
        }
        if self.games > 0 {
            println!("{} of {games} games failed, the first of them:\n{}", self.games, self.first.join("\n"));
        }
        more.iter().for_each(|m| println!("{m}"));
        false
    }
}

/// `check truth`: see `floor/truth.rs`.
fn truth(args: &[String]) -> bool {
    use crate::floor::truth::{boards, game, Tally};
    let given = Given::of(args, &[("games", "0"), ("bare", "0"), ("crowded", "0"), ("wild", "0"), ("seed", "1"), ("threads", "1"), ("tell", "no")]);
    let (seed, threads, tell) = (given.num("seed"), given.num("threads"), given.text("tell") == "yes");
    let (mut all, mut faults, mut skipped) = (Tally::default(), Faults::default(), BTreeMap::<String, u64>::new());
    let mut n = 0;
    for kind in ["games", "bare", "crowded", "wild"] {
        let count = given.num(kind);
        n += count;
        let one = |k| if kind == "games" { Ok(game(k)) } else { boards(kind, k) };
        in_parts(seed, count, threads, one, |k, r| {
            match r {
                Ok(Ok(t)) => {
                    for w in t.words.iter().filter(|w| tell || w.starts_with("FALSE")) {
                        println!("{w}");
                    }
                    all.add(Tally { words: Vec::new(), ..t });
                }
                Ok(Err(why)) => *skipped.entry(why.split(':').next().unwrap_or_default().into()).or_default() += 1,
                Err(e) => faults.add(k, e),
            }
            if all.games % 100 == 0 {
                eprintln!("{}", serde_json::json!(all));
            }
        });
    }
    println!("{}", serde_json::json!({"checked": all, "skipped": skipped}));
    let mut more = Vec::new();
    if all.false_ones() > 0 {
        more.push(format!("{} of what the floor calls certain is false", all.false_ones()));
    }
    if !all.trouble.is_empty() {
        more.push(format!("trouble: {:?}", all.trouble));
    }
    faults.end(n, more)
}

/// `check reader [--only NAME]`: `tests/reader.rs` for one position or all, in words.
fn reader(args: &[String]) -> bool {
    let given = Given::of(args, &[("only", "")]);
    let only = given.text("only");
    let (mut n, mut same) = (0, 0);
    for p in crate::support::positions().iter().filter(|p| p.only_here.is_none() && (only.is_empty() || p.name == only)) {
        n += 1;
        match read_both(p) {
            Ok(d) if d.is_empty() => same += 1,
            Ok(d) => println!("{} (phase | here):\n  {}", p.name, d.join("\n  ")),
            Err(e) => println!("{}: {e}", p.name),
        }
    }
    println!("{}", serde_json::json!({"positions": n, "same": same}));
    n > 0 && same == n
}

/// What differs between the two engines' views of a position, but for the deliberate
/// differences it names.
pub fn read_both(p: &crate::support::Position) -> Result<Vec<String>, String> {
    let (state, start) = p.to_phase()?;
    let layer = p.to_aky(Some(&start))?;
    let seat = crate::eng::seat(&layer.engine).ok_or("the game is over")?;
    let ours = crate::from_aky::view(&layer, &p.deck(seat));
    let theirs = crate::from_phase::position(&state, engine::types::player::PlayerId(seat), &p.names(seat))?;
    let mut wrong: Vec<String> = theirs.faults().into_iter().map(|f| format!("phase's view: {f}")).chain(ours.faults().into_iter().map(|f| format!("our view: {f}"))).collect();
    if Some(theirs.ask.waiting) != p.asks {
        wrong.push(format!("phase asks {:?}, not {:?}", theirs.ask.waiting, p.asks));
    }
    let (wanted, used) = crate::differences::agreed(&theirs, &ours);
    if used != p.differs {
        wrong.push(format!("differences used: {used:?}, named: {:?}", p.differs));
    }
    wrong.extend(crate::support::diff(&wanted, &ours));
    Ok(wrong)
}

/// The bots of `--bots`, by the game's number.
fn bots(given: &Given) -> Vec<&str> {
    let names: Vec<&str> = given.text("bots").split(',').collect();
    if let Some(n) = names.iter().find(|n| **n != "random" && AkyGame::bot(n).is_none()) {
        selfplay::cli::die(&format!("check: no bot {n}"));
    }
    names
}

const BOTS: (&str, &str) = ("bots", "random,floor_random");

/// `check leaks [--games N] [--seed S] [--threads T] [--bots random,floor_random]`.
fn all_leaks(args: &[String]) -> bool {
    let given = Given::of(args, &[("games", "200"), ("seed", "0"), ("threads", "2"), BOTS]);
    let (games, bots) = (given.num("games"), bots(&given));
    let (mut seen, mut faults, mut n) = (Leaks::default(), Faults::default(), 0);
    let one = |deal: u64| {
        let mut seen = Leaks::default();
        let r = leaks(deal, bots[(deal % bots.len() as u64) as usize], &mut seen);
        (seen, r)
    };
    in_parts(given.num("seed"), games, given.num("threads"), one, |deal, r| {
        n += 1;
        match r {
            Ok((s, r)) => {
                seen.add(&s);
                r.unwrap_or_else(|e| faults.add(deal, e));
            }
            Err(e) => faults.add(deal, e),
        }
        if n % 50 == 0 {
            eprintln!("{n} games, {} failed: {}", faults.games, serde_json::json!(seen));
        }
    });
    println!("{}", serde_json::json!({"games": n, "failed": faults.games, "seen": seen}));
    let limits = too_many_limits(seen.limits as u64, games + seen.played as u64);
    faults.end(games, seen.proves_something().err().into_iter().chain(limits).collect())
}

/// `check replay`, options as `check leaks`.
fn all_replays(args: &[String]) -> bool {
    let given = Given::of(args, &[("games", "200"), ("seed", "0"), ("threads", "2"), BOTS]);
    let (games, bots) = (given.num("games"), bots(&given));
    let (mut decisions, mut limits, mut faults, mut n) = (0, 0, Faults::default(), 0);
    in_parts(given.num("seed"), games, given.num("threads"), |deal| replay(deal, bots[(deal % bots.len() as u64) as usize]), |deal, r| {
        n += 1;
        match r.and_then(|r| r) {
            Ok((k, limited)) => (decisions, limits) = (decisions + k, limits + u64::from(limited)),
            Err(e) => faults.add(deal, e),
        }
        if n % 100 == 0 {
            eprintln!("{n} games, {} failed, {decisions} decisions", faults.games);
        }
    });
    println!("{}", serde_json::json!({"games": n, "failed": faults.games, "decisions": decisions, "limits": limits}));
    faults.end(games, too_many_limits(limits, games).into_iter().collect())
}

/// The random streams of one game's players.
struct Dice {
    bots: SmallRng,
    nets: rand_chacha::ChaCha8Rng,
}

impl Dice {
    fn new(deal: u64) -> Dice {
        Dice { bots: SmallRng::seed_from_u64(deal ^ 0xD1CE), nets: rand::SeedableRng::seed_from_u64(deal ^ 0xD1CE) }
    }
}

/// A player as in `arena`: `random`, `bot:NAME`, `net:PATH...`.
fn player<G: Game>(spec: &str) -> Agent<G> {
    let a = Agent::parse(spec, &G::spec());
    if matches!(a, Agent::Search(..)) {
        selfplay::cli::die("check: no search here; use arena");
    }
    a
}

/// Plays deal `deal` between two players; `each` sees every decision asked, with the
/// options as they are given to the player and the one taken.
fn whole<G: Game>(deal: u64, players: [&Agent<G>; 2], modes: [u8; 2], take_back: bool, each: &mut dyn FnMut(&G, u8, &[u16], u16)) -> G {
    let (mut g, mut dice, mut legal) = (G::new(2, deal), Dice::new(deal), Vec::new());
    (0..2).for_each(|s| g.set_mode(s, modes[usize::from(s)]));
    while let Some(seat) = g.to_move() {
        legal.clear();
        g.legal(&mut legal);
        if !take_back && legal.iter().any(|&a| !g.action_name(a).starts_with("CancelCast")) {
            legal.retain(|&a| !g.action_name(a).starts_with("CancelCast"));
        }
        let a = match players[usize::from(seat)] {
            Agent::Random => legal[dice.bots.gen_range(0..legal.len())],
            Agent::Bot(f, _) => legal[f(&g, &legal, &mut dice.bots)],
            net => crate::puzzle::net_among(net, &g, &legal, &mut dice.nets),
        };
        each(&g, seat, &legal, a);
        g.apply(a);
    }
    g
}

/// What the soundness check has seen.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Sound {
    pub games: u64,
    /// Decisions asked of a seat; all, forced ones too; steps of the engine.
    pub asked: u64,
    pub decisions: u64,
    pub engine_steps: u64,
    pub turns: u64,
    /// How the games ended.
    pub ends: BTreeMap<String, u64>,
    /// Notes by kind. A clean game leaves none.
    pub notes: BTreeMap<String, u64>,
    pub refused: u64,
    pub repaired: u64,
    pub cut: BTreeMap<String, u64>,
    /// Options without an action id because all 63 places were taken (a board full of
    /// tokens, every one a target), by question, and the games with any. phase drops them
    /// too. An option without an id while a place is free is a fault.
    pub unnamed: BTreeMap<String, u64>,
    pub games_unnamed: u64,
    /// The notes of the games that met a limit, at most 20.
    pub cut_off: Vec<String>,
    /// The sum of a hash per game over every input, option and action: equal on two
    /// computers if all their games are.
    pub hash: u64,
}

impl Sound {
    fn add(&mut self, o: &Sound) {
        self.games += o.games;
        self.asked += o.asked;
        self.decisions += o.decisions;
        self.engine_steps += o.engine_steps;
        self.turns += o.turns;
        self.refused += o.refused;
        self.repaired += o.repaired;
        self.games_unnamed += o.games_unnamed;
        self.cut_off.extend(o.cut_off.iter().take(20 - self.cut_off.len().min(20)).cloned());
        self.hash = self.hash.wrapping_add(o.hash);
        for (to, from) in [(&mut self.ends, &o.ends), (&mut self.notes, &o.notes), (&mut self.cut, &o.cut), (&mut self.unnamed, &o.unnamed)] {
            from.iter().for_each(|(k, n)| *to.entry(k.clone()).or_default() += n);
        }
    }

    /// Games stopped by a limit.
    fn capped(&self) -> u64 {
        self.ends.iter().filter(|(k, _)| k.ends_with("_cap")).map(|(_, n)| n).sum()
    }

    /// What is wrong over all games: one in a hundred or more met a limit.
    fn faults(&self) -> Vec<String> {
        let capped = self.capped();
        (capped * 100 >= self.games.max(1)).then(|| format!("{capped} of {} games were cut off by a limit; it must be under 1%", self.games)).into_iter().collect()
    }
}

/// Everything a decision gives a net or a critic, in one number.
fn hashed(g: &AkyGame, legal: &[u16], room: &mut Room) -> u64 {
    room.fill(g, legal);
    let mut h = 0;
    let mut add = |x: u64| h = mix(h ^ x);
    for bytes in [&room.obs, &room.hidden, &room.rows] {
        add(bytes.len() as u64);
        bytes.chunks(8).for_each(|c| add(c.iter().rev().fold(0, |x, b| x << 8 | u64::from(*b))));
    }
    for ids in [&room.sparse, &room.hidden_sparse] {
        add(ids.len() as u64);
        ids.iter().for_each(|x| add(u64::from(*x)));
    }
    legal.iter().for_each(|a| add(u64::from(*a)));
    h
}

/// Where inputs are written, as the runner does for a recorded decision.
struct Room {
    obs: Vec<u8>,
    hidden: Vec<u8>,
    rows: Vec<u8>,
    sparse: Vec<u32>,
    hidden_sparse: Vec<u32>,
}

impl Room {
    fn new() -> Room {
        Room { obs: vec![0; D_OBS], hidden: vec![0; D_HIDDEN], rows: Vec::new(), sparse: Vec::new(), hidden_sparse: Vec::new() }
    }

    fn fill(&mut self, g: &AkyGame, legal: &[u16]) {
        self.obs.fill(0);
        self.hidden.fill(0);
        self.rows.clear();
        self.rows.resize(legal.len() * D_ACT, 0);
        self.sparse.clear();
        self.hidden_sparse.clear();
        g.encode(&mut self.obs);
        g.encode_hidden(&mut self.hidden);
        g.encode_sparse(&mut self.sparse);
        g.encode_hidden_sparse(&mut self.hidden_sparse);
        g.action_features(legal, &mut self.rows);
    }
}

/// Whether an option could still get a place. The floor takes options off and frees theirs, so
/// this looks at the decision as it was before.
fn places_free(d: &Decision) -> bool {
    let before = Decision::new(std::sync::Arc::clone(&d.view), d.mode, d.step.clone());
    !(1..N_POS as u16).all(|id| before.ids.contains(&id))
}

/// One game: at every decision two or more different options, a view without faults and
/// the seat that is to move; no spell whose cast leads back to where it began (the engine
/// offered one that can't be cast, and took it back); at the end a result, and no note but
/// that of a limit.
pub fn sound(deal: u64, players: [&Agent<AkyGame>; 2]) -> (Sound, Result<(), String>) {
    let (mut s, mut wrong, mut room, mut hash) = (Sound { games: 1, ..Sound::default() }, None, Room::new(), mix(deal));
    let mut casting: Option<(u8, u64, String)> = None;
    let mut unknown = FirstUnknown::default();
    let mut g = whole(deal, players, players.map(Agent::mode), true, &mut |g: &AkyGame, seat, legal, a| {
        s.asked += 1;
        unknown.look(g, a);
        let now = hashed(g, legal, &mut room);
        hash = mix(hash ^ now ^ u64::from(a));
        let d = g.decision();
        let mut undone = None;
        if d.view.ask.waiting == Waiting::Priority {
            if let Some((by, _, card)) = casting.take().filter(|c| c.0 == seat && c.1 == now) {
                undone = Some(format!("seat {by} cast {card} and is where it was before"));
            }
            if matches!(d.view.options[d.index_of(a).expect("an option")], Act::Cast(_)) {
                casting = Some((seat, now, g.action_name(a)));
            }
        }
        let mut ids = legal.to_vec();
        ids.sort_unstable();
        ids.dedup();
        let fault = if undone.is_some() {
            undone
        } else if ids.len() < 2 || ids.len() < legal.len() {
            Some(format!("the options {legal:?}"))
        } else if g.mover() != Some(seat) || d.view.me != seat {
            Some(format!("seat {seat} is asked, but {:?} is to move and seat {} looks", g.mover(), d.view.me))
        } else if d.unnamed > 0 && places_free(d) {
            Some(format!("{} options without an id, and places are free: {:?}", d.unnamed, d.ids))
        } else {
            d.view.faults().first().cloned()
        };
        if d.unnamed > 0 {
            *s.unnamed.entry(d.view.ask.waiting.name().into()).or_default() += d.unnamed as u64;
        }
        if let (Some(f), true) = (fault, wrong.is_none()) {
            wrong = Some(format!("decision {}, {}: {f}", s.asked, d.view.ask.waiting.name()));
        }
    });
    let stats = g.stats().expect("statistics");
    let number = |k: &str| stats[k].as_u64().expect("a count");
    (s.decisions, s.engine_steps, s.turns, s.refused, s.repaired) = (number("decisions"), number("engine_steps"), number("turns"), number("refused"), number("repaired"));
    let end = stats["end"].as_str().expect("an end").to_string();
    s.cut = serde_json::from_value(stats["cut"].clone()).expect("counts");
    s.hash = mix(hash ^ mix(s.decisions) ^ u64::from(stats["winner"].as_u64().map_or(7, |w| w as u32)));
    let notes = g.take_notes();
    for n in &notes {
        let kind = serde_json::from_str::<serde_json::Value>(n).ok().and_then(|n| Some(n["kind"].as_str()?.to_string())).unwrap_or_else(|| "no JSON".into());
        *s.notes.entry(kind).or_default() += 1;
    }
    s.games_unnamed = u64::from(!s.unnamed.is_empty());
    s.cut_off = notes.iter().filter(|n| n.contains("_cap\"")).cloned().collect();
    let decided = g.scores().iter().any(|x| *x != 0.0);
    if wrong.is_none() {
        let bad = faulty(&notes);
        if !bad.is_empty() {
            wrong = Some(format!("notes: {bad:?}{}", unknown.told()));
        } else if s.refused > 0 {
            wrong = Some("an option was refused".into());
        } else if let Some(why) = strange_win(&g, &stats) {
            wrong = Some(why);
        } else if g.scores().iter().sum::<f32>() != 0.0 || decided != (end == "game_over" && !stats["winner"].is_null()) {
            wrong = Some(format!("scores {:?} after {end}, winner {}", g.scores(), stats["winner"]));
        }
    }
    s.ends.insert(end, 1);
    (s, wrong.map_or(Ok(()), Err))
}

/// The notes that tell of a fault: not that a limit was met, nor that a crowded board had
/// more options than places. Both are counted where they are left out here. In the worlds of
/// a search neither is a fault either.
fn faulty(notes: &[String]) -> Vec<&String> {
    let fine = |k: &str| k.ends_with("_cap") || k.starts_with("unnamed");
    notes.iter().filter(|n| {
        let Ok(n) = serde_json::from_str::<serde_json::Value>(n) else { return true };
        match (n["kind"].as_str(), n["seen"].as_object()) {
            (Some("worlds"), Some(seen)) => !seen.keys().all(|k| fine(k)),
            (Some(kind), _) => !fine(kind),
            _ => true,
        }
    }).collect()
}

/// `check leaks` and `check replay`: limits met, and boards with more options than places,
/// are a fault from one game in a hundred on.
fn too_many_limits(limits: u64, games: u64) -> Option<String> {
    (limits > 0 && limits * 100 >= games).then(|| format!("{limits} of {games} games met a limit or had options without a place; it must be under 1%"))
}

/// The cards of the formats played that keep their player from losing.
const CANNOT_LOSE: [&str; 1] = ["Herald of Eternal Dawn"];

/// A game won at no life by a player whose opponent has some: right only for one who
/// can't lose as long as they have such a card (the other has drawn from an empty library,
/// say). Anything else would be winner and loser mixed up, or a rule missing.
fn strange_win(g: &AkyGame, stats: &serde_json::Value) -> Option<String> {
    let winner = stats["winner"].as_u64()? as usize;
    let life = |s: usize| stats["life"][s].as_i64().expect("a life total");
    let safe = || {
        g.with_layer(|l| {
            let state = l.engine.state();
            state.battlefield.iter().any(|&o| usize::from(state.objects[o].controller.0) == winner && CANNOT_LOSE.contains(&state.name_of(o)))
        })
    };
    (life(winner) <= 0 && life(1 - winner) > 0 && !safe()).then(|| format!("seat {winner} won at {} life against {}", life(winner), life(1 - winner)))
}

/// Who plays in `check sound` if it isn't said: pairs by the game's number.
const PAIRS: &str = "random/random,bot:floor_random/bot:floor_random,bot:heuristic/random,bot:floor/bot:heuristic,random/bot:floor_random";

/// `check sound [--games N] [--seed S] [--threads T] [--pairs A/B,C/D]`: a line of
/// counts every 1,000 games on stderr. The last line's `hash` can be compared with that
/// of the same command on another computer.
fn all_sound(args: &[String]) -> bool {
    let given = Given::of(args, &[("games", "2000"), ("seed", "0"), ("threads", "2"), ("pairs", PAIRS)]);
    let games = given.num("games");
    let names: Vec<&str> = given.text("pairs").split(',').collect();
    let pairs: Vec<[Agent<AkyGame>; 2]> = names
        .iter()
        .map(|p| p.split_once('/').map(|(a, b)| [player(a), player(b)]).unwrap_or_else(|| selfplay::cli::die(&format!("check: --pairs {p}? It takes A/B"))))
        .collect();
    let (mut total, mut faults) = (Sound::default(), Faults::default());
    let line = |t: &Sound, failed: u64| {
        let mut v = serde_json::json!(t);
        (v["hash"], v["failed"]) = (format!("{:016x}", t.hash).into(), failed.into());
        v
    };
    in_parts(given.num("seed"), games, given.num("threads"), |deal| sound(deal, pairs[(deal % pairs.len() as u64) as usize].each_ref()), |deal, r| {
        match r {
            Ok((s, r)) => {
                total.add(&s);
                r.unwrap_or_else(|e| faults.add(deal, format!("{}: {e}", names[(deal % names.len() as u64) as usize])));
            }
            Err(e) => {
                total.games += 1;
                faults.add(deal, format!("{}: {e}", names[(deal % names.len() as u64) as usize]));
            }
        }
        if total.games % 1000 == 0 {
            eprintln!("{}", line(&total, faults.games));
        }
    });
    println!("{}", line(&total, faults.games));
    let more = total.faults();
    faults.end(games, more)
}

/// A decision of either program, as `check games` counts it.
pub trait Asked: Game {
    /// phase's name of the question, and how many options it has, struck ones too.
    fn asked(&self) -> (String, usize);
}

impl Asked for AkyGame {
    fn asked(&self) -> (String, usize) {
        let d = self.decision();
        (d.view.ask.waiting.name().into(), d.len())
    }
}

impl Asked for PlayGame {
    fn asked(&self) -> (String, usize) {
        let d = self.decision();
        let name: String = format!("{:?}", d.view.waiting_for).chars().take_while(|c| c.is_alphanumeric()).collect();
        (name, d.ids.len())
    }
}

/// Counts of one kind of question.
#[derive(Clone, Copy, Debug, Default)]
struct Kind {
    asked: u64,
    options: u64,
    /// Options the floor left.
    open: u64,
}

/// What `check games` adds up. A's share, the starter's and all per seat go by game.
#[derive(Default)]
struct Compared {
    games: u64,
    kinds: BTreeMap<String, Kind>,
    /// Name -> (sum, sum of squares) of one number per game.
    means: BTreeMap<String, (f64, f64)>,
    ends: BTreeMap<String, u64>,
    /// "A judged", "A open", "A forced land", "B struck loses": the floor's work.
    floor: BTreeMap<String, u64>,
}

impl Compared {
    fn note(&mut self, name: &str, x: f64) {
        let m = self.means.entry(name.into()).or_default();
        *m = (m.0 + x, m.1 + x * x);
    }

    /// One game, A in seat `a`.
    fn game(&mut self, stats: &serde_json::Value, a: usize) {
        self.games += 1;
        *self.ends.entry(stats["end"].as_str().unwrap_or("?").into()).or_default() += 1;
        let winner = stats["winner"].as_u64();
        let share = |seat: u64| winner.map_or(0.5, |w| f64::from(u8::from(w == seat)));
        self.note("a_wins", share(a as u64));
        let first = stats["first"].as_u64().unwrap_or(0);
        self.note("starter_wins", share(first));
        // On phase a player picks who starts, and by chance picks the other half the time.
        self.note("a_starts", f64::from(u8::from(first == a as u64)));
        for k in ["turns", "decisions"] {
            self.note(k, stats[k].as_f64().unwrap_or(0.0));
        }
        for k in ["mulligans", "attackers", "blockers", "block_choices", "no_blocks", "instant_own", "instant_opp", "instant_response", "flash_own", "flash_opp", "life"] {
            for (who, seat) in [("a", a), ("b", 1 - a)] {
                self.note(&format!("{k}_{who}"), stats[k][seat].as_f64().unwrap_or(0.0));
            }
        }
        for (who, seat) in [("A", a), ("B", 1 - a)] {
            let f = &stats["floor"][seat];
            for k in ["judged", "open"] {
                *self.floor.entry(format!("{who} {k}")).or_default() += f[k].as_u64().unwrap_or(0);
            }
            for k in ["forced", "struck"] {
                for (why, n) in f[k].as_object().into_iter().flatten() {
                    *self.floor.entry(format!("{who} {k} {why}")).or_default() += n.as_u64().unwrap_or(0);
                }
            }
        }
    }

    fn json(&self) -> serde_json::Value {
        let n = self.games.max(1) as f64;
        let round = |x: f64| (x * 1000.0).round() / 1000.0;
        let kinds: BTreeMap<&String, serde_json::Value> = self
            .kinds
            .iter()
            .map(|(k, c)| (k, serde_json::json!({"per_game": round(c.asked as f64 / n), "options": round(c.options as f64 / c.asked as f64), "open": round(c.open as f64 / c.asked as f64)})))
            .collect();
        // Mean and standard error.
        let means: BTreeMap<&String, [f64; 2]> = self.means.iter().map(|(k, (s, q))| (k, [round(s / n), round(((q / n - (s / n).powi(2)).max(0.0) / n).sqrt())])).collect();
        let asked: u64 = self.kinds.values().map(|c| c.asked).sum();
        serde_json::json!({"games": self.games, "ends": self.ends, "asked": round(asked as f64 / n), "per_game": means, "kinds": kinds,
            "floor_per_game": self.floor.iter().filter(|(_, times)| **times > 0).map(|(k, times)| (k.clone(), round(*times as f64 / n))).collect::<BTreeMap<String, f64>>()})
    }
}

/// The counters of quick spells in `stats`.
const QUICK: [&str; 5] = ["instant_own", "instant_opp", "instant_response", "flash_own", "flash_opp"];

/// Casts taken back (`CancelCast`, phase alone has it), by seat, and those of quick
/// spells: phase counts a spell when its cast begins, so one taken back and cast again
/// counts twice, and only without these are the two engines' counts comparable.
#[derive(Default)]
struct TakenBack {
    all: [u64; 2],
    quick: [u64; 2],
    /// The seat whose cast has begun, and its count of quick spells before.
    casting: Option<(usize, u64)>,
}

impl TakenBack {
    fn quick<G: Game>(g: &G, seat: usize) -> u64 {
        let s = g.stats().expect("statistics");
        QUICK.iter().map(|k| s[*k][seat].as_u64().unwrap_or(0)).sum()
    }

    /// At every decision, before it is made.
    fn look<G: Game>(&mut self, g: &G, seat: usize, a: u16) {
        let words = g.action_name(a);
        if words.starts_with("CancelCast") {
            self.all[seat] += 1;
            if let Some((_, before)) = self.casting.take().filter(|c| c.0 == seat) {
                self.quick[seat] += Self::quick(g, seat) - before;
            }
        } else if words.starts_with("CastSpell") {
            self.casting = Some((seat, Self::quick(g, seat)));
        } else if words.starts_with("PassPriority") {
            self.casting = None;
        }
    }
}

fn compared<G: Asked>(given: &Given) -> (Compared, Faults) {
    let players = ["a", "b"].map(|k| player::<G>(given.text(k)));
    // phase asks these for whole declarations otherwise.
    let mode = |a: &Agent<G>| if !matches!(a, Agent::Net(..)) && a.mode() == mtg_ai::combat::LISTED { mtg_ai::combat::STEPS } else { a.mode() };
    let take_back = match given.text("take-back") {
        "yes" => true,
        "no" => false,
        x => selfplay::cli::die(&format!("check: --take-back {x}? yes or no")),
    };
    let (mut all, mut faults) = (Compared::default(), Faults::default());
    let one = |deal: u64| {
        let a = (deal % 2) as usize;
        let seats = if a == 0 { [&players[0], &players[1]] } else { [&players[1], &players[0]] };
        let (mut kinds, mut back): (BTreeMap<String, Kind>, _) = (BTreeMap::new(), TakenBack::default());
        let g = whole(deal, seats, seats.map(mode), take_back, &mut |g: &G, seat, legal, a| {
            back.look(g, usize::from(seat), a);
            let (name, options) = g.asked();
            let k = kinds.entry(name).or_default();
            *k = Kind { asked: k.asked + 1, options: k.options + options as u64, open: k.open + legal.len() as u64 };
        });
        (kinds, g.stats().expect("statistics"), a, back)
    };
    in_parts(given.num("seed"), given.num("games"), given.num("threads"), one, |deal, r| match r {
        Ok((kinds, stats, a, back)) => {
            all.game(&stats, a);
            for (who, seat) in [("a", a), ("b", 1 - a)] {
                let quick: u64 = QUICK.iter().map(|k| stats[*k][seat].as_u64().unwrap_or(0)).sum();
                all.note(&format!("taken_back_{who}"), back.all[seat] as f64);
                all.note(&format!("quick_not_taken_back_{who}"), (quick - back.quick[seat]) as f64);
            }
            for (name, k) in kinds {
                let t = all.kinds.entry(name).or_default();
                *t = Kind { asked: t.asked + k.asked, options: t.options + k.options, open: t.open + k.open };
            }
            if all.games % 500 == 0 {
                eprintln!("{}", all.json());
            }
        }
        Err(e) => faults.add(deal, e),
    });
    (all, faults)
}

/// `check games [--games N] [--seed S] [--threads T] [--a SPEC] [--b SPEC]
/// [--engine aky|phase]`: questions by kind, and win rates, length, mulligans, attacks and
/// blocks per game as [mean, standard error]; A sits in seat 0 in even games. With
/// `--engine phase` the same players in `mtg-play`'s games, everyone but a net asked one
/// creature at a time, so that the two lines can be laid side by side. `--take-back no`:
/// nobody may take a cast back on phase, as here (left only where nothing else is offered).
fn all_games(args: &[String]) -> bool {
    let given = Given::of(args, &[("games", "1000"), ("seed", "0"), ("threads", "2"), ("a", "random"), ("b", "random"), ("engine", "aky"), ("take-back", "yes")]);
    let (all, faults) = match given.text("engine") {
        "aky" => compared::<AkyGame>(&given),
        "phase" => compared::<PlayGame>(&given),
        e => selfplay::cli::die(&format!("check: --engine {e}? aky or phase")),
    };
    let mut line = all.json();
    (line["engine"], line["a"], line["b"]) = (given.text("engine").into(), given.text("a").into(), given.text("b").into());
    println!("{line}");
    faults.end(given.num("games"), Vec::new())
}

/// `check show --seed DEAL [--a SPEC] [--b SPEC] [--from K] [--most N]`: the decisions of
/// one game in words, a line each, as `check sound` plays it (A in seat 0); its notes
/// and statistics at the end.
fn show(args: &[String]) {
    let given = Given::of(args, &[("seed", "0"), ("a", "random"), ("b", "random"), ("from", "0"), ("most", "100000")]);
    let players = ["a", "b"].map(|k| player::<AkyGame>(given.text(k)));
    let (from, most, mut k) = (given.num("from"), given.num("most"), 0);
    let mut g = whole(given.num("seed"), players.each_ref(), players.each_ref().map(Agent::mode), true, &mut |g: &AkyGame, seat, legal, a| {
        if (from..from + most).contains(&k) {
            let v = &g.decision().view;
            let others: Vec<String> = legal.iter().filter(|x| **x != a).map(|x| g.action_name(*x)).collect();
            println!("{k}: turn {} {:?} seat {seat} {}: {} | {}", v.turn, v.step, v.ask.waiting.name(), g.action_name(a), others.join(" | "));
        }
        k += 1;
    });
    g.take_notes().iter().for_each(|n| println!("{n}"));
    println!("{}", g.stats().expect("statistics"));
}

/// Nothing is looked ahead: what the floor's rules cost by themselves.
struct Blind(usize);

impl crate::floor::rules::Ahead for Blind {
    fn explore(&mut self, _: usize) -> Option<mtg_ai::floor::Outcome> {
        None
    }
    fn passing(&mut self, _: usize) -> Option<f32> {
        None
    }
    fn wins_anyway(&mut self, _: usize) -> bool {
        false
    }
    fn wins_surely(&mut self, _: usize) -> Option<u32> {
        None
    }
    fn of_use(&mut self, _: &View, _: usize) -> bool {
        false
    }
    fn undisturbed(&mut self) -> bool {
        false
    }
    fn castable_after(&mut self, _: usize) -> Option<usize> {
        None
    }
    fn doomed(&mut self) -> Vec<bool> {
        vec![false; self.0]
    }
}

/// `check speed [--games 4000] [--floor-games 200] [--seed S] [--rounds 3]`, one thread:
/// random players, every input written. First the games as they are, median of the
/// rounds, then once more with a clock in each part (looking at the clock costs too, so
/// the parts add up to a little more), then games of `floor_random` with the share of the
/// floor's time that isn't its rules reading the view. Targets: README. Missing one is
/// said, and is no failure.
fn speed(args: &[String]) -> bool {
    let given = Given::of(args, &[("games", "4000"), ("floor-games", "200"), ("seed", "0"), ("rounds", "3")]);
    let (games, seed) = (given.num("games").max(1), given.num("seed"));
    let run = |bot: &str, games: u64, timed: bool| {
        let (mut room, mut dice, mut legal) = (Room::new(), SmallRng::seed_from_u64(seed), Vec::new());
        let (mut asked, mut encode, mut rules, mut parts) = (0u64, 0u64, 0u64, Vec::new());
        let mut steps = 0;
        let start = Instant::now();
        for deal in seed..seed + games {
            let mut g = game(deal, bot);
            if timed {
                g.timed();
            }
            while g.to_move().is_some() {
                legal.clear();
                g.legal(&mut legal);
                let t = timed.then(Instant::now);
                room.fill(&g, &legal);
                if let Some(t) = t {
                    encode += t.elapsed().as_nanos() as u64;
                    let (d, t) = (g.decision(), Instant::now());
                    if d.mode == mtg_ai::combat::FLOOR {
                        std::hint::black_box(crate::floor::rules::decide(&d.view, d.step.as_ref(), &mut Blind(d.len())));
                        rules += t.elapsed().as_nanos() as u64;
                    }
                }
                asked += 1;
                g.apply(legal[dice.gen_range(0..legal.len())]);
            }
            steps += g.with_layer(|l| u64::from(l.counts.steps));
            parts.extend(g.clock());
        }
        (start.elapsed().as_secs_f64(), asked, encode, rules, steps, parts)
    };
    let _ = game(seed, "random"); // the tables and decks are made
    let mut secs: Vec<f64> = (0..given.num("rounds").max(1)).map(|_| run("random", games, false).0).collect();
    secs.sort_by(f64::total_cmp);
    let ms = secs[secs.len() / 2] * 1e3 / games as f64;
    let (_, asked, encode, _, steps, parts) = run("random", games, true);
    let sum = |f: fn(&Clock) -> u64| parts.iter().map(f).sum::<u64>() as f64 / 1e3;
    let (a, views) = (asked as f64, sum(|c| u64::from(c.views)) * 1e3);
    let round = |x: f64| (x * 100.0).round() / 100.0;
    let per_question = [("settle_and_list", sum(|c| c.settle) / a, 3.0), ("view", sum(|c| c.view) / views, 3.0), ("ids_and_inputs", (sum(|c| c.ids) + encode as f64 / 1e3) / a, 4.0)];
    let mut line = serde_json::json!({
        "games": games, "ms_per_game": round(ms), "ms_per_game_best_round": round(secs[0] * 1e3 / games as f64), "target_ms": 2.5, "asked_per_game": round(a / games as f64), "engine_steps_per_game": round(steps as f64 / games as f64),
        "thousand_decisions_per_second": round(a / games as f64 / ms), "us_take": round(sum(|c| c.take) / a),
    });
    let mut missed: Vec<String> = (ms > 2.5).then(|| format!("a game: {ms:.2} ms, target 2.5")).into_iter().collect();
    for (name, us, target) in per_question {
        line[format!("us_{name}")] = round(us).into();
        if us > target {
            missed.push(format!("{name}: {us:.2} us, target {target}"));
        }
    }
    let floor_games = given.num("floor-games");
    if floor_games > 0 {
        let (secs, asked, _, rules, _, parts) = run("floor_random", floor_games, true);
        let (floor, judged) = (parts.iter().map(|c| c.floor).sum::<u64>() as f64, parts.iter().map(|c| u64::from(c.judged)).sum::<u64>() as f64);
        // The rules were timed at the decisions left open; per decision judged alike.
        let rules = rules as f64 / asked.max(1) as f64;
        line["floor"] = serde_json::json!({"games": floor_games, "ms_per_game": round(secs * 1e3 / floor_games as f64), "judged_per_game": round(judged / floor_games as f64),
            "us_per_decision": round(floor / judged / 1e3), "us_rules_alone": round(rules / 1e3), "look_ahead_share": (1000.0 - 1000.0 * rules * judged / floor).round() / 1000.0});
    }
    println!("{line}");
    println!("{}", if missed.is_empty() { "ok: every target met".to_string() } else { format!("targets missed: {}", missed.join("; ")) });
    true
}

/// A game between two seats of a bot, whose moves are random here.
fn game(deal: u64, bot: &str) -> AkyGame {
    let mut g = AkyGame::new(2, deal);
    (0..2).for_each(|s| g.set_mode(s, AkyGame::bot_mode(bot)));
    g
}

/// `Err` with the first few of the differences.
fn same(what: &str, at: usize, diff: Vec<String>) -> Result<(), String> {
    if diff.is_empty() {
        return Ok(());
    }
    Err(format!("decision {at}: {what}\n  {}", diff[..diff.len().min(8)].join("\n  ")))
}

/// An option of those left: in three of ten decisions the heuristic's best, so that
/// more spells and attacks come up than by chance alone, else any.
fn some(g: &AkyGame, rng: &mut SmallRng) -> u16 {
    let mut legal = Vec::new();
    g.legal(&mut legal);
    if rng.gen_bool(0.3) {
        let best = AkyGame::bot("heuristic").expect("a bot");
        return legal[best(g, &legal, rng)];
    }
    legal[rng.gen_range(0..legal.len())]
}

/// The decision after which the layer first met a question it doesn't know, in words:
/// the note at the end of a game doesn't say where it was.
#[derive(Default)]
struct FirstUnknown {
    before: String,
    found: Option<String>,
}

impl FirstUnknown {
    /// At every decision, before it is made: `a` is what will be taken.
    fn look(&mut self, g: &AkyGame, a: u16) {
        if self.found.is_some() {
            return;
        }
        let v = &g.decision().view;
        if !g.with_layer(|l| l.counts.unknown.is_empty()) {
            let options: Vec<String> = (0..g.decision().len().min(12)).map(|i| crate::words::option(g.decision(), i)).collect();
            let stack: Vec<&str> = v.stack.iter().map(|e| e.name.map_or("?", |n| n.text)).collect();
            self.found = Some(format!("turn {} {:?} {}: {}; on the stack {stack:?}; before it {}", v.turn, v.step, v.ask.waiting.name(), options.join(" | "), self.before));
        }
        self.before = format!("{} {}", v.ask.waiting.name(), g.action_name(a));
    }

    fn told(&self) -> String {
        self.found.as_ref().map(|f| format!("; the first unknown question by {f}")).unwrap_or_default()
    }
}

/// One random game played twice at once, the second changed for a copy of itself now
/// and then (which must give the same decision when it is made anew from its engine),
/// and then from its action ids alone: the same decisions with the same
/// inputs, to the order of the sparse ids, and the same end. No note tells of a
/// fault. Returns the number of decisions, and whether a note tells of a limit met or of
/// options without a place.
pub fn replay(deal: u64, bot: &str) -> Result<(usize, bool), String> {
    let mut rng = SmallRng::seed_from_u64(deal);
    let (mut g, mut again) = (game(deal, bot), game(deal, bot));
    let (mut actions, mut unknown) = (Vec::new(), FirstUnknown::default());
    while let Some(seat) = g.to_move() {
        if again.to_move() != Some(seat) {
            return Err(format!("decision {}: another seat", actions.len()));
        }
        same("another game from the same seed and actions", actions.len(), Inputs::of(g.decision()).diff(&Inputs::of(again.decision()), true))?;
        if rng.gen_bool(0.1) || g.decision().step.is_some() && rng.gen_bool(0.3) {
            again = again.clone();
            // Also what a copy doesn't show at once: how far a declaration has come.
            same("a copy, read again, is another", actions.len(), Inputs::of(g.decision()).diff(&Inputs::of(&again.reread()), true))?;
        }
        let a = some(&g, &mut rng);
        unknown.look(&g, a);
        (g.apply(a), again.apply(a));
        actions.push(a);
    }
    let mut blind = game(deal, bot);
    for (k, &a) in actions.iter().enumerate() {
        blind.to_move().ok_or_else(|| format!("from the actions the game ends at decision {k} of {}", actions.len()))?;
        blind.apply(a);
    }
    for (other, how) in [(&mut again, "beside it"), (&mut blind, "from its actions")] {
        if other.to_move().is_some() || other.stats() != g.stats() {
            return Err(format!("played {how} it ends otherwise: {:?} | {:?}", g.stats(), other.stats()));
        }
    }
    let notes = g.take_notes();
    match faulty(&notes) {
        bad if bad.is_empty() => Ok((actions.len(), !notes.is_empty())),
        bad => Err(format!("notes: {bad:?}{}", unknown.told())),
    }
}

/// What the leak check has looked at, over all its games.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Leaks {
    pub decisions: usize,
    /// Worlds looked at, and those in which the hidden cards (as the critic sees
    /// them) were others than in the game.
    pub worlds: usize,
    pub changed: usize,
    /// Worlds that couldn't be dealt: they show nothing.
    pub undealt: usize,
    /// Worlds played on in, and decisions made there.
    pub played: usize,
    pub played_decisions: usize,
    /// Games, and worlds played on in, with a note of a limit met or of options without a
    /// place: no fault, and no leak.
    pub limits: usize,
}

impl Leaks {
    fn add(&mut self, o: &Leaks) {
        self.decisions += o.decisions;
        self.worlds += o.worlds;
        self.changed += o.changed;
        self.undealt += o.undealt;
        self.played += o.played;
        self.played_decisions += o.played_decisions;
        self.limits += o.limits;
    }

    /// A check in which nothing hidden ever changed finds no leak, whatever leaks.
    pub fn proves_something(&self) -> Result<(), String> {
        if self.worlds > 0 && self.changed * 5 >= self.worlds && self.played > 0 && self.undealt * 100 <= self.worlds {
            return Ok(());
        }
        Err(format!("the check itself is weak: hidden cards must change in a fifth of the worlds, some must be played on in, under 1% undealt: {self:?}"))
    }
}

/// One random game. At every decision:
///
/// 1. The decision made once more from the engine is the one the game holds.
/// 2. In a world with other hidden cards the decision made anew from that world's
///    engine (options and moves, view, ids, every byte the net sees, the floor's
///    verdict) is the same; only the critic's inputs may differ. The pending decision
///    of a world is a copy, so comparing that alone would find nothing.
/// 3. Now and then the world is played on for up to 20 decisions, each of them again
///    the one its engine gives, without trouble.
pub fn leaks(deal: u64, bot: &str, seen: &mut Leaks) -> Result<(), String> {
    let mut rng = SmallRng::seed_from_u64(deal);
    let mut g = game(deal, bot);
    let moves = |g: &AkyGame| g.with_layer(|l| if g.decision().step.is_some() { Vec::new() } else { l.options().to_vec() });
    let mut k = 0;
    while let Some(seat) = g.to_move() {
        let now = Inputs::of(g.decision());
        same("read again, the game's own decision is another", k, now.diff(&Inputs::of(&g.reread()), true))?;
        let mut world = g.determinize(seat, &mut rng);
        seen.decisions += 1;
        if world.mover().is_none() {
            seen.undealt += 1;
        } else {
            let there = Inputs::of(&world.reread());
            same("something hidden shows (game | world)", k, now.diff(&there, false))?;
            same("the copied decision isn't the world's own", k, there.diff(&Inputs::of(world.decision()), true))?;
            if moves(&g) != moves(&world) {
                return Err(format!("decision {k}: an option is taken by another move in the world: {:?} | {:?}", moves(&g), moves(&world)));
            }
            seen.worlds += 1;
            seen.changed += usize::from((&now.hidden, &now.hidden_sparse) != (&there.hidden, &there.hidden_sparse));
            if rng.gen_bool(0.05) {
                seen.played += 1;
                for _ in 0..20 {
                    if world.to_move().is_none() {
                        break;
                    }
                    same("played on in the world: read again it is another", k, Inputs::of(world.decision()).diff(&Inputs::of(&world.reread()), true))?;
                    let a = some(&world, &mut rng);
                    world.apply(a);
                    seen.played_decisions += 1;
                }
                let notes = world.take_notes();
                seen.limits += usize::from(notes.len() > faulty(&notes).len());
                if !faulty(&notes).is_empty() {
                    return Err(format!("decision {k}: played on in the world: {:?}", faulty(&notes)));
                }
            }
        }
        let a = some(&g, &mut rng);
        g.apply(a);
        k += 1;
    }
    let notes = g.take_notes();
    seen.limits += usize::from(notes.len() > faulty(&notes).len());
    // Worlds that couldn't be dealt are counted above, and judged in `proves_something`.
    match faulty(&notes).into_iter().filter(|n| !n.contains("\"undealt\"")).collect::<Vec<_>>() {
        bad if bad.is_empty() => Ok(()),
        bad => Err(format!("notes: {bad:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_option_nobody_knows_is_refused() {
        let args = |s: &str| s.split(' ').filter(|x| !x.is_empty()).map(String::from).collect::<Vec<_>>();
        let names = [("games", "10"), ("a", "random")];
        let given = Given::read(&args("--a bot:floor"), &names).expect("known");
        assert_eq!((given.num("games"), given.text("a")), (10, "bot:floor"));
        for bad in ["--game 5", "games 5", "--games", "--games 5 --a"] {
            assert!(Given::read(&args(bad), &names).is_err(), "{bad}");
        }
    }

    /// One in a hundred cut off is too many, whatever the limit.
    #[test]
    fn games_cut_off_are_a_fault_from_one_in_a_hundred() {
        let mut s = Sound { games: 99, ends: [("game_over".to_string(), 99)].into(), hash: u64::MAX, ..Sound::default() };
        assert_eq!(s.faults(), Vec::<String>::new());
        s.add(&Sound { games: 1, ends: [("step_cap".to_string(), 1)].into(), hash: 3, ..Sound::default() });
        assert_eq!((s.games, s.capped(), s.hash, s.faults().len()), (100, 1, 2, 1));
        s.add(&Sound { games: 1, ends: [("game_over".to_string(), 1)].into(), ..Sound::default() });
        assert!(s.faults().is_empty());
    }

    /// Every game is played once, and one that panics is told by its number.
    #[test]
    fn a_game_that_panics_costs_itself_alone() {
        let mut got = Vec::new();
        in_parts(5, 20, 3, |k| if k == 9 { panic!("nine") } else { k }, |k, r| got.push((k, r)));
        got.sort_by_key(|g| g.0);
        let want: Vec<(u64, Result<u64, String>)> = (5..25).map(|k| (k, if k == 9 { Err("panic: nine".into()) } else { Ok(k) })).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn a_games_line_says_who_won_from_which_seat() {
        let mut c = Compared::default();
        let game = |winner: serde_json::Value, first: u8| {
            let two = serde_json::json!([1, 3]);
            serde_json::json!({"end": "game_over", "winner": winner, "first": first, "turns": 10, "decisions": 100, "mulligans": two, "attackers": two, "blockers": two,
                "block_choices": two, "no_blocks": two, "instant_own": two, "instant_opp": two, "instant_response": two, "flash_own": two, "flash_opp": two, "life": two})
        };
        c.game(&game(0.into(), 0), 0);
        c.game(&game(0.into(), 1), 1);
        c.game(&game(serde_json::Value::Null, 1), 1);
        c.game(&game(1.into(), 1), 1);
        let line = c.json();
        // A won the first and the last, drew the third; the starter won the first and the last, too.
        assert_eq!((&line["per_game"]["a_wins"], &line["per_game"]["starter_wins"]), (&serde_json::json!([0.625, 0.207]), &serde_json::json!([0.625, 0.207])));
        // A sat in seat 0 once: 1, then 3 three times.
        assert_eq!((&line["per_game"]["attackers_a"][0], &line["per_game"]["attackers_b"][0]), (&2.5.into(), &1.5.into()));
    }

    #[test]
    fn a_limit_met_is_no_fault_and_all_else_is() {
        let notes: Vec<String> = ["object_cap", "unnamed", "panic", "unknown_question"].iter().map(|k| serde_json::json!({"kind": k, "text": "step_cap"}).to_string()).chain(["no JSON _cap\"".into()]).collect();
        assert_eq!(faulty(&notes), [&notes[2], &notes[3], &notes[4]]);
        assert!(faulty(&notes[..2]).is_empty());
        // The same in the worlds of a search.
        let worlds = |seen: &[&str]| vec![serde_json::json!({"kind": "worlds", "seen": seen.iter().map(|k| (k.to_string(), 1.into())).collect::<serde_json::Map<_, _>>()}).to_string()];
        assert!(faulty(&worlds(&["object_cap", "unnamed: Priority"])).is_empty());
        assert_eq!(faulty(&worlds(&["object_cap", "panic: step_cap here"])).len(), 1);
        assert!(too_many_limits(0, 10).is_none() && too_many_limits(1, 101).is_none() && too_many_limits(1, 100).is_some());
    }

    #[test]
    fn a_leak_check_that_changes_nothing_fails() {
        let good = Leaks { decisions: 100, worlds: 100, changed: 90, undealt: 0, played: 5, played_decisions: 60, limits: 0 };
        assert_eq!(good.proves_something(), Ok(()));
        for weak in [Leaks { changed: 0, ..good.clone() }, Leaks { undealt: 50, ..good.clone() }, Leaks { played: 0, ..good.clone() }, Leaks::default()] {
            assert!(weak.proves_something().is_err(), "{weak:?}");
        }
    }
}

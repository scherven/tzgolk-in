//! One game of Magic on Antikythera as a selfplay game: the counterpart of
//! `mtg_ai::play::PlayGame`, with the same `Spec` (but for `rules_version`),
//! deals, statistics and bots.
//!
//! The engine is behind a lock because `Game` asks for `Sync` and the engine
//! keeps caches in cells. `&self` calls read the [`Decision`], which is plain data;
//! only `determinize`, `reread`, `verdict` and `stats` take the lock, and none keeps
//! it while it deals a world or judges: they work on a copy. `&mut self` calls need
//! no lock ([`AkyGame::layer`]). A lock left by a panic is taken all the same: the
//! game it belongs to is stopped, and what is read of it then is only counts.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;

use antikythera_core::engine::GameConfig;
use antikythera_core::ids::PlayerId;
use mtg_ai::combat;
use mtg_ai::ctx::ctx;
use mtg_ai::encoder::Encoder;
use rand08::rngs::SmallRng;
use selfplay::game::{BotFn, Entities, Game, Spec};

use crate::act::Act;
use crate::cards::cards;
use crate::encode::Decision;
use crate::floor::{Scene, Trouble};
use crate::layer::{Layer, Move, Status};
use crate::names::Name;
use crate::speed::mix;
use crate::view::View;
use crate::{eng, from_aky, steps};

/// Limits of a game, all counts, so that a game goes the same on every computer.
/// A game that meets one is a draw and leaves one note, whose kind is its end:
/// "decision_cap", "step_cap" or "object_cap" (`model_tests.cut_off` counts them).
pub mod caps {
    /// Decisions, forced ones counted (as `mtg_ai::play::MAX_DECISIONS`).
    pub const DECISIONS: usize = mtg_ai::play::MAX_DECISIONS;
    /// Steps of the engine since the start, silent ones too.
    pub const STEPS: u32 = 50_000;
    /// Cards, tokens and stack entries in the game (MTG_MAX_OBJECTS, as on phase).
    pub fn objects() -> usize {
        mtg_room::game::max_objects()
    }
}

/// The question a seat is asked now.
#[derive(Clone)]
struct Pending {
    decision: Decision,
    seat: u8,
    /// At a step of an attack or block: the options taken in the steps before it.
    steps: Vec<usize>,
}

/// One seat's floor over a game (`mtg_ai::play`'s `FloorCount`).
#[derive(Clone, Debug, Default)]
pub struct FloorCount {
    pub judged: u32,
    pub open: u32,
    pub forced: BTreeMap<&'static str, u32>,
    pub struck: BTreeMap<&'static str, u32>,
}

/// One seat's combat and quick spells over a game, counted as in `mtg_ai::play`:
/// `block_choices` are declarations with more than one possible answer. Attackers
/// and blockers are counted by the layer, which declares some by itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub block_choices: u32,
    pub no_blocks: u32,
    pub instant_own: u32,
    pub instant_opp: u32,
    pub instant_response: u32,
    pub flash_own: u32,
    pub flash_opp: u32,
}

/// Where the time of a game goes, in nanoseconds (`check speed`). Nothing in the game
/// reads it, and only a game that was asked to ([`AkyGame::timed`]) looks at a clock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock {
    /// `Layer::settle`: the engine's steps up to a question, its options listed.
    pub settle: u64,
    pub view: u64,
    /// The steps of a declaration, action ids and the heuristic's scores.
    pub ids: u64,
    pub floor: u64,
    /// `Layer::take` and `declare`: the engine's own step.
    pub take: u64,
    /// Views read; decisions judged by the floor.
    pub views: u32,
    pub judged: u32,
}

fn since(t: Option<Instant>) -> u64 {
    t.map_or(0, |t| t.elapsed().as_nanos() as u64)
}

/// Everything of a game but the engine.
#[derive(Clone)]
struct Rest {
    decks: [Arc<Vec<(Name, u32)>>; 2],
    /// Deck colours for `stats`.
    colors: [u8; 2],
    seed: u64,
    first: u8,
    modes: [u8; 2],
    pending: Option<Pending>,
    /// Decisions so far, forced ones too: finished declarations and moves.
    steps: usize,
    over: bool,
    winner: Option<u8>,
    /// Why it stopped, if not by the rules ("" while running).
    end: &'static str,
    turn: u32,
    life: [i32; 2],
    tally: [Tally; 2],
    floor: [FloorCount; 2],
    trouble: Trouble,
    notes: Vec<String>,
    last_refused: bool,
    refused: u32,
    /// Options that got no action id (`Decision::unnamed`), over all decisions asked,
    /// by question.
    unnamed: BTreeMap<&'static str, usize>,
    clock: Option<Clock>,
}

impl Rest {
    fn count_unnamed(&mut self, d: &Decision) {
        if d.unnamed > 0 {
            *self.unnamed.entry(d.view.ask.waiting.name()).or_default() += d.unnamed;
        }
    }
}

pub struct AkyGame {
    layer: Mutex<Layer>,
    rest: Rest,
    /// Why worlds couldn't be dealt from this game (`determinize`, which has
    /// `&self`). Written into the notes at the end.
    undealt: Mutex<Trouble>,
}

impl Clone for AkyGame {
    fn clone(&self) -> AkyGame {
        let layer = self.lock().clone();
        AkyGame { layer: Mutex::new(layer), rest: self.rest.clone(), undealt: Mutex::default() }
    }
}

/// How many seeds `determinize` tries before it gives a stopped game.
const DEALS: u32 = 8;
/// The end of a world that couldn't be dealt.
const NO_WORLD: &str = "no_world";

/// The decks of this process: `ctx().decks` without those that name a card the
/// engine doesn't have. The first use says on stderr how many were left out and
/// the names, so a deal is the same pair as in `mtg-play` exactly when the
/// deck file has none of those; comparisons of the two programs must use such a file
/// (`aky-play decks FILE OUT` writes one).
pub fn decks() -> &'static [&'static [String]] {
    static DECKS: OnceLock<Vec<&'static [String]>> = OnceLock::new();
    DECKS.get_or_init(|| {
        let mut sieve = Sieve::default();
        let kept: Vec<&[String]> = ctx().decks.iter().map(Vec::as_slice).filter(|d| sieve.keeps(d)).collect();
        if let Some(line) = sieve.report() {
            eprintln!("aky-play: {line}");
        }
        kept
    })
}

/// Tells the decks this engine can play from the others, and counts those.
#[derive(Default)]
pub struct Sieve {
    known: std::collections::HashMap<String, bool>,
    pub decks: usize,
    pub left_out: usize,
    /// Cards the engine doesn't have -> decks that name them.
    pub missing: BTreeMap<String, usize>,
}

impl Sieve {
    pub fn keeps(&mut self, deck: &[String]) -> bool {
        self.decks += 1;
        let mut missing: Vec<&String> = Vec::new();
        for n in deck {
            let known = match self.known.get(n) {
                Some(&k) => k,
                None => *self.known.entry(n.clone()).or_insert(cards().deck(std::slice::from_ref(n)).is_ok()),
            };
            if !known && !missing.contains(&n) {
                missing.push(n);
            }
        }
        self.left_out += usize::from(!missing.is_empty());
        missing.iter().for_each(|n| *self.missing.entry((*n).clone()).or_default() += 1);
        missing.is_empty()
    }

    /// None if nothing was left out.
    pub fn report(&self) -> Option<String> {
        let names: Vec<String> = self.missing.iter().map(|(n, k)| format!("{n} (in {k})")).collect();
        (self.left_out > 0).then(|| format!("{} of {} decks left out: this engine doesn't have {}", self.left_out, self.decks, names.join(", ")))
    }
}

/// `aky-play decks IN OUT`: copies a file of JSON lines `{"deck": [names]}` without the
/// decks this engine can't play, every other line as it is. OUT appears only when it is
/// whole. Returns what to print.
pub fn copy_decks(from: &str, to: &str) -> Result<String, String> {
    use std::io::{BufRead, Write};
    let fail = |path: &str| { let path = path.to_string(); move |e: std::io::Error| format!("{path}: {e}") };
    if std::path::Path::new(to).exists() {
        return Err(format!("{to} is there already: give a new name"));
    }
    let part = format!("{to}.part");
    let input = std::io::BufReader::new(std::fs::File::open(from).map_err(fail(from))?);
    let mut out = std::io::BufWriter::new(std::fs::File::create(&part).map_err(fail(&part))?);
    let mut sieve = Sieve::default();
    for (k, line) in input.lines().enumerate() {
        let line = line.map_err(fail(from))?;
        if line.trim().is_empty() {
            continue;
        }
        #[derive(serde::Deserialize)]
        struct Line {
            deck: Vec<String>,
        }
        let deck = serde_json::from_str::<Line>(&line).map_err(|e| format!("{from}, line {}: {e}", k + 1))?.deck;
        if sieve.keeps(&deck) {
            writeln!(out, "{line}").map_err(fail(&part))?;
        }
    }
    out.flush().map_err(fail(&part))?;
    std::fs::rename(&part, to).map_err(fail(to))?;
    Ok(format!("{to}: {} decks. {}", sieve.decks - sieve.left_out, sieve.report().unwrap_or_else(|| "None left out.".into())))
}

/// Why a seat can't be asked in `mode`; None if it can.
pub fn mode_error(mode: u8) -> Option<String> {
    let what = match mode {
        combat::STEPS | combat::FLOOR => return None,
        combat::LISTED => "chooses whole attacks and blocks from phase's short list",
        combat::PLANNED => "has its attacks and blocks planned by phase",
        combat::PHASE => "is phase's own AI",
        _ => "is unknown",
    };
    Some(format!(
        "a player in mode {mode} can't play here. Mode {mode} {what}, and this program runs on the Antikythera engine. It has modes {} (attack and \
         block one creature at a time) and {} (the same, on the rules floor). For a net, write the mode into its name (net:PATH^{}), or play it with mtg-play.",
        combat::STEPS, combat::FLOOR, combat::FLOOR
    ))
}

impl AkyGame {
    /// A game between two decks. `Err`: names the engine has no card for.
    /// The starter and all shuffles come from `seed`
    /// (`speed::mix`; the starter is `mix(seed ^ 0x57A7) & 1`).
    pub fn with_decks(decks: [&[String]; 2], seed: u64) -> Result<AkyGame, Vec<String>> {
        let mut lists = Vec::with_capacity(2);
        let mut missing: Vec<String> = Vec::new();
        for d in decks {
            match cards().deck(d) {
                Ok(list) => lists.push(list),
                Err(names) => names.into_iter().for_each(|n| if !missing.contains(&n) { missing.push(n) }),
            }
        }
        if !missing.is_empty() {
            return Err(missing);
        }
        let config = GameConfig { decks: lists, starting_life: 20, seed: mix(seed), logging: false, sideboards: Vec::new() };
        let starter = (mix(seed ^ 0x57A7) & 1) as u8;
        let engine = eng::start(cards().pool.clone(), &config, PlayerId(starter));
        Ok(AkyGame::from_layer(Layer::new(engine), decks, seed))
    }

    /// A game from a position (puzzles, tests); `decks` is what each seat knows its deck
    /// to be (the inputs' count of what is left in the library).
    pub fn from_layer(layer: Layer, decks: [&[String]; 2], seed: u64) -> AkyGame {
        let state = eng::shown(&layer.engine);
        let rest = Rest {
            decks: decks.map(from_aky::deck), colors: decks.map(colors), seed, first: state.active_player.0, modes: [combat::STEPS; 2], pending: None, steps: 0, over: false,
            winner: None, end: "", turn: state.turn_number, life: [0, 1].map(|p| state.players[p].life), tally: Default::default(), floor: Default::default(),
            trouble: Trouble::default(), notes: Vec::new(), last_refused: false, refused: 0, unnamed: BTreeMap::new(), clock: None,
        };
        AkyGame { layer: Mutex::new(layer), rest, undealt: Mutex::default() }
    }

    /// From now on this game notes where its time goes ([`AkyGame::clock`]).
    pub fn timed(&mut self) {
        self.rest.clock = Some(Clock::default());
    }

    pub fn clock(&self) -> Option<Clock> {
        self.rest.clock
    }

    /// Now, if this game is timed.
    fn now(&self) -> Option<Instant> {
        self.rest.clock.is_some().then(Instant::now)
    }

    fn clocked(&mut self, add: impl FnOnce(&mut Clock)) {
        if let Some(c) = &mut self.rest.clock {
            add(c);
        }
    }

    /// Reads the engine (puzzles' goals, notes).
    pub fn with_layer<T>(&self, read: impl FnOnce(&Layer) -> T) -> T {
        read(&self.lock())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Layer> {
        self.layer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn layer(&mut self) -> &mut Layer {
        self.layer.get_mut().unwrap_or_else(PoisonError::into_inner)
    }

    fn pending(&self) -> &Pending {
        self.rest.pending.as_ref().expect("no decision pending")
    }

    /// The decision to make now (after `to_move` returned a seat).
    pub fn decision(&self) -> &Decision {
        &self.pending().decision
    }

    /// What `floor::judge` makes of the pending decision, whatever the seat's
    /// mode (puzzles' `open:` goals, `check floors`).
    pub fn verdict(&self) -> mtg_ai::floor::Verdict {
        self.verdict_noting(&mut Trouble::default())
    }

    /// The same, and what went wrong while judging.
    pub fn verdict_noting(&self, trouble: &mut Trouble) -> mtg_ai::floor::Verdict {
        let (layer, p) = (self.lock().clone(), self.pending());
        judge(&layer, &self.rest, &p.decision, p.steps.len(), trouble)
    }

    /// The pending decision made once more from nothing but the engine: options,
    /// view, the declaration's steps so far, ids and scores, and in mode FLOOR the
    /// floor's verdict. In the game itself it must equal [`AkyGame::decision`]; in a world
    /// from [`Game::determinize`], whose pending decision is a copy, it shows
    /// whether that world really looks the same to the seat (`check leaks`).
    pub fn reread(&self) -> Decision {
        let (layer, p) = (self.lock().clone(), self.pending());
        let mut d = read(&layer, &self.rest, p.decision.mode, p.seat, &p.steps, &mut None).expect("the same question has the same steps");
        if d.mode == combat::FLOOR && d.live() >= 2 {
            let v = judge(&layer, &self.rest, &d, p.steps.len(), &mut Trouble::default());
            d.judged(&v);
        }
        d
    }

    /// Goes on to the next decision with two or more options left:
    ///
    /// 1. `Layer::settle`; limits (`caps`); the end of the game.
    /// 2. The decision ([`read`]). An attack or block in which no creature has two
    ///    options is declared by `Layer::declare_nothing`.
    /// 3. In mode FLOOR [`AkyGame::floor_check`]; if one option is left it is taken
    ///    at once, counted as a decision, and the loop goes on.
    fn advance(&mut self) -> Option<u8> {
        loop {
            if self.rest.over {
                return None;
            }
            if let Some(p) = &self.rest.pending {
                if p.decision.live() >= 2 {
                    return Some(p.seat);
                }
                match p.decision.ids.iter().position(|&id| id != u16::MAX) {
                    Some(i) => self.take(i),
                    // Every option was refused.
                    None => self.stop("rejected", serde_json::json!({})),
                }
                continue;
            }
            if self.rest.steps >= caps::DECISIONS {
                self.stop("decision_cap", serde_json::json!({}));
                return None;
            }
            let t = self.now();
            let status = self.layer().settle(caps::STEPS);
            self.clocked(|c| c.settle += since(t));
            let layer = self.layer.get_mut().unwrap_or_else(PoisonError::into_inner);
            // Forced answers are decisions too, as on phase.
            self.rest.steps += std::mem::take(&mut layer.counts.forced) as usize;
            let state = eng::shown(&layer.engine);
            self.rest.turn = state.turn_number;
            self.rest.life = [0, 1].map(|p| state.players[p].life);
            let objects = state.objects.len();
            let seat = match status {
                Status::Ask(seat) => seat,
                Status::TooMany => {
                    self.stop("object_cap", serde_json::json!({"objects": objects, "limit": caps::objects(), "tokens_cut": true}));
                    return None;
                }
                Status::TooLong => {
                    self.stop("step_cap", serde_json::json!({"limit": caps::STEPS}));
                    return None;
                }
                Status::Over(winner) => {
                    self.rest.winner = winner;
                    self.rest.over = true;
                    self.closing_notes();
                    return None;
                }
            };
            if objects > caps::objects() {
                self.stop("object_cap", serde_json::json!({"objects": objects, "limit": caps::objects()}));
                return None;
            }
            let mode = self.rest.modes[seat as usize];
            let mut clock = self.rest.clock;
            let decision = read(layer, &self.rest, mode, seat, &[], &mut clock);
            self.rest.clock = clock;
            match decision {
                Some(decision) => {
                    self.rest.count_unnamed(&decision);
                    if decision.step.as_ref().is_some_and(|d| d.is_block()) {
                        self.rest.tally[seat as usize].block_choices += 1;
                    }
                    self.rest.pending = Some(Pending { decision, seat, steps: Vec::new() });
                    self.floor_check();
                }
                None => {
                    let t = clock.is_some().then(Instant::now);
                    let declared = layer.declare_nothing();
                    self.clocked(|c| c.take += since(t));
                    if let Err(why) = declared {
                        self.stop("rejected", serde_json::json!({"text": why}));
                    }
                }
            }
        }
    }

    /// `PlayGame::floor_check`: with two or more options, judge, and put the verdict
    /// on the decision ([`Decision::judged`]); count.
    fn floor_check(&mut self) {
        let Some(mut p) = self.rest.pending.take() else { return };
        if p.decision.mode == combat::FLOOR && p.decision.live() >= 2 {
            let layer = self.layer.get_mut().unwrap_or_else(PoisonError::into_inner);
            let mut trouble = std::mem::take(&mut self.rest.trouble);
            let t = self.rest.clock.is_some().then(Instant::now);
            let v = judge(layer, &self.rest, &p.decision, p.steps.len(), &mut trouble);
            if let Some(c) = &mut self.rest.clock {
                (c.floor, c.judged) = (c.floor + since(t), c.judged + 1);
            }
            self.rest.trouble = trouble;
            let j = p.decision.judged(&v);
            let c = &mut self.rest.floor[p.seat as usize];
            c.judged += 1;
            c.open += u32::from(j.open);
            j.forced.iter().for_each(|&w| *c.forced.entry(w).or_default() += 1);
            j.struck.iter().for_each(|&w| *c.struck.entry(w).or_default() += 1);
        }
        self.rest.pending = Some(p);
    }

    /// Takes option `i`: the next creature of a declaration, the finished
    /// declaration (`Layer::declare`), or a move (`Layer::take`). A move the engine
    /// refuses (never expected) is taken off the decision, which stays open.
    fn take(&mut self, i: usize) {
        let t = self.now();
        let mut p = self.rest.pending.take().expect("no decision pending");
        let layer = self.layer.get_mut().unwrap_or_else(PoisonError::into_inner);
        let tally = &mut self.rest.tally[p.seat as usize];
        let done = if let Some(mut d) = p.decision.step.clone() {
            if d.choose(i) {
                p.steps.push(i);
                p.decision.step_to(d);
                self.rest.count_unnamed(&p.decision);
                self.rest.pending = Some(p);
                self.clocked(|c| c.ids += since(t));
                return self.floor_check();
            }
            let (attacks, blocks) = steps::finished(&d);
            layer.declare(&attacks, &blocks).map(|mv| tally.no_blocks += u32::from(matches!(mv, Move::Block(b) if b.is_empty())))
        } else {
            let opt = layer.options()[i].clone();
            layer.take(&opt.mv).map(|()| count_cast(&p.decision.view, &opt.act, tally))
        };
        self.clocked(|c| c.take += since(t));
        if let Err(why) = done {
            let r = &mut self.rest;
            let name = crate::words::option(&p.decision, i);
            r.notes.push(note("refused", r, serde_json::json!({"waiting": p.decision.view.ask.waiting.name(), "option": name, "text": why})));
            (r.refused, r.last_refused) = (r.refused + 1, true);
            p.decision.ids[i] = u16::MAX;
            r.pending = Some(p);
            return;
        }
        self.rest.steps += 1;
    }

    /// Notes at the end of every game, one per kind of trouble met: "unforeseen"
    /// (`eng::unforeseen`), "unknown_question" (`Counts::unknown`), "floor"
    /// (`Trouble`), "undealt" (worlds `determinize` couldn't deal), "unnamed" (options
    /// for which there was no place). None in a clean game. What happens in clean
    /// games too (repaired declarations, creature types left out) is in `stats` instead.
    fn closing_notes(&mut self) {
        let undealt = std::mem::take(&mut self.undealt.get_mut().unwrap_or_else(PoisonError::into_inner).seen);
        let layer = self.layer.get_mut().unwrap_or_else(PoisonError::into_inner);
        let u = eng::unforeseen(&layer.engine);
        let r = &mut self.rest;
        let mut found = Vec::new();
        if *u != eng::Unforeseen::default() {
            found.push(("unforeseen", serde_json::json!({"questions": u.questions, "last": format!("{:?}", u.last), "bad_answers": u.bad_answers,
                "misfits": u.misfits, "undone_casts": u.undone_casts, "last_undone": format!("{:?}", u.last_undone)})));
        }
        for (kind, seen) in [("unknown_question", &layer.counts.unknown), ("floor", &r.trouble.seen), ("undealt", &undealt)] {
            if !seen.is_empty() {
                found.push((kind, serde_json::json!({ "seen": seen })));
            }
        }
        if !r.unnamed.is_empty() {
            found.push(("unnamed", serde_json::json!({"options": r.unnamed})));
        }
        for (kind, more) in found {
            let line = note(kind, r, more);
            r.notes.push(line);
        }
    }

    /// Stops the game, which the rules haven't ended: a draw. It leaves one note
    /// whose kind is `why`, with `more` in it, then the closing notes.
    fn stop(&mut self, why: &'static str, more: serde_json::Value) {
        let r = &mut self.rest;
        if r.over {
            return;
        }
        let line = note(why, r, more);
        r.notes.push(line);
        (r.over, r.end, r.pending) = (true, why, None);
        self.closing_notes();
    }

    /// Runs `f`; a panic in it stops the game with a note, `end` "panic". Every
    /// call that touches the engine and comes from the runner goes through here.
    fn guarded<T>(&mut self, what: &str, f: impl FnOnce(&mut Self) -> T) -> Option<T> {
        let waiting = self.rest.pending.as_ref().map(|p| p.decision.view.ask.waiting.name());
        match catch_unwind(AssertUnwindSafe(|| f(self))) {
            Ok(x) => Some(x),
            Err(e) => {
                let text = crate::floor::panic_text(&*e);
                self.rest.pending = None;
                self.stop("panic", serde_json::json!({"in": what, "waiting": waiting, "text": text}));
                None
            }
        }
    }
}

/// A note: one JSON line that says where in which game.
fn note(kind: &str, r: &Rest, more: serde_json::Value) -> String {
    let mut line = serde_json::json!({"kind": kind, "seed": r.seed, "decisions": r.steps, "turn": r.turn});
    if let (Some(line), serde_json::Value::Object(more)) = (line.as_object_mut(), more) {
        line.extend(more);
    }
    line.to_string()
}

/// The decision at the layer's open question, `taken` steps into a declaration.
/// None: an attack or block in which no creature has two options.
fn read(layer: &Layer, r: &Rest, mode: u8, seat: u8, taken: &[usize], clock: &mut Option<Clock>) -> Option<Decision> {
    let t = clock.is_some().then(Instant::now);
    let view: Arc<View> = Arc::new(from_aky::view(layer, &r.decks[seat as usize]));
    if let Some(c) = clock {
        (c.view, c.views) = (c.view + since(t), c.views + 1);
    }
    let t = clock.is_some().then(Instant::now);
    let mut step = None;
    if view.declare.is_some() {
        let mut d = steps::start(&view)?;
        for &i in taken {
            assert!(d.choose(i), "the declaration ended after fewer steps");
        }
        step = Some(d);
    }
    let decision = Decision::new(view, mode, step);
    if let Some(c) = clock {
        c.ids += since(t);
    }
    Some(decision)
}

/// The floor's verdict on a decision `taken` steps into a declaration. Everything
/// random in it comes from the seed of the game, the number of the decision and
/// that of the step.
fn judge(layer: &Layer, r: &Rest, d: &Decision, taken: usize, trouble: &mut Trouble) -> mtg_ai::floor::Verdict {
    let seed = mix(mix(r.seed ^ mix(r.steps as u64)) ^ taken as u64);
    crate::floor::judge(&Scene { view: &d.view, step: d.step.as_ref(), layer, seed }, trouble)
}

impl Game for AkyGame {
    fn entities() -> Option<Arc<Entities>> {
        Decision::entities()
    }

    fn spec() -> Spec {
        Decision::spec()
    }

    /// See `mtg/built_from.rs`: the run tools refuse a program without it.
    fn built_from() -> Option<serde_json::Value> {
        Some(mtg_ai::built::json(env!("MTG_BUILT_FROM")))
    }

    /// Deal `deal`: decks a and b as `PlayGame::new` pairs them.
    fn new(_n: u8, deal: u64) -> Self {
        let decks = decks();
        assert!(decks.len() >= 2, "the play layer needs decks: set MTG_HUMAN_DECKS or MTG_EVENTS");
        let n = decks.len() as u64;
        let a = deal % n;
        let b = (a + 1 + (deal / n) % (n - 1)) % n;
        AkyGame::with_decks([&decks[a as usize], &decks[b as usize]], deal).unwrap_or_else(|names| panic!("cards the engine doesn't have: {names:?}"))
    }

    fn n_players(&self) -> u8 {
        2
    }

    fn set_mode(&mut self, seat: u8, mode: u8) {
        if let Some(why) = mode_error(mode) {
            // Told once, by whichever thread meets it first, and the program ends.
            static TOLD: std::sync::Once = std::sync::Once::new();
            TOLD.call_once(|| {
                eprintln!("aky-play: {why}");
                std::process::exit(2)
            });
        }
        self.rest.modes[seat as usize] = mode;
    }

    fn to_move(&mut self) -> Option<u8> {
        self.guarded("to_move", AkyGame::advance).flatten()
    }

    fn mover(&self) -> Option<u8> {
        self.rest.pending.as_ref().map(|p| p.seat)
    }

    /// A panic stops the game, as in `to_move`: then nothing is pending and the next
    /// `to_move` says None. In a world that couldn't be dealt (`determinize`) it does
    /// nothing: the search plays its move there without looking.
    fn apply(&mut self, action: u16) {
        self.rest.last_refused = false;
        if self.rest.end == NO_WORLD {
            return;
        }
        let i = self.decision().index_of(action).expect("illegal action id");
        self.guarded("apply", |g| g.take(i));
    }

    fn legal(&self, out: &mut Vec<u16>) {
        self.decision().legal(out)
    }

    /// True if the engine refused the last move: the option is struck and the
    /// seat asked again. Never expected here; counted in `refused` and noted.
    fn last_refused(&self) -> bool {
        self.rest.last_refused
    }

    fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.rest.notes)
    }

    fn encode(&self, obs: &mut [u8]) {
        self.decision().encode(obs)
    }

    fn encode_hidden(&self, out: &mut [u8]) {
        self.decision().encode_hidden(out)
    }

    fn encode_sparse(&self, out: &mut Vec<u32>) {
        self.decision().encode_sparse(out)
    }

    fn encode_hidden_sparse(&self, out: &mut Vec<u32>) {
        self.decision().encode_hidden_sparse(out)
    }

    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        self.decision().action_features(legal, out)
    }

    fn baseline(&self, out: &mut [f32]) {
        out.fill(0.0)
    }

    fn decision_kind(&self) -> u8 {
        self.decision().kind()
    }

    fn scores(&self) -> Vec<f32> {
        match self.rest.winner {
            Some(0) => vec![1.0, -1.0],
            Some(1) => vec![-1.0, 1.0],
            _ => vec![0.0, 0.0],
        }
    }

    fn aux(&self, _seat: u8, _out: &mut [f32]) {}

    /// A copy in which all that is hidden from `observer` is dealt anew
    /// (`Layer::deal`). The pending decision is copied as it stands, with the
    /// floor's verdict and the part of a declaration already made: judging again would
    /// cost as much as the game itself, and the observer sees and may do exactly the
    /// same (`reread` and `check leaks` show it). Only `view.opp_hand` is read anew.
    /// Notes start empty; counts go on.
    ///
    /// A world that can't be dealt with `DEALS` seeds is never replaced by the true
    /// one: the copy is a game stopped as a draw, `end` "no_world", and the reasons
    /// are counted here and noted at the end of this game ("undealt").
    ///
    /// Panics if it isn't `observer`'s decision (the search never asks then).
    /// MTG_GUESS_DECKS (dealing from a guessed deck) isn't supported: the program
    /// refuses to start with it.
    fn determinize(&self, observer: u8, rng: &mut SmallRng) -> Self {
        use rand08::Rng as _;
        assert_eq!(self.mover(), Some(observer), "worlds are dealt for the seat that decides");
        let layer = self.lock().clone();
        let mut rest = Rest { notes: Vec::new(), trouble: Trouble::default(), ..self.rest.clone() };
        for _ in 0..DEALS {
            let seed = rng.gen();
            let why = match catch_unwind(AssertUnwindSafe(|| layer.deal(observer, seed))) {
                Ok(Ok(world)) => {
                    let p = rest.pending.as_mut().expect("asserted above");
                    let mut view = View::clone(&p.decision.view);
                    view.opp_hand = from_aky::opp_hand(&world, observer);
                    p.decision.view = Arc::new(view);
                    return AkyGame { layer: Mutex::new(world), rest, undealt: Mutex::default() };
                }
                Ok(Err(why)) => why,
                Err(e) => format!("panic: {}", crate::floor::panic_text(&*e)),
            };
            self.undealt.lock().unwrap_or_else(PoisonError::into_inner).add(why);
        }
        (rest.over, rest.end, rest.pending) = (true, NO_WORLD, None);
        AkyGame { layer: Mutex::new(layer), rest, undealt: Mutex::default() }
    }

    /// Words for people: "cast Shock", "Bear blocks Elf" (as mtg-play's).
    fn action_name(&self, action: u16) -> String {
        let d = self.decision();
        d.index_of(action).map_or_else(|| format!("#{action}"), |i| crate::words::option(d, i))
    }

    fn phase(&self) -> u32 {
        self.rest.turn
    }

    /// `PlayGame::stats`' fields with the same meaning, and a few of our own.
    fn stats(&self) -> Option<serde_json::Value> {
        let r = &self.rest;
        let end = if !r.end.is_empty() { r.end } else if r.over { "game_over" } else { "unknown" };
        let (mulligans, counts) = {
            let layer = self.lock();
            (layer.memory.mulligans, layer.counts.clone())
        };
        let tally = |f: fn(&Tally) -> u32| r.tally.each_ref().map(f);
        Some(serde_json::json!({
            "engine": ENGINE,
            "turns": r.turn,
            "first": r.first,
            "winner": r.winner,
            "end": end,
            "colors": r.colors.map(mtg_ai::ctx::color_letters),
            "mulligans": mulligans,
            "life": r.life,
            "refused": r.refused,
            "decisions": r.steps,
            "attackers": counts.attackers,
            "blockers": counts.blockers,
            "block_choices": tally(|t| t.block_choices),
            "no_blocks": tally(|t| t.no_blocks),
            "instant_own": tally(|t| t.instant_own),
            "instant_opp": tally(|t| t.instant_opp),
            "instant_response": tally(|t| t.instant_response),
            "flash_own": tally(|t| t.flash_own),
            "flash_opp": tally(|t| t.flash_opp),
            // Not on phase: declarations the rules changed, options left out for want of
            // places, steps of the engine.
            "repaired": counts.repaired,
            "cut": counts.cut,
            "engine_steps": counts.steps,
            "floor": r.floor.iter().map(|f| serde_json::json!({"judged": f.judged, "open": f.open, "forced": f.forced, "struck": f.struck})).collect::<Vec<_>>(),
        }))
    }

    fn bot(name: &str) -> Option<BotFn<Self>> {
        match name {
            "heuristic" | "floor" => Some(heuristic_bot),
            "floor_random" => Some(random_bot),
            _ => None,
        }
    }

    /// Every bot is asked one creature at a time; "random" too.
    fn bot_mode(name: &str) -> u8 {
        match name {
            "floor" | "floor_random" => combat::FLOOR,
            _ => combat::STEPS,
        }
    }
}

/// The engine's name in statistics.
pub const ENGINE: &str = "antikythera";

/// Uniformly at random among the options the floor leaves.
fn random_bot(_g: &AkyGame, legal: &[u16], rng: &mut SmallRng) -> usize {
    use rand08::Rng as _;
    rng.gen_range(0..legal.len())
}

/// The highest heuristic score, the earliest on ties. In mode FLOOR it follows
/// the facts but not the advice, as in `mtg-play`.
fn heuristic_bot(g: &AkyGame, legal: &[u16], _rng: &mut SmallRng) -> usize {
    let d = g.decision();
    let score = |k: usize| d.index_of(legal[k]).map_or(f32::MIN, |i| d.heuristic[i]);
    (0..legal.len()).max_by(|&a, &b| score(a).total_cmp(&score(b)).then(b.cmp(&a))).unwrap_or(0)
}

/// When an instant or a flash creature is cast (`CastTiming::of`): which counter
/// of the caster's `Tally` it adds to.
fn count_cast(view: &crate::view::View, act: &Act, tally: &mut Tally) {
    let Act::Cast(id) = act else { return };
    let Some(o) = view.obj(*id).filter(|o| o.is_quick()) else { return };
    // Flash counts only for creatures; an instant always does.
    let (flash, instant) = (o.is_creature() && o.keys.has(crate::view::Keys::FLASH), o.is(crate::view::Types::INSTANT));
    let slot = match (flash, instant, view.my_turn(), view.stack.is_empty()) {
        (false, false, ..) => return,
        (true, _, true, _) => &mut tally.flash_own,
        (true, _, false, _) => &mut tally.flash_opp,
        (_, _, _, false) => &mut tally.instant_response,
        (_, _, true, true) => &mut tally.instant_own,
        (_, _, false, true) => &mut tally.instant_opp,
    };
    *slot += 1;
}

/// Colours of a deck (`stats`).
fn colors(deck: &[String]) -> u8 {
    let model = &ctx().model;
    deck.iter().fold(0, |m, c| m | model.colors(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_of_phase_are_refused_in_words() {
        assert_eq!(mode_error(combat::STEPS), None);
        assert_eq!(mode_error(combat::FLOOR), None);
        for m in [combat::LISTED, combat::PLANNED, combat::PHASE, 9] {
            assert!(mode_error(m).expect("refused").contains("mtg-play"));
        }
        for bot in ["heuristic", "floor", "floor_random", "random"] {
            assert_eq!(mode_error(AkyGame::bot_mode(bot)), None, "{bot}");
        }
    }

    /// A game at an ordinary question of the real engine; `advance` isn't needed.
    fn game() -> AkyGame {
        let layer = Layer::new(eng::tests::bare());
        let rest = Rest {
            decks: Default::default(), colors: [0; 2], seed: 7, first: 0, modes: [combat::STEPS; 2], pending: None, steps: 3, over: false, winner: None, end: "",
            turn: 5, life: [20; 2], tally: Default::default(), floor: Default::default(), trouble: Trouble::default(), notes: vec![], last_refused: false, refused: 0, unnamed: BTreeMap::new(), clock: None,
        };
        AkyGame { layer: Mutex::new(layer), rest, undealt: Mutex::default() }
    }

    /// Whatever panics, wherever: the game is a draw, says so once, and can
    /// still be asked for its results; also when the panic left the lock poisoned.
    #[test]
    fn a_panic_stops_the_game_and_no_more() {
        let mut g = game();
        let poisoned = catch_unwind(AssertUnwindSafe(|| {
            let _lock = g.layer.lock().expect("whole");
            panic!("while locked")
        }));
        assert!(poisoned.is_err() && g.layer.is_poisoned());
        assert_eq!(g.guarded("apply", |_| -> u8 { panic!("the engine fell over") }), None);
        assert_eq!((g.to_move(), g.scores(), g.rest.end), (None, vec![0.0, 0.0], "panic"));
        let notes = g.take_notes();
        assert_eq!(notes.len(), 1, "{notes:?}");
        let note: serde_json::Value = serde_json::from_str(&notes[0]).expect("JSON");
        assert_eq!((&note["kind"], &note["in"], &note["text"], &note["seed"]), (&"panic".into(), &"apply".into(), &"the engine fell over".into(), &7.into()));
        assert_eq!(g.stats().expect("statistics")["end"], "panic");
        let _ = g.clone();
    }

    #[test]
    fn a_stopped_game_leaves_one_note_of_its_kind() {
        let mut g = game();
        g.undealt.lock().expect("whole").add("deal: no world");
        g.stop("step_cap", serde_json::json!({"limit": 5}));
        g.stop("stuck", serde_json::json!({}));
        let kinds: Vec<String> = g.take_notes().iter().map(|n| serde_json::from_str::<serde_json::Value>(n).expect("JSON")["kind"].as_str().expect("a kind").into()).collect();
        assert_eq!(kinds, ["step_cap", "undealt"]);
        assert_eq!(g.stats().expect("statistics")["end"], "step_cap");
    }

    /// An option the engine doesn't take (none ever should be) is noted and taken off, and
    /// the seat asked again; when all are gone the game is a draw.
    #[test]
    #[ignore = "needs MTG_FORMAT and the card data"]
    fn a_refused_option_is_struck_and_noted() {
        let side = |v: serde_json::Value| serde_json::from_value(v).expect("a side");
        let me = side(serde_json::json!({"battlefield": ["Mountain"], "hand": ["Shock", "Shock", "Shock", "Shock"]}));
        let opp = side(serde_json::json!({"battlefield": ["Forest"], "hand": []}));
        let p = crate::support::Position::new(me, opp, Vec::new());
        let decks = [p.names(0), p.names(1)];
        let mut g = AkyGame::from_layer(p.to_aky(None).expect("a question"), [&decks[0], &decks[1]], 1);
        assert_eq!((g.to_move(), g.decision().len()), (Some(0), 5));
        // Behind the game's back the engine goes on to a question with two options, so that
        // what it listed last (to pass) and before that (a cast) is nothing any more.
        let numbers: Vec<u32> = g.layer().options().iter().map(|o| if let Move::Engine(k) = o.mv { k } else { panic!("one way to cast") }).collect();
        g.layer().engine.step(numbers[1]).expect("an offered option");
        let mut legal: Vec<(u32, u16)> = numbers.iter().zip(&g.decision().ids).map(|(k, id)| (*k, *id)).collect();
        legal.sort_unstable();
        let last = legal[4].1;
        g.apply(last);
        assert!(g.last_refused(), "{numbers:?}");
        assert!(g.to_move() == Some(0) && g.decision().index_of(last).is_none());
        let again = g.clone();
        assert!(again.last_refused() && again.decision().index_of(last).is_none(), "a copy knows it too");
        assert_eq!((g.stats().expect("statistics")["refused"].clone(), g.rest.steps), (1.into(), 0));
        g.apply(legal[3].1);
        let kinds: Vec<serde_json::Value> = g.take_notes().iter().map(|n| serde_json::from_str::<serde_json::Value>(n).expect("JSON")).collect();
        assert!(kinds.len() == 2 && kinds.iter().all(|n| n["kind"] == "refused" && n["waiting"] == "Priority") && kinds[0]["option"] == "PassPriority" && kinds[1]["option"] == "CastSpell: Shock, type=Auto", "{kinds:?}");
        let all = &mut g.rest.pending.as_mut().expect("still asked").decision.ids;
        all.fill(u16::MAX);
        assert_eq!((g.to_move(), g.rest.end, g.scores()), (None, "rejected", vec![0.0, 0.0]));
    }

    #[test]
    fn a_game_can_go_between_threads() {
        fn shared<T: Send + Sync + 'static>() {}
        shared::<AkyGame>();
    }
}

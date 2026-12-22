//! One game of Magic on Antikythera as a selfplay game: the counterpart of
//! `mtg_ai::play::PlayGame`, with the same `Spec` (but for `rules_version`),
//! deals, statistics and bots.
//!
//! The engine is behind a lock because `Game` asks for `Sync` and the engine
//! keeps caches in cells. `&self` calls read the [`Decision`], which is plain data;
//! only `determinize` takes the lock.

#![allow(dead_code)] // W4: take this out when the bodies are there

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

use mtg_ai::combat;
use mtg_ai::ctx::ctx;
use mtg_ai::encoder::Encoder;
use rand08::rngs::SmallRng;
use selfplay::game::{BotFn, Entities, Game, Spec};

use crate::act::Act;
use crate::encode::Decision;
use crate::floor::Trouble;
use crate::layer::{Layer, Opt};
use crate::names::Name;

/// Limits of a game, all counts, so that a game goes the same on every computer.
/// A game that meets one is a draw and leaves a note of kind "time_cap", which
/// is what the tools count (`model_tests.cut_off`), with the limit as "limit".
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
    /// The moves of the options; empty at a step of an attack or block.
    opts: Vec<Opt>,
    seat: u8,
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
/// `block_choices` are declarations with more than one possible answer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub attackers: u32,
    pub blockers: u32,
    pub block_choices: u32,
    pub no_blocks: u32,
    pub instant_own: u32,
    pub instant_opp: u32,
    pub instant_response: u32,
    pub flash_own: u32,
    pub flash_opp: u32,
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
    /// Decisions so far, forced ones too.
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
}

pub struct AkyGame {
    layer: Mutex<Layer>,
    rest: Rest,
}

impl Clone for AkyGame {
    fn clone(&self) -> AkyGame {
        AkyGame { layer: Mutex::new(self.lock().clone()), rest: self.rest.clone() }
    }
}

/// The decks of this process: `ctx().decks` without those that name a card the
/// engine doesn't have. The first use says on stderr how many were left out and
/// the names, so a deal is the same pair as in `mtg-play` exactly when the
/// deck file has none of those; comparisons of the two programs must use such a file
/// (`aky-play decks FILE OUT` writes one).
pub fn decks() -> &'static [Vec<String>] {
    todo!("W4")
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
        let _ = (decks, seed);
        todo!("W4")
    }

    /// A game from a position (puzzles, tests); decks for the library count.
    pub fn from_layer(layer: Layer, decks: [&[String]; 2], seed: u64) -> AkyGame {
        let _ = (layer, decks, seed);
        todo!("W4")
    }

    /// Reads the engine (puzzles' goals, notes).
    pub fn with_layer<T>(&self, read: impl FnOnce(&Layer) -> T) -> T {
        read(&self.lock())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Layer> {
        self.layer.lock().expect("a game whose engine panicked is stopped, not used again")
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
        todo!("W4")
    }

    /// Goes on to the next decision with two or more options left:
    ///
    /// 1. `Layer::settle`; limits (`caps`); the end of the game.
    /// 2. `Layer::options`, `from_aky::view`, `Decision::new` with
    ///    `steps::start` at an attack or block.
    /// 3. In mode FLOOR [`AkyGame::floor_check`]; if one option is left it is taken
    ///    at once, counted as a decision, and the loop goes on.
    ///
    /// Runs in `catch_unwind`: a panic ends the game as a draw, `end` "panic", with
    /// a note {"kind":"panic", "seed", "decisions", "turn", "waiting", "text"}.
    fn advance(&mut self) -> Option<u8> {
        todo!("W4")
    }

    /// `PlayGame::floor_check`: with two or more options, judge; write the advice;
    /// leave only the forced option, or take the struck ones off unless none is left;
    /// count. The seed of the scene: `mix(seed ^ mix(steps))`, with the number of
    /// the step inside a declaration mixed in.
    fn floor_check(&mut self) {
        todo!("W4")
    }

    /// Takes option `i`: the next creature of a declaration, the finished
    /// declaration (`Layer::declare`), or a move (`Layer::take`). `rest.steps`
    /// counts finished declarations and moves, as phase's does. Keeps `tally`.
    fn take(&mut self, i: usize) {
        let _ = i;
        todo!("W4")
    }

    /// Notes at the end of a game, one per kind of trouble met: "unforeseen"
    /// (`eng::unforeseen`), "unknown_question" (`Counts::unknown`), "repaired",
    /// "unnamed" (options without an action id), "floor" (`Trouble`). None in a
    /// clean game.
    fn closing_notes(&mut self) {
        todo!("W4")
    }

    /// Ends the game as a draw unless the rules have ended it.
    fn stop(&mut self, why: &'static str) {
        self.rest.over = true;
        self.rest.pending = None;
        if self.rest.end.is_empty() {
            self.rest.end = why;
        }
    }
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
        if let Some(p) = &self.rest.pending {
            return Some(p.seat);
        }
        if self.rest.over {
            return None;
        }
        match catch_unwind(AssertUnwindSafe(|| self.advance())) {
            Ok(seat) => seat,
            Err(e) => {
                let text = crate::floor::panic_text(&*e);
                let note = serde_json::json!({"kind": "panic", "seed": self.rest.seed, "decisions": self.rest.steps, "turn": self.rest.turn, "text": text});
                self.rest.notes.push(note.to_string());
                self.stop("panic");
                None
            }
        }
    }

    fn mover(&self) -> Option<u8> {
        self.rest.pending.as_ref().map(|p| p.seat)
    }

    /// As `to_move`, a panic stops the game. Only the runner's `to_move` goes on
    /// to the next question, but steps of one declaration follow at once.
    fn apply(&mut self, action: u16) {
        self.rest.last_refused = false;
        let i = self.decision().index_of(action).expect("illegal action id");
        self.take(i);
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
    /// (`Layer::deal`). The pending decision is copied as it
    /// stands, with the floor's verdict and the part of a declaration already
    /// made: the observer sees and may do exactly the same (`check leaks`). Only
    /// `view.opp_hand` is read anew. Notes start empty; counts go on.
    ///
    /// Panics with the reason if the world can't be dealt, or if it isn't
    /// `observer`'s decision (the search never asks then). MTG_GUESS_DECKS (dealing
    /// from a guessed deck) isn't supported: the program refuses to start with it.
    fn determinize(&self, observer: u8, rng: &mut SmallRng) -> Self {
        let _ = (observer, rng);
        todo!("W4")
    }

    /// Words for people: "cast Shock", "Bear blocks Elf" (as mtg-play's).
    fn action_name(&self, action: u16) -> String {
        let _ = action;
        todo!("W4")
    }

    fn phase(&self) -> u32 {
        self.rest.turn
    }

    /// `PlayGame::stats`' fields with the same meaning, and "engine".
    fn stats(&self) -> Option<serde_json::Value> {
        let r = &self.rest;
        let end = if !r.end.is_empty() { r.end } else if r.over { "game_over" } else { "unknown" };
        let tally = |f: fn(&Tally) -> u32| r.tally.each_ref().map(f);
        Some(serde_json::json!({
            "engine": ENGINE,
            "turns": r.turn,
            "first": r.first,
            "winner": r.winner,
            "end": end,
            "colors": r.colors.map(mtg_ai::ctx::color_letters),
            "mulligans": self.lock().memory.mulligans,
            "life": r.life,
            "refused": r.refused,
            "decisions": r.steps,
            "attackers": tally(|t| t.attackers),
            "blockers": tally(|t| t.blockers),
            "block_choices": tally(|t| t.block_choices),
            "no_blocks": tally(|t| t.no_blocks),
            "instant_own": tally(|t| t.instant_own),
            "instant_opp": tally(|t| t.instant_opp),
            "instant_response": tally(|t| t.instant_response),
            "flash_own": tally(|t| t.flash_own),
            "flash_opp": tally(|t| t.flash_opp),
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

/// The engine's name in statistics, and in what `aky-play engine` prints.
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

    #[test]
    fn a_game_can_go_between_threads() {
        fn shared<T: Send + Sync + 'static>() {}
        shared::<AkyGame>();
    }
}

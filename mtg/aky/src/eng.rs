//! The one door to our patches of Antikythera (reading notes, `patches.md`).
//! Every module calls the engine's patched parts through here, so that a change
//! of the patches is a change of this file alone. Calls that exist in the
//! unpatched engine (`Engine::step`, `current`, `GameState`'s fields) are used
//! directly.
//!
//! A function whose patch isn't in the checkout yet ends in [`missing`], which
//! names the patch. Nothing falls back to something else in its place.

use std::sync::Arc;

use antikythera_core::card::CardPool;
use antikythera_core::decision::{DecisionKind, StepResult};
use antikythera_core::engine::{Engine, GameConfig, Setup};
use antikythera_core::ids::{ObjId, PlayerId};
use antikythera_core::state::{GameState, Target};

fn missing(patch: &str) -> ! {
    unimplemented!("this checkout of Antikythera has no {patch} yet (notes/patches.md)")
}

/// A card's number for the whole game (patches.md 2).
pub type Serial = u32;

/// Options of an engine as this crate always starts them: `starter` takes the
/// first turn; the state at a question in the middle of an action is kept
/// (`keep_shown`); attacks, blocks and damage aren't listed (`lazy_combat`).
/// `config.logging` must be false.
pub fn start(pool: Arc<CardPool>, config: &GameConfig, starter: PlayerId) -> Engine {
    let _ = (pool, config, starter);
    missing("EngineOptions")
}

/// The same from a position; `setup.active_player` starts.
pub fn start_from(pool: Arc<CardPool>, setup: &Setup) -> Engine {
    let _ = (pool, setup);
    missing("EngineOptions")
}

/// What the players see now: read everything from this, never step from it.
/// At a question raised while something resolves, that something is still the
/// last entry of `stack` here (phase has taken it off: `from_aky` leaves it out).
pub fn shown(engine: &Engine) -> &GameState {
    if !engine.mid_decision() {
        return engine.state();
    }
    missing("shown_state")
}

/// A copy to search in: no `shown` state, and none made later.
pub fn look_ahead(engine: &Engine) -> Engine {
    let _ = engine;
    missing("look_ahead")
}

/// The number of a live object, or of one that left this turn.
pub fn serial(state: &GameState, id: ObjId) -> Option<Serial> {
    let _ = (state, id);
    missing("serials")
}

/// The card's object now, whatever zone it is in.
pub fn by_serial(state: &GameState, serial: Serial) -> Option<ObjId> {
    let _ = (state, serial);
    missing("serials")
}

/// A copy in which everything hidden from `viewer`, who has to decide, is dealt
/// anew from `seed`; a look-ahead engine unless `keep_shown`. It asks the same
/// question, and option k means the same as option k of `engine`. `Err`: no
/// dealt world leads to this question (reported by the caller, never skipped).
pub fn deal(engine: &Engine, viewer: PlayerId, seed: u64, keep_shown: bool) -> Result<Engine, String> {
    let _ = (engine, viewer, seed, keep_shown);
    missing("deal")
}

/// Why a creature can't attack; `rule` is `Obj::pinned`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bars {
    pub tapped: bool,
    pub sick: bool,
    pub defender: bool,
    pub rule: bool,
    pub nothing_to_attack: bool,
}

pub fn attack_bars(state: &GameState, id: ObjId) -> Bars {
    let _ = (state, id);
    missing("attack_bars")
}

/// Everything counted: untapped, not sick, the rules, something to attack.
pub fn can_attack(state: &GameState, id: ObjId) -> bool {
    let _ = (state, id);
    missing("can_attack_now")
}

/// The player first, then planeswalkers, then battles.
pub fn attack_targets(state: &GameState, id: ObjId) -> Vec<Target> {
    let _ = (state, id);
    missing("attack_targets")
}

/// By the rules of the pair and the blocker's own; tapping ignored.
pub fn can_block_pair(state: &GameState, blocker: ObjId, attacker: ObjId) -> bool {
    let _ = (state, blocker, attacker);
    missing("can_block_pair")
}

/// Untapped, and no rule of its own against blocking.
pub fn can_block(state: &GameState, id: ObjId) -> bool {
    let _ = (state, id);
    missing("can_block_now")
}

pub fn min_blockers(state: &GameState, attacker: ObjId) -> usize {
    let _ = (state, attacker);
    missing("min_blockers")
}

/// How many attackers it may block at once.
pub fn block_capacity(state: &GameState, blocker: ObjId) -> usize {
    let _ = (state, blocker);
    missing("block_capacity")
}

/// The damage to be split at an open `AssignCombatDamage`.
#[derive(Clone, Debug, PartialEq)]
pub struct DamageQuestion {
    pub source: ObjId,
    pub power: u32,
    /// Creatures it can go to, and what is lethal for each.
    pub slots: Vec<(Target, u32)>,
    /// Where damage tramples through to.
    pub through: Option<Target>,
    /// "As though it weren't blocked": where all of it may go.
    pub as_unblocked: Option<Target>,
}

pub fn damage_question(state: &GameState) -> Option<DamageQuestion> {
    let _ = state;
    missing("damage_question")
}

/// Declares the attack asked for. An illegal one changes nothing and says why.
pub fn declare_attackers(engine: &mut Engine, attacks: &[(ObjId, Target)]) -> Result<(), String> {
    let _ = (engine, attacks);
    missing("declare_attackers")
}

/// The same test, nothing done.
pub fn check_attackers(engine: &Engine, attacks: &[(ObjId, Target)]) -> Result<(), String> {
    let _ = (engine, attacks);
    missing("check_attackers")
}

/// Blocks as (blocker, attacker).
pub fn declare_blockers(engine: &mut Engine, blocks: &[(ObjId, ObjId)]) -> Result<(), String> {
    let _ = (engine, blocks);
    missing("declare_blockers")
}

pub fn check_blockers(engine: &Engine, blocks: &[(ObjId, ObjId)]) -> Result<(), String> {
    let _ = (engine, blocks);
    missing("check_blockers")
}

/// Attackers that must attack if able.
pub fn must_attack(state: &GameState) -> Vec<ObjId> {
    let _ = state;
    missing("must_attack")
}

/// What the rules ask of the blocks (CR 509.1c).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockDemands {
    /// Creatures that must block if able.
    pub must_block: Vec<ObjId>,
    /// Attackers that must be blocked if able.
    pub must_be_blocked: Vec<ObjId>,
    /// Attackers that everything able must block.
    pub lure: Vec<ObjId>,
    /// This blocker must block this attacker.
    pub pairs: Vec<(ObjId, ObjId)>,
}

pub fn block_demands(state: &GameState) -> BlockDemands {
    let _ = state;
    missing("block_demands_now")
}

pub fn assign_damage(engine: &mut Engine, split: &[(Target, u32)]) -> Result<(), String> {
    let _ = (engine, split);
    missing("assign_damage")
}

/// Questions the engine didn't foresee and answers it couldn't use. Expected 0
/// for ever; every game reports it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unforeseen {
    pub questions: u32,
    pub last: Option<DecisionKind>,
    pub bad_answers: u32,
}

pub fn unforeseen(engine: &Engine) -> Unforeseen {
    let _ = engine;
    missing("unforeseen")
}

/// The seat to decide, None once the game is over. Where one player decides for
/// another it is the one who decides.
pub fn seat(engine: &Engine) -> Option<u8> {
    match engine.current() {
        StepResult::Decision(d) => Some(d.player.0),
        StepResult::Over(_) => None,
    }
}

const _: () = {
    const fn send<T: Send>() {}
    send::<Engine>()
};

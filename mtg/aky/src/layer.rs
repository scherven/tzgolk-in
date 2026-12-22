//! From the engine's decisions to the questions a seat is asked.
//!
//! A [`Layer`] is an engine and what the layer must remember between two
//! questions. The game holds one; the floor's look-ahead plays copies of it, so
//! that both count and see the same questions.
//!
//! ## Which decisions are questions
//!
//! [`Layer::settle`] steps the engine until a seat has a real choice:
//!
//! - **Silent** (not even counted as decisions; `Counts::silent`): priority in
//!   the declare-attackers step when nobody attacks and the stack is empty, for
//!   both players; priority in turn 1's draw step with an empty stack
//!   (engine-decisions.md 4.3).
//! - **Forced** (applied at once, counted as decisions like phase's): a question
//!   with one option once mana abilities are dropped and payments put together:
//!   priority with only "pass", a single target, the last trigger. An attack or
//!   block where no creature may do anything is declared empty.
//! - Everything else is asked, of the player the engine names (under "you
//!   control target player" that is the controlling one).
//!
//! ## The options
//!
//! [`Layer::options`] gives them in phase's order (`Act`'s own), each with the
//! [`Move`] that takes it. The table from the engine's question to phase's name
//! and action (engine-decisions.md 10.1 to 10.3, inputs.md 3.2 and 8) is
//! [`waiting`] and [`act`]; both get the decision and the source card, since
//! `SearchLibrary`, `Discard`, `ChooseCard`, `ChooseOption` and `Edict` stand for
//! different phase questions with different cards.
//!
//! - **Priority**: mana abilities are left out (`AbilityInfo::mana`). The
//!   engine lists one `Activate` per card that could pay; the seat gets one per
//!   (source, ability). Taking it when there are several payments steps nothing:
//!   the next question is `PayCost` with one `Select` per card ([`Paying`]),
//!   first what to sacrifice, then what to discard, where both are asked.
//!   Casting a card with several ways (evoke, for free) gives several `Cast`.
//! - **Several cards to pick** (discard 2, bottom, sacrifice 2): the engine asks
//!   for one at a time, and so do we: `Select([card])`. Every card in hand
//!   is an option, copies too.
//! - **Scry, surveil**: every subset, `Select(cards kept on top)`. The engine's
//!   option names the cards that LEAVE.
//! - **Search**: the engine lists one copy per different card. One option each;
//!   `Decline` is `Select([])`, left out where the card says "must"
//!   (engine-decisions.md 11.4).
//! - **Triggers**: one at a time; `Act::OrderTriggers` holds the order so far.
//!   The engine's `Trigger(i)` counts among those left, the act among all.
//! - **Damage**: `steps::splits`, not the engine's list.
//! - **Attack, block**: no options; the view has a `Declare`, and the finished
//!   declaration comes back through [`Layer::declare`].
//!
//! A decision kind the tables don't know, or a source card not in the per-card
//! table where the kind alone doesn't decide, is asked all the same with the
//! nearest name, and counted in [`Counts::unknown`] by kind and card. The game
//! reports it in its notes; the tests want none.

use std::collections::BTreeMap;

use antikythera_core::decision::{Choice, Decision};
use antikythera_core::engine::Engine;
use antikythera_core::ids::ObjId;
use antikythera_core::state::Target;

use crate::act::Act;
use crate::view::Id;
use crate::waiting::Waiting;

/// How an option is taken. Valid at the question it was listed for, and at the
/// same question of every world dealt from it.
#[derive(Clone, Debug, PartialEq)]
pub enum Move {
    /// Option k of the engine's open decision.
    Engine(u32),
    /// One of these options of the engine, which differ in what pays for the
    /// ability: asked next. Never empty, never a single one.
    Pay(Vec<u32>),
    /// Damage as assigned (attacker or blocker of several).
    Damage(Vec<(Target, u32)>),
    /// A finished attack or block.
    Attack(Vec<(ObjId, Target)>),
    /// (blocker, attacker)
    Block(Vec<(ObjId, ObjId)>),
}

/// An option of a question.
#[derive(Clone, Debug, PartialEq)]
pub struct Opt {
    pub act: Act,
    pub mv: Move,
}

/// An ability chosen, its payment still to be asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Paying {
    pub source: ObjId,
    /// The engine options still possible.
    pub left: Vec<u32>,
    /// What to sacrifice is settled: the question is what to discard.
    pub discard: bool,
}

/// What the layer remembers between questions, and the reader needs to know.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    /// Mulligans taken by each seat.
    pub mulligans: [u32; 2],
    /// The spell or activated ability being announced, and the last creature it
    /// targets so far (`Ask::before`).
    pub announcing: Option<ObjId>,
    pub before: Option<Id>,
    /// Triggers being ordered: the places chosen so far, counted among all of
    /// them, and how many there are.
    pub order: Vec<u32>,
    pub triggers: u32,
    pub paying: Option<Paying>,
}

/// Counted over a game, for its notes and statistics.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    /// Steps of the engine, silent and forced ones too.
    pub steps: u32,
    pub silent: u32,
    pub forced: u32,
    /// Declarations the rules didn't allow as made (`declare`).
    pub repaired: u32,
    /// Questions the tables don't know: "Kind / card" -> times. Expected empty.
    pub unknown: BTreeMap<String, u32>,
}

/// What `settle` stopped at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// This seat has a choice.
    Ask(u8),
    /// The winner; None: a draw.
    Over(Option<u8>),
    /// More engine steps than allowed since the start (`settle`'s `most`).
    TooLong,
}

#[derive(Clone)]
pub struct Layer {
    pub engine: Engine,
    pub memory: Memory,
    pub counts: Counts,
}

impl Layer {
    /// `engine` from `eng::start` or `eng::start_from`, nothing played yet.
    pub fn new(engine: Engine) -> Layer {
        Layer { engine, memory: Memory::default(), counts: Counts::default() }
    }

    /// Goes on to the next question (see above), the end of the game, or until
    /// `counts.steps` reaches `most`. Does nothing at an open question.
    pub fn settle(&mut self, most: u32) -> Status {
        let _ = most;
        todo!("W3")
    }

    /// phase's name of the open question.
    pub fn waiting(&self) -> Waiting {
        todo!("W3: `waiting` of the decision, or PayCost while paying")
    }

    /// The options of the open question; empty at an attack or block.
    pub fn options(&self) -> Vec<Opt> {
        todo!("W3")
    }

    /// The moves of [`Layer::options`] without saying what they are, for looking
    /// ahead: the same moves, in the engine's order. Needs no `shown` state, so it
    /// works at every question of a look-ahead copy, where `options` works only
    /// at questions that aren't in the middle of an action (priority never is).
    pub fn moves(&self) -> Vec<Move> {
        todo!("W3")
    }

    /// Takes an option. The next question is there only after `settle`.
    /// `Err`: the engine refused (a fault of ours: options are legal); nothing
    /// has changed, and the game stops with a note.
    pub fn take(&mut self, mv: &Move) -> Result<(), String> {
        let _ = mv;
        todo!("W3")
    }

    /// Hands in a finished attack or block, given as serials. Where the rules
    /// don't allow it as a whole (a creature that must attack, a menace attacker
    /// with one blocker, "can't attack alone"), the nearest one they do, in phase's
    /// way (combat.md 4.5 and 6.1), counted in `counts.repaired`: attack: what must
    /// attack is added, then what doesn't fit is taken out from the last; block:
    /// blockers of an attacker with too few of them stay out, then the demands
    /// (`eng::block_demands`) are met. Returns what was declared.
    pub fn declare(&mut self, attacks: &[(Id, Option<Id>)], blocks: &[(Id, Id)]) -> Result<Move, String> {
        let _ = (attacks, blocks);
        todo!("W3")
    }

    /// This layer in a world where all that is hidden from `viewer` is dealt anew
    /// (`eng::deal`, with `shown` kept): the same question, the same moves.
    /// `counts` start at 0.
    pub fn deal(&self, viewer: u8, seed: u64) -> Result<Layer, String> {
        let _ = (viewer, seed);
        todo!("W3")
    }

    /// A copy to play on in, cheaper to step (`eng::look_ahead`). `counts` start
    /// at 0.
    pub fn look_ahead(&self) -> Layer {
        Layer { engine: crate::eng::look_ahead(&self.engine), memory: self.memory.clone(), counts: Counts::default() }
    }
}

/// phase's name for the engine's question. `source`: the card that asks, for
/// the kinds that need it. `Err`: the nearest name; the caller counts it.
pub fn waiting(engine: &Engine, d: &Decision) -> Result<Waiting, Waiting> {
    let _ = (engine, d);
    todo!("W3: table of engine-decisions.md 10.1 to 10.3, inputs.md 3.2")
}

/// phase's action for one of the engine's options at a question named `w`.
pub fn act(engine: &Engine, memory: &Memory, d: &Decision, choice: &Choice, w: Waiting) -> Act {
    let _ = (engine, memory, d, choice, w);
    todo!("W3: tables of inputs.md 6.4 and 8")
}

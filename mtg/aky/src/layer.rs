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
//!   with one option once mana abilities are dropped, payments and ways to cast put
//!   together and copies merged: priority with only "pass", a single target, the
//!   last trigger.
//! - **Forced declarations**: an attack or block where no creature may do anything
//!   by itself is declared empty. And where something must attack or block
//!   (Juggernaut alone), every proposal phase would make is completed
//!   ([`Layer::complete`]), for attacks: nothing, each creature alone, all of them,
//!   at each thing to attack; for blocks: nothing, each pair alone, each group of as
//!   many blockers as an attacker takes (combat.md 4.3). If all come to the same
//!   declaration, it is made. Without anything that must attack or block, that
//!   "can't alone", and without a tax, this needs no proposals: some creature
//!   having an option is enough to ask.
//! - A third kind is the caller's: the layer asks, but the *steps* have no creature
//!   with two options (one possible blocker for a menace attacker). Whether a
//!   declaration has steps is `Declaration`'s to say, so whoever makes one
//!   (`AkyGame::advance`, doom) calls [`Layer::declare_nothing`] when
//!   `steps::start` gives None. The look-ahead declares nothing anyway.
//! - Everything else is asked, of the player the engine names (under "you
//!   control target player" that is the controlling one).
//!
//! ## The options
//!
//! `settle` has to list them to know whether there is a choice, and keeps them:
//! [`Layer::options`] gives that list, in phase's order (`Act`'s own), each with the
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
//! - **Ways to cast**: one `Cast` per card. A card with several (`Cast`, `CastFree`,
//!   `CastFace`, `CastEvoke`, ...) is `Move::Way`, which steps nothing either: the
//!   way is the next question ([`Casting`]), as on phase, in this order and only as
//!   far as something is left to choose:
//!   1. an adventurer's halves: CastOffer, `AdventureFace`; other faces and
//!      halves: ModalFaceChoice, `ModalFace`;
//!   2. the printed cost or one keyword's (evoke, dash, warp, overload, bestow,
//!      awaken, impending, ...): AlternativeCastChoice, `AlternativeCast`;
//!   3. the printed cost or the one its text offers (`CastAlt`: Blasphemous Edict):
//!      OptionalCostChoice, `OptionalCost(0)` the offered one, `(1)` the printed;
//!   4. any other mix, and one more than two ways: CastingVariantChoice,
//!      `CastVariant(k)` in the engine's order. Paying or not under Omniscience is
//!      this one, too; phase never asks it (always for free);
//!   5. the creature tapped for harmonize: HarmonizeTapChoice, `Select`.
//!
//!   Faces that are lands are `PlayLand`, and no way to cast.
//! - **Crew, saddle** (`ActivatedAbility::cost.crew` above 0; `saddles()`): `Crew`
//!   and `Saddle` instead of `Activate`; station is `Station`. The creatures are
//!   asked for one at a time by the engine (`ChooseCard`): CrewVehicle, SaddleMount,
//!   StationTarget with `Crew { of, with: Some(..) }`; `Done` is `Select([])`.
//! - **Several cards to pick** (discard 2, bottom, sacrifice 2): the engine asks
//!   for one at a time, and so do we: `Select([card])`. Every card in hand
//!   is an option, copies too.
//! - **Scry, surveil**: every subset, `Select(cards kept on top)`. The engine's
//!   option names the cards that LEAVE.
//! - **Search**: the engine lists one copy per different card: the first from the
//!   top, so WHICH copy tells where in the library the card lies. The act names
//!   the copy with the lowest number among those of that card in the library instead,
//!   and the options are sorted by that; the move stays the engine's (the library is
//!   shuffled afterwards, so the copies are the same). `Decline` is `Select([])`, left
//!   out where the card says "must" (engine-decisions.md 11.4).
//! - **Creature types** (`ChooseType`): the engine offers all of them, 405, and
//!   there are 63 places. Offered are the creature types of my deck's cards and of
//!   the permanents on the battlefield; were they more than 63, my deck's go first,
//!   then my permanents', then the others', by text within each group. If there is
//!   none, the first type by text alone (forced). They are listed by text, as phase
//!   does. How many are left out is counted in [`Counts::cut`].
//! - **X**: the engine's list, which ends at 30.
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
//!
//! ## Numbers of cards
//!
//! Every [`Id`] is made by [`Layer::id`] and read back by [`Layer::object`]: the
//! engine's serial, or in tests that compare with phase the number phase has for the
//! card ([`Numbers`]), so that everything that goes by number (ties among
//! creatures, the order of options and of damage splits) comes out in phase's order.

use std::collections::BTreeMap;

use antikythera_core::decision::{Choice, Decision};
use antikythera_core::engine::Engine;
use antikythera_core::ids::ObjId;
use antikythera_core::state::{GameState, Target};

use crate::act::Act;
use crate::eng::{self, Serial};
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
    /// The same for a card with several ways to cast it: the way is asked next.
    Way(Vec<u32>),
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

/// A card to be cast, the way still to be asked for ("Ways to cast" above).
#[derive(Clone, Debug, PartialEq)]
pub struct Casting {
    pub card: ObjId,
    /// The engine options still possible.
    pub left: Vec<u32>,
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
    pub casting: Option<Casting>,
}

/// Counted over a game, for its notes and statistics.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    /// Steps of the engine, silent and forced ones too.
    pub steps: u32,
    pub silent: u32,
    /// Questions answered without asking. `AkyGame` takes these away as it adds them
    /// to its decisions.
    pub forced: u32,
    /// Creatures sent to attack and to block per seat, counted by `take`, so in
    /// forced declarations too.
    pub attackers: [u32; 2],
    pub blockers: [u32; 2],
    /// Declarations the rules didn't allow as made (`declare`), which happens in
    /// clean games: a statistic, not a fault.
    pub repaired: u32,
    /// Options left out because there are too many (creature types): question
    /// -> how many in all. A statistic too.
    pub cut: BTreeMap<&'static str, u32>,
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

/// Other numbers for the cards than the engine's own, for tests: phase's.
/// Cards made later (tokens, copies) get numbers above all of these, in the order
/// they are made, as in both engines.
#[derive(Clone, Debug, Default)]
pub struct Numbers {
    ids: BTreeMap<Serial, u32>,
    serials: BTreeMap<u32, Serial>,
    past: u32,
}

impl Numbers {
    /// From (the engine's, the other). `Err`: a number comes up twice.
    pub fn new(pairs: impl IntoIterator<Item = (Serial, u32)>) -> Result<Numbers, String> {
        let mut n = Numbers::default();
        for (serial, id) in pairs {
            if n.ids.insert(serial, id).is_some() || n.serials.insert(id, serial).is_some() {
                return Err(format!("{serial} -> {id}: a number twice"));
            }
            n.past = n.past.max(id + 1);
        }
        Ok(n)
    }

    pub fn id(&self, serial: Serial) -> Id {
        Id(self.ids.get(&serial).copied().unwrap_or(self.past + serial))
    }

    pub fn serial(&self, id: Id) -> Serial {
        self.serials.get(&id.0).copied().unwrap_or_else(|| id.0 - self.past)
    }
}

#[derive(Clone)]
pub struct Layer {
    pub engine: Engine,
    pub memory: Memory,
    pub counts: Counts,
    /// The options of the open question; None before `settle` has listed them.
    opts: Option<Vec<Opt>>,
    /// Looking ahead: `settle` goes by [`Layer::moves`] and leaves `opts` alone.
    ahead: bool,
    /// Tests only; see "Numbers of cards" above.
    numbers: Option<std::sync::Arc<Numbers>>,
}

impl Layer {
    /// `engine` from `eng::start` or `eng::start_from`, nothing played yet.
    pub fn new(engine: Engine) -> Layer {
        Layer { engine, memory: Memory::default(), counts: Counts::default(), opts: None, ahead: false, numbers: None }
    }

    /// From now on cards go by these numbers. Before the first `settle`: ids already
    /// given away keep their old meaning otherwise.
    pub fn number(&mut self, numbers: Numbers) {
        assert!(self.opts.is_none(), "the question is listed already");
        self.numbers = Some(std::sync::Arc::new(numbers));
    }

    /// The number of a card of `state` (`eng::shown`, or the engine's state). None
    /// for an object the state doesn't know (gone before this turn).
    pub fn id(&self, state: &GameState, object: ObjId) -> Option<Id> {
        let serial = eng::serial(state, object)?;
        Some(self.numbers.as_ref().map_or(Id(serial), |n| n.id(serial)))
    }

    /// The object a number stands for, wherever it is now. Walks all objects.
    pub fn object(&self, state: &GameState, id: Id) -> Option<ObjId> {
        eng::by_serial(state, self.numbers.as_ref().map_or(id.0, |n| n.serial(id)))
    }

    /// Goes on to the next question (see above), the end of the game, or until
    /// `counts.steps` reaches `most`. At an open question it changes nothing but
    /// lists the options if they aren't yet. In a look-ahead copy it lists none and
    /// asks for no `shown` state: whether there is a choice it tells by `moves`.
    ///
    /// **A look-ahead copy stops at every priority**, also where only passing is
    /// possible and where the game itself passes silently (`moves` is then the pass
    /// alone): the first priority with an empty stack is where a look-ahead ends, so
    /// it must be seen, and a mana ability that costs a creature is an answer for doom
    /// though `moves` leaves it out. Everything else with one answer is taken there as
    /// in the game.
    pub fn settle(&mut self, most: u32) -> Status {
        let _ = (most, self.ahead);
        todo!("W3")
    }

    /// phase's name of the open question.
    pub fn waiting(&self) -> Waiting {
        todo!("W3: `waiting` of the decision, PayCost while paying, the way's name while casting")
    }

    /// The options of the open question; empty at an attack or block. Listed once,
    /// by `settle`.
    pub fn options(&self) -> &[Opt] {
        self.opts.as_deref().expect("`settle` comes before `options`, and a look-ahead copy has only `moves`")
    }

    /// The moves of [`Layer::options`] without saying what they are, for looking
    /// ahead: the same moves, in the engine's order. Needs no `shown` state, so it is
    /// cheap at questions in the middle of an action, too.
    pub fn moves(&self) -> Vec<Move> {
        todo!("W3")
    }

    /// Takes an option. The next question is there only after `settle`.
    /// `Err`: the engine refused (a fault of ours: options are legal); nothing
    /// has changed, and the game stops with a note.
    pub fn take(&mut self, mv: &Move) -> Result<(), String> {
        let _ = mv;
        todo!("W3: and `opts` is None again")
    }

    /// The declaration phase makes of the one given (combat.md 4.5), as a move;
    /// nothing happens. It is the one given, if that is legal, obeys as many demands
    /// (`eng::must_attack`, `block_demands`) as can be obeyed, and costs no mana
    /// (`eng::attack_tax`, `block_tax`: phase never pays in steps). Else the smallest
    /// declaration that is all this, to which each attacker of the one given (each
    /// attacker's blockers together) is added in turn if the whole stays so. Blockers
    /// of an attacker with too few of them stay out from the start.
    pub fn complete(&self, attacks: &[(Id, Option<Id>)], blocks: &[(Id, Id)]) -> Result<Move, String> {
        let _ = (attacks, blocks);
        todo!("W3")
    }

    /// Hands in a finished attack or block: `complete`, then `take`. Counted in
    /// `counts.repaired` when it isn't the one given. Returns what was declared.
    pub fn declare(&mut self, attacks: &[(Id, Option<Id>)], blocks: &[(Id, Id)]) -> Result<Move, String> {
        let _ = (attacks, blocks);
        todo!("W3")
    }

    /// The empty declaration (completed), counted as forced: for a question at which
    /// no creature has a choice.
    pub fn declare_nothing(&mut self) -> Result<Move, String> {
        self.counts.forced += 1;
        self.declare(&[], &[])
    }

    /// This layer in a world where all that is hidden from `viewer` is dealt anew
    /// (`eng::deal`): the same question, listed, with the same options and moves. The
    /// options are listed from the world, never copied from here: that they are the
    /// same is what `check leaks` finds out. `counts` start at 0.
    pub fn deal(&self, viewer: u8, seed: u64) -> Result<Layer, String> {
        let _ = (viewer, seed);
        todo!("W3")
    }

    /// A copy to play on in: a plain copy of the engine, whose `settle` lists no
    /// options and stops at every priority. `counts` start at 0.
    pub fn look_ahead(&self) -> Layer {
        Layer { engine: self.engine.clone(), memory: self.memory.clone(), counts: Counts::default(), opts: None, ahead: true, numbers: self.numbers.clone() }
    }

    /// A copy of a look-ahead copy at its open question that lists its options again,
    /// so that a `View` can be made of it (after `settle`): for blocks met on the way.
    pub fn listing(&self) -> Layer {
        Layer { ahead: false, ..self.look_ahead() }
    }
}

/// phase's name for the engine's question. `source`: the card that asks, for
/// the kinds that need it. `Err`: the nearest name; the caller counts it.
pub fn waiting(layer: &Layer, d: &Decision) -> Result<Waiting, Waiting> {
    let _ = (layer, d);
    todo!("W3: table of engine-decisions.md 10.1 to 10.3, inputs.md 3.2")
}

/// phase's action for one of the engine's options at a question named `w`.
pub fn act(layer: &Layer, d: &Decision, choice: &Choice, w: Waiting) -> Act {
    let _ = (layer, d, choice, w);
    todo!("W3: tables of inputs.md 6.4 and 8")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_go_both_ways_and_new_cards_come_last() {
        let n = Numbers::new([(1, 40), (2, 7), (3, 12)]).expect("no number twice");
        assert_eq!([1, 2, 3, 4, 5].map(|s| n.id(s).0), [40, 7, 12, 45, 46]);
        assert!((1..9).all(|s| n.serial(n.id(s)) == s));
        assert!(Numbers::new([(1, 40), (2, 40)]).is_err() && Numbers::new([(1, 4), (1, 5)]).is_err());
    }
}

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
//!      `CastVariant(k)`: for free first, as on phase under Omniscience, then in the
//!      engine's order;
//!   5. the creature tapped for harmonize: HarmonizeTapChoice, `Select`.
//!
//!   Faces that are lands are `PlayLand`, and no way to cast.
//! - **Crew, saddle** (`ActivatedAbility::cost.crew` above 0; `saddles()`): `Crew`
//!   and `Saddle` instead of `Activate`; station is `Station`. The creatures are
//!   asked for one at a time by the engine (`ChooseCard`): CrewVehicle, SaddleMount
//!   with `Crew { of, with: Some(..) }`; `Done` is `Select([])`. The one creature a
//!   station taps is a payment as above: StationTarget, `Station { of, with: Some(..) }`.
//! - **Several cards to pick** (discard 2, bottom, sacrifice 2): the engine asks
//!   for one at a time, and so do we: `Select([card])`. Every card in hand
//!   is an option, copies too.
//! - **Scry, surveil**: every subset, `Select(cards kept on top)`. The engine's
//!   option names the cards that LEAVE.
//! - **Search**: the engine lists one copy per different card: the first from the
//!   top, so WHICH copy tells where in the library the card lies. The act names
//!   the copy with the lowest number among those of that card in the library instead,
//!   and the options are sorted by that; the move stays the engine's (the library is
//!   shuffled afterwards, so the copies are the same). `Decline` is `Select([])`, not
//!   offered by the engine where the card must be found (from the rules branch on).
//! - **Creature types** (`ChooseType`): the engine offers all of them, 405, and
//!   there are 63 places. Offered are the creature types of my deck's cards and of
//!   the permanents on the battlefield; were they more than 63, my deck's go first,
//!   then my permanents', then the others', by text within each group. If there is
//!   none, the first type by text alone (forced). They are listed by text, as phase
//!   does. How many are left out is counted in [`Counts::cut`].
//! - **X**: at most 30 ([`crate::differences::MOST_X`]). The engine's list ends there, too, until the rules
//!   branch is in; from then on what is left out is counted in [`Counts::cut`].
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
//! In a dealt world another card lies under the number of each face-down card of the
//! opponent's, but the number stays where it is ([`Layer::deal`]).

use std::collections::BTreeMap;

use antikythera_core::card::{AbilityId, Layout};
use antikythera_core::decision::{Choice, Decision, DecisionKind, StepResult};
use antikythera_core::engine::Engine;
use antikythera_core::ids::{ObjId, PlayerId};
use antikythera_core::state::{GameResult, GameState, Target};
use antikythera_core::turn::Step;
use smallvec::SmallVec;

use crate::act::Act;
use crate::cards::cards;
use crate::eng::{self, Serial};
use crate::view::Id;
use crate::waiting::Waiting;

mod asks;
mod declare;

pub use asks::{act, cards_named, waiting};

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
    /// What the last play was, up to the next priority: the card cast or the source of
    /// the ability activated. It says whose cost a question in the middle of paying is
    /// (crew, counters to remove).
    pub doing: Option<(ObjId, Option<AbilityId>)>,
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
    /// Options left out because there are too many (creature types, X): question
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
    /// An effect was cut short because it made more tokens than a game may have objects
    /// (`caps::objects`): what is there now isn't Magic, and the game is to end.
    TooMany,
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
    /// The name and the options of the open question; None before `settle` has listed
    /// them.
    opts: Option<(Waiting, Vec<Opt>)>,
    /// Looking ahead: `settle` goes by [`Layer::moves`] and leaves `opts` alone.
    ahead: bool,
    /// Tests only; see "Numbers of cards" above.
    numbers: Option<std::sync::Arc<Numbers>>,
    /// Only in a dealt world: (the number a card has by itself, the one it goes by here).
    dealt: Vec<(Id, Id)>,
}

impl Layer {
    /// `engine` from `eng::start` or `eng::start_from`, nothing played yet.
    pub fn new(engine: Engine) -> Layer {
        Layer { engine, memory: Memory::default(), counts: Counts::default(), opts: None, ahead: false, numbers: None, dealt: Vec::new() }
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
        let own = self.numbers.as_ref().map_or(Id(serial), |n| n.id(serial));
        Some(self.dealt.iter().find(|x| x.0 == own).map_or(own, |x| x.1))
    }

    /// The object a number stands for, wherever it is now. Walks all objects.
    pub fn object(&self, state: &GameState, id: Id) -> Option<ObjId> {
        let own = self.dealt.iter().find(|x| x.1 == id).map_or(id, |x| x.0);
        eng::by_serial(state, self.numbers.as_ref().map_or(own.0, |n| n.serial(own)))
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
    ///
    /// Panics if the engine refuses what it offered, which no position can bring about.
    pub fn settle(&mut self, most: u32) -> Status {
        loop {
            let d = match self.engine.current() {
                StepResult::Over(GameResult::Win { winner }) => return Status::Over(Some(winner.0)),
                StepResult::Over(GameResult::Draw) => return Status::Over(None),
                StepResult::Decision(d) => d,
            };
            if self.engine.state().tokens_cut {
                return Status::TooMany;
            }
            let ask = Status::Ask(d.player.0);
            if self.opts.is_some() {
                return ask;
            }
            let priority = d.kind == DecisionKind::PriorityAction && self.memory.paying.is_none() && self.memory.casting.is_none();
            if priority && self.ahead {
                return ask;
            }
            let silent = priority && silent(self.engine.state());
            let mv = if silent {
                let pass = d.options.iter().rposition(|c| *c == Choice::Pass).expect("priority can be passed");
                Some(Move::Engine(pass as u32))
            } else if matches!(d.kind, DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers) {
                self.forced_declaration()
            } else {
                self.start_order();
                self.only_move()
            };
            let Some(mv) = mv else {
                if !self.ahead {
                    self.list();
                }
                return ask;
            };
            if self.counts.steps >= most {
                return Status::TooLong;
            }
            *if silent { &mut self.counts.silent } else { &mut self.counts.forced } += 1;
            if !self.ahead && !silent {
                self.count_cut(1);
            }
            self.take(&mv).unwrap_or_else(|e| panic!("the only answer was refused: {e}"));
        }
    }

    /// The open question of the engine.
    fn decision(&self) -> &Decision {
        self.engine.current().decision().expect("the game goes on")
    }

    /// The answer, if there is only one.
    fn only_move(&self) -> Option<Move> {
        let mut moves = self.moves();
        assert!(!moves.is_empty(), "no answer to {:?}", self.decision().kind);
        if moves.len() == 1 { moves.pop() } else { None }
    }

    /// Counts what the open question leaves out, `offered` options being left.
    fn count_cut(&mut self, offered: usize) {
        let d = self.decision();
        let (kind, all) = match d.kind {
            DecisionKind::ChooseType => ("ChooseType", d.options.len()),
            DecisionKind::ChooseX { .. } => ("ChooseX", d.options.len()),
            _ => return,
        };
        if all > offered {
            *self.counts.cut.entry(kind).or_default() += (all - offered) as u32;
        }
    }

    /// Lists the open question.
    fn list(&mut self) {
        let d = self.decision();
        let (waiting, known) = self.named();
        let mut unknown = (!known).then(|| asks::unknown(self, d, "")).into_iter().collect::<Vec<_>>();
        let moves = self.moves();
        self.count_cut(moves.len());
        let d = self.decision();
        let mut opts: Vec<Opt> = if let DecisionKind::AssignCombatDamage { .. } = d.kind {
            asks::splits(self)
        } else {
            moves.into_iter().map(|mv| Opt { act: self.act(d, &mv, waiting), mv }).collect()
        };
        if !matches!(d.kind, DecisionKind::AssignCombatDamage { .. }) {
            opts.sort_by(|a, b| a.act.cmp(&b.act));
        }
        if opts.windows(2).any(|w| w[0].act == w[1].act) {
            unknown.push(asks::unknown(self, d, ": two options look the same"));
        }
        for u in unknown {
            *self.counts.unknown.entry(u).or_default() += 1;
        }
        self.opts = Some((waiting, opts));
    }

    /// What a move of the open question is.
    fn act(&self, d: &Decision, mv: &Move, w: Waiting) -> Act {
        let k = match mv {
            Move::Engine(k) => *k,
            // All of them are the same ability, or the same card; or the same payment or way.
            Move::Pay(left) | Move::Way(left) => left[0],
            Move::Damage(_) | Move::Attack(_) | Move::Block(_) => unreachable!("{mv:?} is not listed here"),
        };
        if let Some(p) = &self.memory.paying {
            return asks::paid_with(self, &d.options[k as usize], p.discard, w);
        }
        if let Some(c) = &self.memory.casting {
            return ways(self.engine.state(), d, c).acts(self, d, k);
        }
        act(self, d, &d.options[k as usize], w)
    }

    /// The name of the open question, and whether it is sure.
    fn named(&self) -> (Waiting, bool) {
        if let Some(p) = &self.memory.paying {
            return (asks::payment(self.engine.state(), &self.decision().options[p.left[0] as usize]), true);
        }
        if let Some(c) = &self.memory.casting {
            return (ways(self.engine.state(), self.decision(), c).name(), true);
        }
        match waiting(self, self.decision()) {
            Ok(w) => (w, true),
            Err(w) => (w, false),
        }
    }

    /// phase's name of the open question.
    pub fn waiting(&self) -> Waiting {
        self.opts.as_ref().map_or_else(|| self.named().0, |o| o.0)
    }

    /// The options of the open question; empty at an attack or block. Listed once,
    /// by `settle`.
    pub fn options(&self) -> &[Opt] {
        &self.opts.as_ref().expect("`settle` comes before `options`, and a look-ahead copy has only `moves`").1
    }

    /// The moves of [`Layer::options`] without saying what they are, for looking
    /// ahead: the same moves, in the engine's order. Needs no `shown` state but for a creature
    /// type, so it is cheap at questions in the middle of an action, too.
    pub fn moves(&self) -> Vec<Move> {
        let StepResult::Decision(d) = self.engine.current() else { return Vec::new() };
        if let Some(p) = &self.memory.paying {
            return payments(d, p);
        }
        if let Some(c) = &self.memory.casting {
            return ways(self.engine.state(), d, c).moves();
        }
        match d.kind {
            DecisionKind::PriorityAction => plays(self.engine.state(), d),
            DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers => Vec::new(),
            DecisionKind::AssignCombatDamage { .. } => asks::splits(self).into_iter().map(|o| o.mv).collect(),
            DecisionKind::ChooseType => asks::types(self, d),
            DecisionKind::ChooseX { .. } => asks::numbers(d),
            DecisionKind::SearchLibrary => asks::found(self, d),
            _ => (0..d.options.len() as u32).map(Move::Engine).collect(),
        }
    }

    /// Takes an option. The next question is there only after `settle`.
    /// `Err`: the engine refused (a fault of ours: options are legal); nothing
    /// has changed, and the game stops with a note.
    pub fn take(&mut self, mv: &Move) -> Result<(), String> {
        let StepResult::Decision(d) = self.engine.current() else { return Err("the game is over".into()) };
        match mv {
            Move::Pay(left) => {
                let first = |c: &Choice| if let Choice::Activate { source, sacrifice, .. } = c { Some((*source, *sacrifice)) } else { None };
                let all = left.iter().map(|k| d.options.get(*k as usize).and_then(first)).collect::<Option<Vec<_>>>().filter(|a| a.len() > 1).ok_or("no payments to choose from")?;
                self.memory.paying = Some(Paying { source: all[0].0, left: left.clone(), discard: all.iter().all(|x| *x == all[0]) });
            }
            Move::Way(left) => {
                // Two faces can both be lands.
                let card = |c: &Choice| if let Choice::PlayLand(id) = c { Some(*id) } else { cast_of(c) };
                let cards = left.iter().map(|k| d.options.get(*k as usize).and_then(card)).collect::<Option<Vec<_>>>().filter(|a| a.len() > 1).ok_or("no ways to choose from")?;
                self.memory.casting = Some(Casting { card: cards[0], left: left.clone() });
            }
            Move::Engine(k) => {
                let before = self.memory.clone();
                if let Err(e) = self.remember(*k).and_then(|()| self.engine.step(*k).map(|_| ()).map_err(|e| e.to_string())) {
                    self.memory = before;
                    return Err(e);
                }
                (self.memory.paying, self.memory.casting) = (None, None);
                self.counts.steps += 1;
            }
            Move::Damage(split) => {
                eng::assign_damage(&mut self.engine, split).map_err(|e| e.to_string())?;
                self.counts.steps += 1;
            }
            Move::Attack(attacks) => {
                let seat = usize::from(self.engine.state().active_player.0);
                eng::declare_attackers(&mut self.engine, attacks).map_err(|e| e.to_string())?;
                self.counts.attackers[seat] += attacks.len() as u32;
                self.counts.steps += 1;
            }
            Move::Block(blocks) => {
                let state = self.engine.state();
                let seat = usize::from(state.opponent(state.active_player).0);
                eng::declare_blockers(&mut self.engine, blocks).map_err(|e| e.to_string())?;
                let mut blockers: SmallVec<[ObjId; 16]> = blocks.iter().map(|b| b.0).collect();
                blockers.sort_unstable();
                blockers.dedup();
                self.counts.blockers[seat] += blockers.len() as u32;
                self.counts.steps += 1;
            }
        }
        self.opts = None;
        self.forget();
        Ok(())
    }

    /// What of option `k` later questions need, before it is taken.
    fn remember(&mut self, k: u32) -> Result<(), String> {
        let d = self.decision();
        let choice = d.options.get(k as usize).ok_or_else(|| format!("option {k} of {}", d.options.len()))?;
        match (d.kind, choice) {
            (DecisionKind::PriorityAction, c) => {
                self.memory.doing = match c {
                    Choice::Activate { source, ability, .. } => Some((*source, Some(*ability))),
                    c => cast_of(c).map(|card| (card, None)),
                };
            }
            (DecisionKind::Mulligan, Choice::Mulligan) => {
                let seat = usize::from(d.player.0);
                self.memory.mulligans[seat] += 1;
            }
            (DecisionKind::ChooseTarget { spell, .. }, c) => {
                let state = eng::shown(&self.engine);
                let creature = |id: ObjId| state.characteristics(id).is_some_and(|c| c.is_creature());
                let target = match c {
                    Choice::Target(Target::Object(id)) if !asks::is_trigger(state, spell) && creature(*id) => self.id(state, *id),
                    _ => None,
                };
                self.memory.announcing = Some(spell);
                self.memory.before = target.or(self.memory.before);
            }
            (DecisionKind::OrderTriggers, _) => {
                let place = self.unordered(k as usize).ok_or("no such trigger")?;
                self.memory.order.push(place);
                if self.memory.order.len() as u32 + 1 >= self.memory.triggers {
                    (self.memory.order, self.memory.triggers) = (Vec::new(), 0);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Lets go of what belonged to questions that are over.
    fn forget(&mut self) {
        let kind = self.engine.current().decision().map(|d| d.kind);
        if self.memory.announcing.is_some() && !matches!(kind, Some(DecisionKind::ChooseTarget { spell, .. }) if Some(spell) == self.memory.announcing) {
            (self.memory.announcing, self.memory.before) = (None, None);
        }
        if kind == Some(DecisionKind::PriorityAction) && self.memory.paying.is_none() && self.memory.casting.is_none() {
            self.memory.doing = None;
        }
    }

    /// The `k`-th place, from 0, of the triggers not yet ordered. Hundreds can come at
    /// once, and each is asked about at every step: no search for each place.
    fn unordered(&self, k: usize) -> Option<u32> {
        let mut taken = self.memory.order.clone();
        taken.sort_unstable();
        let mut place = u32::try_from(k).ok()?;
        for t in taken {
            if t > place {
                break;
            }
            place += 1;
        }
        (place < self.memory.triggers).then_some(place)
    }

    /// At a first question of an order, or when others have triggered since the last one
    /// (each trigger's targets are chosen before the next is asked for): begins anew.
    fn start_order(&mut self) {
        let d = self.decision();
        let left = d.options.len() as u32;
        if d.kind == DecisionKind::OrderTriggers && self.memory.triggers != self.memory.order.len() as u32 + left {
            (self.memory.order, self.memory.triggers) = (Vec::new(), left);
        }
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
        let engine = eng::deal(&self.engine, PlayerId(viewer), seed)?;
        let mut world = Layer { engine, memory: self.memory.clone(), counts: Counts::default(), opts: None, ahead: false, numbers: self.numbers.clone(), dealt: self.dealt.clone() };
        world.keep_numbers(self);
        world.list();
        Ok(world)
    }

    /// The other's cards that lie face down are dealt too, but they are there to be seen,
    /// and named by options, views and declarations: each place keeps the number it has in
    /// `before`, and the card dealt there trades its own for it.
    fn keep_numbers(&mut self, before: &Layer) {
        let (was, now) = (eng::shown(&before.engine), eng::shown(&self.engine));
        let open = now.battlefield.iter().chain(&now.stack).chain(now.players.iter().flat_map(|p| &p.exile));
        for &place in open {
            let (Some(old), Some(new)) = (before.id(was, place), self.id(now, place)) else { continue };
            if old == new {
                continue;
            }
            // Whatever went by one of the two goes by the other from here on.
            for n in [old, new] {
                if !self.dealt.iter().any(|x| x.1 == n) {
                    self.dealt.push((n, n));
                }
            }
            for x in &mut self.dealt {
                x.1 = if x.1 == old { new } else if x.1 == new { old } else { x.1 };
            }
            self.dealt.retain(|x| x.0 != x.1);
        }
    }

    /// A copy to play on in: a plain copy of the engine, whose `settle` lists no
    /// options and stops at every priority. `counts` start at 0.
    pub fn look_ahead(&self) -> Layer {
        Layer { engine: self.engine.clone(), memory: self.memory.clone(), counts: Counts::default(), opts: None, ahead: true, numbers: self.numbers.clone(), dealt: self.dealt.clone() }
    }

    /// A copy of a look-ahead copy at its open question that lists its options again,
    /// so that a `View` can be made of it (after `settle`): for blocks met on the way.
    pub fn listing(&self) -> Layer {
        Layer { ahead: false, ..self.look_ahead() }
    }
}

/// Priority that is passed without a word: after an empty attack, and in turn 1's draw
/// step. An attack whose creatures have all left combat since is no empty one.
fn silent(s: &GameState) -> bool {
    s.stack.is_empty()
        && match s.step {
            Step::DeclareAttackers => s.combat.as_ref().is_none_or(|c| c.attackers.is_empty() && c.left_attackers.is_empty()),
            Step::Draw => s.turn_number == 1,
            _ => false,
        }
}

/// The card an option casts, whatever way.
fn cast_of(c: &Choice) -> Option<ObjId> {
    match *c {
        Choice::Cast(id) | Choice::CastEvoke(id) | Choice::CastDash(id) | Choice::CastWarp(id) | Choice::CastPermitted(id) | Choice::CastFree(id) | Choice::CastSneak(id)
        | Choice::CastImpending(id) | Choice::CastWebSlinging(id) | Choice::CastAlt(id) | Choice::CastBestow(id) | Choice::CastMutate(id) | Choice::CastOverload(id)
        | Choice::CastAwaken(id) | Choice::CastDisturb(id) => Some(id),
        Choice::CastFace { card, .. } | Choice::CastHarmonize { card, .. } => Some(card),
        _ => None,
    }
}

/// The face, if it is a land: then it is played, not cast.
fn land_face(s: &GameState, c: &Choice) -> bool {
    matches!(c, Choice::CastFace { card, face } if s.pool.get(s.objects[*card].def).faces.get(usize::from(*face)).is_some_and(|f| s.pool.get(*f).is_land()))
}

/// What belongs together at priority.
#[derive(Clone, Copy, PartialEq)]
enum Play {
    Ability(ObjId, AbilityId),
    Cast(ObjId),
    Land(ObjId),
    Alone,
}

/// The options at priority, those that differ only in payment or way put together.
fn plays(s: &GameState, d: &Decision) -> Vec<Move> {
    let table = cards();
    let mut out: Vec<Move> = Vec::with_capacity(d.options.len());
    let mut keys: SmallVec<[Play; 32]> = SmallVec::new();
    for (k, c) in (0u32..).zip(&d.options) {
        let key = match c {
            Choice::Activate { ability, .. } if table.ability(*ability).mana => continue,
            Choice::Activate { source, ability, .. } => Play::Ability(*source, *ability),
            Choice::PlayLand(id) => Play::Land(*id),
            Choice::CastFace { card, .. } if land_face(s, c) => Play::Land(*card),
            c => cast_of(c).map_or(Play::Alone, Play::Cast),
        };
        let with = if key == Play::Alone { None } else { keys.iter().position(|x| *x == key) };
        let Some(i) = with else {
            keys.push(key);
            out.push(Move::Engine(k));
            continue;
        };
        match &mut out[i] {
            Move::Engine(first) => {
                // The very same twice is one.
                if d.options[*first as usize] != *c {
                    let both = vec![*first, k];
                    out[i] = if matches!(key, Play::Ability(..)) { Move::Pay(both) } else { Move::Way(both) };
                }
            }
            Move::Pay(left) | Move::Way(left) => {
                if left.iter().all(|x| d.options[*x as usize] != *c) {
                    left.push(k);
                }
            }
            _ => unreachable!("made above"),
        }
    }
    out
}

/// One move for each card that pays, first what is sacrificed, then what is discarded.
fn payments(d: &Decision, p: &Paying) -> Vec<Move> {
    let what = |k: u32| match &d.options[k as usize] {
        Choice::Activate { sacrifice, discard, .. } => if p.discard { *discard } else { *sacrifice },
        c => unreachable!("{c:?} is no payment"),
    };
    together(&p.left, what, Move::Pay)
}

/// Options that are the same by `key`, in their order: alone or as one move.
fn together<K: PartialEq>(left: &[u32], key: impl Fn(u32) -> K, several: impl Fn(Vec<u32>) -> Move) -> Vec<Move> {
    let mut groups: Vec<(K, Vec<u32>)> = Vec::new();
    for &k in left {
        let x = key(k);
        match groups.iter_mut().find(|g| g.0 == x) {
            Some(g) => g.1.push(k),
            None => groups.push((x, vec![k])),
        }
    }
    groups.into_iter().map(|(_, g)| if let [k] = g[..] { Move::Engine(k) } else { several(g) }).collect()
}

/// A way to cast a card, its face and the creature tapped for it left aside.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Printed,
    /// By a keyword: evoke, dash, ...
    Keyword(&'static str),
    /// For the cost its text offers.
    Offered,
    /// By a permission, or for free.
    Permitted(&'static str),
}

fn way(c: &Choice) -> Way {
    match c {
        Choice::CastAlt(_) => Way::Offered,
        Choice::CastFree(_) => Way::Permitted("free"),
        Choice::CastPermitted(_) => Way::Permitted("permitted"),
        Choice::CastEvoke(_) => Way::Keyword("evoke"),
        Choice::CastDash(_) => Way::Keyword("dash"),
        Choice::CastWarp(_) => Way::Keyword("warp"),
        Choice::CastSneak(_) => Way::Keyword("sneak"),
        Choice::CastImpending(_) => Way::Keyword("impending"),
        Choice::CastWebSlinging(_) => Way::Keyword("web-slinging"),
        Choice::CastHarmonize { .. } => Way::Keyword("harmonize"),
        Choice::CastBestow(_) => Way::Keyword("bestow"),
        Choice::CastMutate(_) => Way::Keyword("mutate"),
        Choice::CastOverload(_) => Way::Keyword("overload"),
        Choice::CastAwaken(_) => Way::Keyword("awaken"),
        Choice::CastDisturb(_) => Way::Keyword("disturb"),
        // Its faces are told apart before.
        _ => Way::Printed,
    }
}

/// The question that comes next while a way to cast is chosen ("Ways to cast" above).
enum Ways {
    /// Two faces: an adventurer's halves, or others.
    Face { adventure: bool, front: Vec<u32>, back: Vec<u32> },
    /// The printed cost or a keyword's.
    Alternative { printed: Vec<u32>, keyword: Vec<u32> },
    /// The cost offered or the printed one.
    Offer { offered: Vec<u32>, printed: Vec<u32> },
    /// Any other mix: for free first, then in the engine's order.
    Variant(Vec<Vec<u32>>),
    /// The creature tapped.
    Tap(Vec<u32>),
}

fn ways(s: &GameState, d: &Decision, c: &Casting) -> Ways {
    let option = |k: u32| &d.options[k as usize];
    let split = |key: &dyn Fn(u32) -> (Option<u8>, Option<Way>)| {
        let mut groups: Vec<((Option<u8>, Option<Way>), Vec<u32>)> = Vec::new();
        for &k in &c.left {
            let x = key(k);
            match groups.iter_mut().find(|g| g.0 == x) {
                Some(g) => g.1.push(k),
                None => groups.push((x, vec![k])),
            }
        }
        groups
    };
    let face = |k: u32| if let Choice::CastFace { face, .. } = option(k) { Some(*face) } else { None };
    let faces = split(&|k| (face(k), None));
    if let [_, _] = faces[..] {
        let layout = s.pool.get(s.objects[c.card].def).layout;
        let mut faces: Vec<_> = faces.into_iter().map(|g| (g.0 .0, g.1)).collect();
        // The card itself first, then its other faces.
        faces.sort_by_key(|f| f.0);
        let back = faces.pop().expect("two").1;
        return Ways::Face { adventure: matches!(layout, Layout::Adventure | Layout::Omen), front: faces.pop().expect("two").1, back };
    }
    let mut kinds = split(&|k| (face(k), Some(way(option(k)))));
    let (n, place) = (kinds.len(), |w: fn(&Way) -> bool| kinds.iter().position(|g| g.0 .1.as_ref().is_some_and(w)));
    let (printed, keyword, offered) = (place(|w| *w == Way::Printed), place(|w| matches!(w, Way::Keyword(_))), place(|w| *w == Way::Offered));
    let mut group = |i: usize| std::mem::take(&mut kinds[i].1);
    match (n, printed, keyword, offered) {
        (1, ..) => Ways::Tap(c.left.clone()),
        (2, Some(p), Some(k), None) => Ways::Alternative { printed: group(p), keyword: group(k) },
        (2, Some(p), None, Some(o)) => Ways::Offer { offered: group(o), printed: group(p) },
        _ => {
            kinds.sort_by_key(|g| g.0 .1 != Some(Way::Permitted("free")));
            Ways::Variant(kinds.into_iter().map(|g| g.1).collect())
        }
    }
}

impl Ways {
    fn name(&self) -> Waiting {
        match self {
            Ways::Face { adventure: true, .. } => Waiting::CastOffer,
            Ways::Face { .. } => Waiting::ModalFaceChoice,
            Ways::Alternative { .. } => Waiting::AlternativeCastChoice,
            Ways::Offer { .. } => Waiting::OptionalCostChoice,
            Ways::Variant(_) => Waiting::CastingVariantChoice,
            Ways::Tap(_) => Waiting::HarmonizeTapChoice,
        }
    }

    fn moves(self) -> Vec<Move> {
        let one = |g: Vec<u32>| if let [k] = g[..] { Move::Engine(k) } else { Move::Way(g) };
        match self {
            Ways::Face { front: a, back: b, .. } | Ways::Alternative { printed: a, keyword: b } | Ways::Offer { offered: a, printed: b } => vec![one(a), one(b)],
            Ways::Variant(all) => all.into_iter().map(one).collect(),
            Ways::Tap(all) => all.into_iter().map(Move::Engine).collect(),
        }
    }

    /// The answer option `k` of the engine belongs to.
    fn acts(&self, layer: &Layer, d: &Decision, k: u32) -> Act {
        match self {
            Ways::Face { adventure: true, front, .. } => Act::AdventureFace(front.contains(&k)),
            Ways::Face { back, .. } => Act::ModalFace(back.contains(&k)),
            Ways::Alternative { keyword, .. } => Act::AlternativeCast(keyword.contains(&k)),
            Ways::Offer { printed, .. } => Act::OptionalCost(printed.contains(&k).into()),
            Ways::Variant(all) => Act::CastVariant(all.iter().position(|g| g.contains(&k)).expect("one of them") as u32),
            Ways::Tap(_) => {
                let Choice::CastHarmonize { tap, .. } = &d.options[k as usize] else { unreachable!("one way, and several options: only harmonize has a creature to choose") };
                Act::Select(tap.iter().map(|id| asks::id(layer, *id)).collect())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine's list may go on; what is left out is counted by whoever lists.
    #[test]
    fn no_x_above_30_is_offered() {
        let of = |most: u32| {
            let e = eng::tests::bare();
            let spell = e.state().players[0].hand[0];
            asks::numbers(&Decision { player: PlayerId(0), kind: DecisionKind::ChooseX { spell }, options: (0..=most).map(Choice::X).collect(), labels: Vec::new() })
        };
        assert_eq!((of(3).len(), of(30).len(), of(31).len(), of(1000).len()), (4, 31, 31, 31));
        assert_eq!(of(1000).last(), Some(&Move::Engine(30)));
    }

    #[test]
    fn numbers_go_both_ways_and_new_cards_come_last() {
        let n = Numbers::new([(1, 40), (2, 7), (3, 12)]).expect("no number twice");
        assert_eq!([1, 2, 3, 4, 5].map(|s| n.id(s).0), [40, 7, 12, 45, 46]);
        assert!((1..9).all(|s| n.serial(n.id(s)) == s));
        assert!(Numbers::new([(1, 40), (2, 40)]).is_err() && Numbers::new([(1, 4), (1, 5)]).is_err());
    }
}

//! An option as data: which kind of phase action it equals, and its cards,
//! targets, numbers and texts. Everything the inputs say about an option
//! (action id, feature row, answer bytes, heuristic score) is worked out from
//! an [`Act`] and the [`View`](crate::view::View) alone.
//!
//! The variants stand in the order of phase's `GameAction`, and their fields
//! compare as phase's do, so **`Act`'s derived order is phase's order of the
//! candidate list** (`cmp_stable`, inputs.md 6.2): the reader sorts by it.
//! Exceptions, kept in the order they are made: combat steps, and the damage
//! splits after phase's own (`steps::splits`).
//!
//! Options with no phase action of their own go in [`Act::Other`].

use serde::{Deserialize, Serialize};
use smallvec::{smallvec, SmallVec};

use crate::names::Text;
use crate::view::{Id, View};

/// A target: a card, or a player by absolute seat. phase's order: cards first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Tgt {
    Card(Id),
    Player(u8),
}

/// One option. In brackets: phase's action, and the texts its answer bytes
/// mark (`answers::mark` on the value bytes; positions in inputs.md 6.4).
/// "number n" also adds n to `state[2]`; yes and no add one to `state[0]` and
/// `state[1]`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Act {
    /// `PassPriority` ["type=PassPriority"].
    Pass,
    /// `PlayLand` ["type=PlayLand"]: any card played as a land, also the land
    /// on the back of a spell (`Choice::CastFace` of a land face).
    PlayLand(Id),
    /// `CastSpell` ["type=CastSpell", "type=Auto"]: every way to cast (face,
    /// evoke, permission, for free, ...). ONE option per card, as on phase; a card
    /// with several ways is asked for the way next (`AlternativeCast`,
    /// `CastVariant`, `OptionalCost`; `layer.rs`, "Ways to cast").
    Cast(Id),
    /// `Foretell` ["type=Foretell"].
    Foretell(Id),
    /// `ActivateAbility` ["type=ActivateAbility", "ability_index=N" with number N].
    /// `index`: the ability's place in phase's list of the card's abilities
    /// (`cards::AbilityInfo::index`). One option per (source, ability), however
    /// many cards could pay for it. Plot and suspend are this too (floor.md 8.1).
    Activate { source: Id, index: u32 },
    /// `MulliganDecision` ["type=MulliganDecision", and "type=Keep" or "type=Mulligan"].
    Mulligan { again: bool },
    /// `SelectCards` ["type=SelectCards"]: cards picked: discarded, sacrificed,
    /// put on the bottom, found, taken. Scry and surveil: the cards KEPT ON TOP,
    /// top card first. Empty: none of them ("decline", "find nothing").
    /// Where several cards are to be picked one at a time: the one picked now.
    Select(Vec<Id>),
    /// `SelectTargets` ["type=SelectTargets", per player "Player=N" with number
    /// N]. Never on Antikythera (targets are asked one at a time).
    Targets(Vec<Tgt>),
    /// `ChooseTarget` ["type=ChooseTarget", a player "Player=N" with number N].
    /// None: no (further) target.
    Target(Option<Tgt>),
    /// `ChooseReplacement` ["type=ChooseReplacement", "index=N" with number N].
    Replacement(u32),
    /// `OrderTriggers` ["type=OrderTriggers", "order{i}={n}" with number n for
    /// each place]: the order so far, this pick included; once only one trigger
    /// is left it is added too. So two triggers give phase's own two options.
    OrderTriggers(Vec<u32>),
    /// `CancelCast` ["type=CancelCast"]. Never on Antikythera.
    Cancel,
    /// `CrewVehicle` ["type=CrewVehicle"], `ActivateStation`
    /// ["type=ActivateStation"], `SaddleMount` ["type=SaddleMount"]: the ability of
    /// `of`, and the creature tapped for it. At priority `with` is None; then
    /// the creatures are asked for one at a time, `Select([])` for enough of them.
    Crew { of: Id, with: Option<Id> },
    Station { of: Id, with: Option<Id> },
    Saddle { of: Id, with: Option<Id> },
    /// `PlayFaceDown` ["type=PlayFaceDown"]: cast face down (morph, disguise).
    FaceDown(Id),
    /// `TurnFaceUp` ["type=TurnFaceUp", "x=0" with number 0].
    TurnFaceUp(Id),
    /// `ChooseStartingPlayer` ["type=ChooseStartingPlayer", "player=N" with
    /// number N]. Never on Antikythera.
    StartingPlayer(u8),
    /// `ChooseOption` ["type=ChooseOption", "choice=TEXT"]: a named choice, by
    /// phase's text for it ("Black", "Goblin"; `names::text`).
    Named(Text),
    /// `ChooseBranch` ["type=ChooseBranch", "index=N" with number N].
    Branch(u32),
    /// `SelectModes` ["type=SelectModes", "indices=N" with number N for each].
    /// N counts the modes as printed. "Choose two" is one option with two.
    Modes(Vec<u32>),
    /// `DecideOptionalCost` ["type=DecideOptionalCost", "index=N" with number
    /// N]. For "you may pay": 0 pays, 1 doesn't.
    OptionalCost(u32),
    /// `ChooseAdventureFace` ["type=ChooseAdventureFace", "creature=true" yes /
    /// "creature=false" no]: which half of an adventurer to cast.
    AdventureFace(bool),
    /// `ChooseModalFace` ["type=ChooseModalFace", "back_face=true" yes /
    /// "back_face=false" no]: which face or half to cast.
    ModalFace(bool),
    /// `ChooseAlternativeCast` ["type=ChooseAlternativeCast", "type=Normal" /
    /// "type=Alternative"]: the printed cost (false) or the keyword's (evoke,
    /// warp, dash, overload, bestow, ...).
    AlternativeCast(bool),
    /// `ChooseCastingVariant` ["type=ChooseCastingVariant", "index=N" with number
    /// N]: which of several permissions or ways, in the engine's order.
    CastVariant(u32),
    /// `DecideOptionalEffect` ["type=DecideOptionalEffect", "accept=true" yes /
    /// "accept=false" no].
    Optional(bool),
    /// `PayUnlessCost` ["type=PayUnlessCost", "pay=true" yes / "pay=false" no].
    PayUnless(bool),
    /// `ChooseUnlessCostBranch` ["type=ChooseUnlessCostBranch", and phase's text
    /// of the branch]: which of several "unless" costs to pay; None: none.
    UnlessBranch(Option<u32>),
    /// `UnlockRoomDoor` ["type=UnlockRoomDoor", "door=Left" / "door=Right"].
    Unlock { room: Id, right: bool },
    /// `FreeCastWindowChoice` ["type=FreeCastWindowChoice"]: one of the cards that
    /// may be cast for free now, or none.
    FreeCast(Option<Id>),
    /// `ChooseTopOrBottom` ["type=ChooseTopOrBottom", "top=true" yes / "top=false" no].
    TopOrBottom(bool),
    /// `ChooseLegend` ["type=ChooseLegend"]: the one kept.
    Legend(Id),
    /// `AssignCombatDamage` ["type=AssignCombatDamage", "mode=Normal" (or
    /// "mode=AsThoughUnblocked"), "assignments=N" with number N per blocker,
    /// "trample_damage=N" with number N, "controller_damage=0"], and on the card
    /// bytes per blocker "{name} {toughness:?} takes {N}" with the toughness as
    /// Rust writes an `Option<i32>` ("Some(1)").
    Damage { unblocked: bool, to: Vec<(Id, u32)>, trample: u32 },
    /// `AssignBlockerDamage` ["type=AssignBlockerDamage", "assignments=N" with
    /// number N per attacker], card bytes as for `Damage`.
    BlockerDamage(Vec<(Id, u32)>),
    /// `DistributeAmong` ["type=DistributeAmong", per target its amount
    /// "distribution=N" with number N, a player also "Player=N" with number N].
    Distribute(Vec<(Tgt, u32)>),
    /// `ChooseX` ["type=ChooseX", "value=N" with number N].
    X(u32),
    /// `ChooseManaColor` ["type=ChooseManaColor", "type=SingleColor",
    /// "data=White", "count=1" with number 1]: a colour of mana, WUBRG = 0..5.
    ManaColor(u8),
    /// Anything else, with what the inputs need of it.
    Other(Box<Other>),
}

/// An option phase has no action for here, or one too rare for a variant.
/// Group 13, no semantic id, no primary card, heuristic score 0 (all as phase
/// treats such actions).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Other {
    /// phase's variant name if there is one ("Transform"), else ours in lower
    /// case ("pile_1").
    pub kind: Text,
    /// Cards it is about, each once.
    pub cards: Vec<Id>,
    /// Its plain values, as `answers.rs` walks them.
    pub values: Vec<Val>,
    /// phase counts it as a mana action (group 10).
    pub mana: bool,
}

/// A plain value of an action and the key it stands under (inputs.md 6.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Val {
    /// "at=true" or "at=false", and one more yes or no.
    Bool(Text, bool),
    /// "at=n", and n more in the sum of numbers.
    Num(Text, i64),
    /// "at=text".
    Text(Text, Text),
}

/// Groups of the one-hot at the start of a feature row (inputs.md 6.3).
pub mod group {
    pub const PASS: usize = 0;
    pub const LAND: usize = 1;
    pub const CAST: usize = 2;
    pub const ACTIVATE: usize = 3;
    pub const ATTACK: usize = 4;
    pub const BLOCK: usize = 5;
    pub const TARGET: usize = 6;
    pub const SELECT: usize = 7;
    pub const KEEP: usize = 8;
    pub const MULLIGAN: usize = 9;
    pub const MANA: usize = 10;
    pub const CANCEL: usize = 11;
    pub const CHOOSE: usize = 12;
    pub const REST: usize = 13;
}

/// Kinds of semantic action ids: `64 + vocab*8 + kind`.
pub mod kind {
    pub const LAND: usize = 0;
    pub const CAST: usize = 1;
    pub const ACTIVATE: usize = 2;
    pub const TARGET_MINE: usize = 3;
    pub const TARGET_THEIRS: usize = 4;
    pub const ATTACK: usize = 5;
    pub const BLOCK: usize = 6;
    pub const SELECT: usize = 7;
}

impl Act {
    /// `PlayDecision::group`.
    pub fn group(&self) -> usize {
        match self {
            Act::Pass => group::PASS,
            Act::PlayLand(_) => group::LAND,
            Act::Cast(_) => group::CAST,
            Act::Activate { .. } => group::ACTIVATE,
            Act::Target(_) | Act::Targets(_) => group::TARGET,
            Act::Select(_) => group::SELECT,
            Act::Mulligan { again: false } => group::KEEP,
            Act::Mulligan { again: true } => group::MULLIGAN,
            Act::Cancel => group::CANCEL,
            Act::Named(_) | Act::Modes(_) | Act::Branch(_) => group::CHOOSE,
            Act::Other(o) if o.mana => group::MANA,
            _ => group::REST,
        }
    }

    /// `PlayDecision::primary`: the card the row describes at 16..55, 68 and 69.
    pub fn primary(&self) -> Option<Id> {
        match self {
            Act::PlayLand(id) | Act::Cast(id) | Act::Activate { source: id, .. } | Act::Target(Some(Tgt::Card(id))) => Some(*id),
            Act::Targets(t) => t.iter().find_map(|t| match t {
                Tgt::Card(id) => Some(*id),
                Tgt::Player(_) => None,
            }),
            Act::Select(cards) => cards.first().copied(),
            _ => None,
        }
    }

    /// The target of bytes 60 to 65: the first of several, player or card.
    pub fn target(&self) -> Option<Tgt> {
        match self {
            Act::Target(t) => *t,
            Act::Targets(t) => t.first().copied(),
            _ => None,
        }
    }

    /// The card and kind of a semantic id (`PlayDecision::semantic`): options
    /// about exactly one card. None also when the view doesn't know the card.
    pub fn semantic(&self, view: &View) -> Option<(Id, usize)> {
        let of = |t: &Tgt| match t {
            Tgt::Card(id) => view.obj(*id).map(|o| (*id, if o.controller == view.me { kind::TARGET_MINE } else { kind::TARGET_THEIRS })),
            Tgt::Player(_) => None,
        };
        let known = |id: &Id, k: usize| view.obj(*id).map(|_| (*id, k));
        match self {
            Act::PlayLand(id) => known(id, kind::LAND),
            Act::Cast(id) => known(id, kind::CAST),
            Act::Activate { source, .. } => known(source, kind::ACTIVATE),
            Act::Target(Some(t)) => of(t),
            Act::Targets(t) if t.len() == 1 => of(&t[0]),
            Act::Select(c) if c.len() == 1 => known(&c[0], kind::SELECT),
            _ => None,
        }
    }

    /// The cards the option is about, each once (phase's `related_object_ids`):
    /// what the answer bytes name and describe. No allocation for up to four.
    pub fn named(&self) -> SmallVec<[Id; 4]> {
        let card = |t: &Tgt| match t {
            Tgt::Card(id) => Some(*id),
            Tgt::Player(_) => None,
        };
        let mut ids: SmallVec<[Id; 4]> = match self {
            Act::PlayLand(id) | Act::Cast(id) | Act::Foretell(id) | Act::FaceDown(id) | Act::TurnFaceUp(id) | Act::Legend(id) => smallvec![*id],
            Act::Activate { source, .. } => smallvec![*source],
            Act::Unlock { room, .. } => smallvec![*room],
            Act::Crew { of, with } | Act::Station { of, with } | Act::Saddle { of, with } => std::iter::once(*of).chain(*with).collect(),
            Act::Select(c) => c.iter().copied().collect(),
            Act::Targets(t) => t.iter().filter_map(card).collect(),
            Act::Target(t) => t.iter().filter_map(card).collect(),
            Act::FreeCast(c) => c.iter().copied().collect(),
            Act::Damage { to, .. } | Act::BlockerDamage(to) => to.iter().map(|x| x.0).collect(),
            Act::Distribute(to) => to.iter().filter_map(|x| card(&x.0)).collect(),
            Act::Other(o) => o.cards.iter().copied().collect(),
            _ => return SmallVec::new(),
        };
        let mut k = 1;
        while k < ids.len() {
            if ids[..k].contains(&ids[k]) {
                ids.remove(k);
            } else {
                k += 1;
            }
        }
        ids
    }

    /// Every id in it (for [`View::ranked`], and tests that compare two engines).
    pub fn each_id(&mut self, f: &mut dyn FnMut(&mut Id)) {
        let tgt = |t: &mut Tgt, f: &mut dyn FnMut(&mut Id)| {
            if let Tgt::Card(id) = t {
                f(id);
            }
        };
        match self {
            Act::PlayLand(id) | Act::Cast(id) | Act::Foretell(id) | Act::FaceDown(id) | Act::TurnFaceUp(id) | Act::Legend(id) => f(id),
            Act::Activate { source, .. } => f(source),
            Act::Unlock { room, .. } => f(room),
            Act::Crew { of, with } | Act::Station { of, with } | Act::Saddle { of, with } => {
                f(of);
                with.iter_mut().for_each(f);
            }
            Act::Select(c) => c.iter_mut().for_each(f),
            Act::Targets(t) => t.iter_mut().for_each(|t| tgt(t, f)),
            Act::Target(t) => t.iter_mut().for_each(|t| tgt(t, f)),
            Act::FreeCast(c) => c.iter_mut().for_each(f),
            Act::Damage { to, .. } | Act::BlockerDamage(to) => to.iter_mut().for_each(|x| f(&mut x.0)),
            Act::Distribute(to) => to.iter_mut().for_each(|x| tgt(&mut x.0, f)),
            Act::Other(o) => o.cards.iter_mut().for_each(f),
            Act::Pass | Act::Mulligan { .. } | Act::Replacement(_) | Act::OrderTriggers(_) | Act::Cancel | Act::StartingPlayer(_) | Act::Named(_) | Act::Branch(_)
            | Act::Modes(_) | Act::OptionalCost(_) | Act::AdventureFace(_) | Act::ModalFace(_) | Act::AlternativeCast(_) | Act::CastVariant(_) | Act::Optional(_) | Act::PayUnless(_) | Act::UnlessBranch(_) | Act::TopOrBottom(_) | Act::X(_)
            | Act::ManaColor(_) => {}
        }
    }

    /// The card an option plays, and whether it is cast (`floor::subject`):
    /// what the floor looks ahead for. Playing a land has none.
    pub fn subject(&self) -> Option<(Id, bool)> {
        match self {
            Act::Cast(id) => Some((*id, true)),
            Act::Activate { source, .. } => Some((*source, false)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_is_phases() {
        let id = |n| Id(n);
        let list = [
            Act::Pass, Act::PlayLand(id(9)), Act::Cast(id(2)), Act::Cast(id(3)), Act::Activate { source: id(1), index: 0 }, Act::Activate { source: id(1), index: 2 },
            Act::Mulligan { again: false }, Act::Mulligan { again: true }, Act::Select(vec![]), Act::Select(vec![id(3)]), Act::Select(vec![id(3), id(7)]),
            Act::Select(vec![id(5)]), Act::Target(None), Act::Target(Some(Tgt::Card(id(8)))), Act::Target(Some(Tgt::Player(0))), Act::OrderTriggers(vec![0, 1]),
            Act::Cancel, Act::Crew { of: id(4), with: None }, Act::Crew { of: id(4), with: Some(id(2)) }, Act::Station { of: id(1), with: None },
            Act::Saddle { of: id(1), with: None }, Act::FaceDown(id(1)), Act::TurnFaceUp(id(1)), Act::Modes(vec![0]), Act::Modes(vec![1]),
            Act::OptionalCost(0), Act::OptionalCost(1), Act::ModalFace(false), Act::AlternativeCast(false), Act::AlternativeCast(true), Act::CastVariant(0),
            Act::Optional(false), Act::Optional(true),
            Act::PayUnless(false), Act::TopOrBottom(false), Act::TopOrBottom(true), Act::Legend(id(4)), Act::X(0), Act::X(3), Act::ManaColor(2),
        ];
        assert!(list.windows(2).all(|w| w[0] < w[1]));
    }

    /// The same order as phase's own type gives the actions these stand for.
    #[test]
    fn the_order_is_that_of_phases_type() {
        use engine::types::actions::{AlternativeCastDecision, GameAction, MulliganChoice};
        use engine::types::identifiers::{CardId, ObjectId};
        let (o, card_id) = (ObjectId(3), CardId(0));
        let list = [
            GameAction::PassPriority, GameAction::PlayLand { object_id: o, card_id },
            GameAction::CastSpell { object_id: o, card_id, targets: vec![], payment_mode: Default::default() },
            GameAction::ActivateAbility { source_id: o, ability_index: 0, payment_mode: Default::default() }, GameAction::MulliganDecision { choice: MulliganChoice::Keep },
            GameAction::SelectCards { cards: vec![] }, GameAction::ChooseTarget { target: None }, GameAction::ChooseReplacement { index: 0 }, GameAction::CancelCast,
            GameAction::CrewVehicle { vehicle_id: o, creature_ids: vec![] }, GameAction::CrewVehicle { vehicle_id: o, creature_ids: vec![o] },
            GameAction::ActivateStation { spacecraft_id: o, creature_id: None }, GameAction::ActivateStation { spacecraft_id: o, creature_id: Some(o) },
            GameAction::SaddleMount { mount_id: o, creature_ids: vec![] }, GameAction::PlayFaceDown { object_id: o, card_id },
            GameAction::TurnFaceUp { object_id: o, x: Some(0) }, GameAction::ChooseOption { choice: "Black".into() }, GameAction::ChooseBranch { index: 0 },
            GameAction::SelectModes { indices: vec![0] }, GameAction::DecideOptionalCost { index: 0 }, GameAction::ChooseAdventureFace { creature: false },
            GameAction::ChooseModalFace { back_face: false }, GameAction::ChooseAlternativeCast { choice: AlternativeCastDecision::Normal },
            GameAction::ChooseAlternativeCast { choice: AlternativeCastDecision::Alternative }, GameAction::ChooseCastingVariant { index: 0 },
            GameAction::DecideOptionalEffect { accept: false }, GameAction::DecideOptionalEffect { accept: true }, GameAction::PayUnlessCost { pay: false },
            GameAction::ChooseTopOrBottom { top: false }, GameAction::ChooseLegend { keep: o }, GameAction::ChooseX { value: 0 },
        ];
        for w in list.windows(2) {
            assert_eq!(w[0].cmp_stable(&w[1]), std::cmp::Ordering::Less, "{:?} {:?}", w[0], w[1]);
        }
    }

    #[test]
    fn a_card_named_twice_is_named_once() {
        let (a, b) = (Id(1), Id(2));
        assert_eq!(Act::Select(vec![a, b, a, b, a]).named().as_slice(), [a, b]);
        assert_eq!(Act::Crew { of: a, with: Some(b) }.named().as_slice(), [a, b]);
        assert!(!Act::Select(vec![a, b]).named().spilled());
    }
}

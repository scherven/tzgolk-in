//! Options in words, for people, puzzles' goals and notes. Never in the hot path.

use mtg_ai::combat::To;

use crate::act::{Act, Tgt, Val};
use crate::encode::Decision;
use crate::view::{Id, View};

/// Longer texts are cut, as on phase.
const MOST: usize = 200;

/// An option as `mtg_room::trace::describe` writes phase's action: its name, then its
/// fields in the order of their keys, as key=value, at most 200 bytes:
/// "PassPriority", "CastSpell: Shock, type=Auto", "DecideOptionalEffect: accept=true".
/// Puzzles look for "PassPriority", "accept=true" and card names in it. Two things are
/// said otherwise, for people: a card is always its name (phase writes "cards=23" and
/// "Object=23" for a pick and a target), and once (phase says it twice where the action
/// holds the card's number as well).
pub fn describe(view: &View, act: &Act) -> String {
    let card = |id: &Id| view.obj(*id).map_or_else(|| format!("#{}", id.0), |o| o.name.text.to_string());
    let cards = |ids: &[Id]| ids.iter().map(card).collect::<Vec<_>>();
    let tgt = |t: &Tgt| match t {
        Tgt::Card(id) => card(id),
        Tgt::Player(p) => format!("Player={p}"),
    };
    let numbers = |key: &str, list: &[u32]| list.iter().map(|n| format!("{key}={n}")).collect::<Vec<_>>();
    let shares = |to: &[(Id, u32)]| to.iter().flat_map(|(id, n)| [card(id), format!("assignments={n}")]).collect::<Vec<_>>();
    let tapped = |of: &Id, with: &Option<Id>| with.iter().chain([of]).map(card).collect::<Vec<_>>();
    let (kind, parts): (&str, Vec<String>) = match act {
        Act::Pass => ("PassPriority", vec![]),
        Act::PlayLand(id) => ("PlayLand", vec![card(id)]),
        Act::Cast(id) => ("CastSpell", vec![card(id), "type=Auto".into()]),
        Act::Foretell(id) => ("Foretell", vec![card(id)]),
        Act::Activate { source, index } => ("ActivateAbility", vec![format!("ability_index={index}"), card(source)]),
        Act::Mulligan { again } => ("MulliganDecision", vec![format!("type={}", if *again { "Mulligan" } else { "Keep" })]),
        Act::Select(ids) => ("SelectCards", cards(ids)),
        Act::Targets(t) => ("SelectTargets", t.iter().map(tgt).collect()),
        Act::Target(t) => ("ChooseTarget", t.iter().map(tgt).collect()),
        Act::Replacement(n) => ("ChooseReplacement", vec![format!("index={n}")]),
        Act::OrderTriggers(o) => ("OrderTriggers", numbers("order", o)),
        Act::Cancel => ("CancelCast", vec![]),
        Act::Crew { of, with } => ("CrewVehicle", tapped(of, with)),
        Act::Station { of, with } => ("ActivateStation", tapped(of, with)),
        Act::Saddle { of, with } => ("SaddleMount", tapped(of, with)),
        Act::FaceDown(id) => ("PlayFaceDown", vec![card(id)]),
        Act::TurnFaceUp(id) => ("TurnFaceUp", vec![card(id), "x=0".into()]),
        Act::StartingPlayer(p) => ("ChooseStartingPlayer", vec![format!("player={p}")]),
        Act::Named(t) => ("ChooseOption", vec![format!("choice={}", t.0)]),
        Act::Branch(n) => ("ChooseBranch", vec![format!("index={n}")]),
        Act::Modes(m) => ("SelectModes", numbers("indices", m)),
        Act::OptionalCost(n) => ("DecideOptionalCost", vec![format!("index={n}")]),
        Act::AdventureFace(b) => ("ChooseAdventureFace", vec![format!("creature={b}")]),
        Act::ModalFace(b) => ("ChooseModalFace", vec![format!("back_face={b}")]),
        Act::AlternativeCast(b) => ("ChooseAlternativeCast", vec![format!("type={}", if *b { "Alternative" } else { "Normal" })]),
        Act::CastVariant(n) => ("ChooseCastingVariant", vec![format!("index={n}")]),
        Act::Optional(b) => ("DecideOptionalEffect", vec![format!("accept={b}")]),
        Act::PayUnless(b) => ("PayUnlessCost", vec![format!("pay={b}")]),
        Act::UnlessBranch(None) => ("ChooseUnlessCostBranch", vec!["type=Decline".into()]),
        Act::UnlessBranch(Some(n)) => ("ChooseUnlessCostBranch", vec![format!("index={n}"), "type=Pay".into()]),
        Act::Unlock { room, right } => ("UnlockRoomDoor", vec![format!("door={}", if *right { "Right" } else { "Left" }), card(room)]),
        Act::FreeCast(c) => ("FreeCastWindowChoice", c.iter().map(card).collect()),
        Act::TopOrBottom(b) => ("ChooseTopOrBottom", vec![format!("top={b}")]),
        Act::Legend(id) => ("ChooseLegend", vec![card(id)]),
        Act::Damage { unblocked, to, trample } => {
            let mut parts = shares(to);
            parts.push("controller_damage=0".into());
            parts.push(format!("mode={}", if *unblocked { "AsThoughUnblocked" } else { "Normal" }));
            parts.push(format!("trample_damage={trample}"));
            ("AssignCombatDamage", parts)
        }
        Act::BlockerDamage(to) => ("AssignBlockerDamage", shares(to)),
        Act::Distribute(to) => ("DistributeAmong", to.iter().flat_map(|(t, n)| [tgt(t), format!("distribution={n}")]).collect()),
        Act::X(n) => ("ChooseX", vec![format!("value={n}")]),
        Act::ManaColor(c) => {
            let color = ["White", "Blue", "Black", "Red", "Green"].get(*c as usize).copied().unwrap_or("?");
            ("ChooseManaColor", vec![format!("data={color}"), "type=SingleColor".into(), "count=1".into()])
        }
        Act::Other(o) => {
            let mut parts = cards(&o.cards);
            parts.extend(o.values.iter().map(|v| match v {
                Val::Bool(k, b) => format!("{}={b}", k.0),
                Val::Num(k, n) => format!("{}={n}", k.0),
                Val::Text(k, t) => format!("{}={}", k.0, t.0),
            }));
            (o.kind.0, parts)
        }
    };
    if parts.is_empty() {
        return kind.to_string();
    }
    let mut text = format!("{kind}: {}", parts.join(", "));
    if text.len() > MOST {
        let end = (0..=MOST).rev().find(|&k| text.is_char_boundary(k)).unwrap_or(0);
        text.truncate(end);
        text.push('…');
    }
    text
}

/// Option `i` of a decision, also of a step ("Bear attacks", "Elf blocks Bear",
/// "Elf doesn't block", "Bear stays home", as `PlayGame::action_name`).
pub fn option(d: &Decision, i: usize) -> String {
    let Some(step) = &d.step else { return describe(&d.view, &d.view.options[i]) };
    let name = |id: engine::types::identifiers::ObjectId| d.view.obj(crate::steps::id(id)).map_or("?", |o| o.name.text);
    let x = step.asked().map_or("?", name);
    use engine::game::combat::AttackTarget as T;
    match step.options()[i] {
        To::Stay if step.is_block() => format!("{x} doesn't block"),
        To::Stay => format!("{x} stays home"),
        To::Attack(T::Player(_)) => format!("{x} attacks"),
        To::Attack(T::Planeswalker(t) | T::Battle(t)) => format!("{x} attacks {}", name(t)),
        To::Block(a) => format!("{x} blocks {}", name(a)),
        // The menu of whole attacks is phase's seat mode 5, which isn't played here.
        To::Steps => "attack one at a time".into(),
        To::Set(slot) => format!("attack set {slot}"),
    }
}

#[cfg(test)]
mod tests {
    use engine::types::actions::{AlternativeCastDecision, GameAction, MulliganChoice};
    use engine::types::game_state::{GameState, ManaChoice};
    use engine::types::identifiers::{CardId, ObjectId};
    use engine::types::mana::ManaType;
    use engine::types::player::PlayerId;

    use super::*;
    use crate::names::text;
    use crate::view::tests::empty;

    /// phase's own words for the same action, with the two differences taken out: no
    /// number of a card without its "#", and no card named twice in a row.
    fn phases(a: &GameAction) -> String {
        let mut s = mtg_room::trace::describe(&GameState::default(), a);
        for key in ["cards=", "Object=", "keep="] {
            s = s.replace(key, "#");
        }
        s.replace("#3, #3", "#3")
    }

    #[test]
    fn words_are_phases() {
        let (o, p, card_id) = (ObjectId(3), ObjectId(7), CardId(3));
        let (i, j) = (Id(3), Id(7));
        use engine::types::ability::TargetRef as T;
        let same: Vec<(GameAction, Act)> = vec![
            (GameAction::PassPriority, Act::Pass),
            (GameAction::PlayLand { object_id: o, card_id }, Act::PlayLand(i)),
            (GameAction::CastSpell { object_id: o, card_id, targets: vec![], payment_mode: Default::default() }, Act::Cast(i)),
            (GameAction::Foretell { object_id: o, card_id }, Act::Foretell(i)),
            (GameAction::ActivateAbility { source_id: o, ability_index: 2, payment_mode: Default::default() }, Act::Activate { source: i, index: 2 }),
            (GameAction::MulliganDecision { choice: MulliganChoice::Keep }, Act::Mulligan { again: false }),
            (GameAction::MulliganDecision { choice: MulliganChoice::Mulligan }, Act::Mulligan { again: true }),
            (GameAction::SelectCards { cards: vec![] }, Act::Select(vec![])),
            (GameAction::SelectCards { cards: vec![o, p] }, Act::Select(vec![i, j])),
            (GameAction::SelectTargets { targets: vec![T::Object(p), T::Player(PlayerId(1))] }, Act::Targets(vec![Tgt::Card(j), Tgt::Player(1)])),
            (GameAction::ChooseTarget { target: None }, Act::Target(None)),
            (GameAction::ChooseTarget { target: Some(T::Object(o)) }, Act::Target(Some(Tgt::Card(i)))),
            (GameAction::ChooseTarget { target: Some(T::Player(PlayerId(0))) }, Act::Target(Some(Tgt::Player(0)))),
            (GameAction::ChooseReplacement { index: 1 }, Act::Replacement(1)),
            (GameAction::OrderTriggers { order: vec![1, 0] }, Act::OrderTriggers(vec![1, 0])),
            (GameAction::CancelCast, Act::Cancel),
            (GameAction::CrewVehicle { vehicle_id: o, creature_ids: vec![] }, Act::Crew { of: i, with: None }),
            (GameAction::CrewVehicle { vehicle_id: o, creature_ids: vec![p] }, Act::Crew { of: i, with: Some(j) }),
            (GameAction::ActivateStation { spacecraft_id: o, creature_id: Some(p) }, Act::Station { of: i, with: Some(j) }),
            (GameAction::SaddleMount { mount_id: o, creature_ids: vec![p] }, Act::Saddle { of: i, with: Some(j) }),
            (GameAction::PlayFaceDown { object_id: o, card_id }, Act::FaceDown(i)),
            (GameAction::TurnFaceUp { object_id: o, x: Some(0) }, Act::TurnFaceUp(i)),
            (GameAction::ChooseStartingPlayer { player: PlayerId(1) }, Act::StartingPlayer(1)),
            (GameAction::ChooseOption { choice: "Black".into() }, Act::Named(text("Black"))),
            (GameAction::ChooseBranch { index: 1 }, Act::Branch(1)),
            (GameAction::SelectModes { indices: vec![0, 2] }, Act::Modes(vec![0, 2])),
            (GameAction::DecideOptionalCost { index: 1 }, Act::OptionalCost(1)),
            (GameAction::ChooseAdventureFace { creature: true }, Act::AdventureFace(true)),
            (GameAction::ChooseModalFace { back_face: false }, Act::ModalFace(false)),
            (GameAction::ChooseAlternativeCast { choice: AlternativeCastDecision::Normal }, Act::AlternativeCast(false)),
            (GameAction::ChooseAlternativeCast { choice: AlternativeCastDecision::Alternative }, Act::AlternativeCast(true)),
            (GameAction::ChooseCastingVariant { index: 1 }, Act::CastVariant(1)),
            (GameAction::DecideOptionalEffect { accept: true }, Act::Optional(true)),
            (GameAction::PayUnlessCost { pay: false }, Act::PayUnless(false)),
            (GameAction::UnlockRoomDoor { object_id: o, door: engine::game::game_object::RoomDoor::Left }, Act::Unlock { room: i, right: false }),
            (GameAction::ChooseTopOrBottom { top: true }, Act::TopOrBottom(true)),
            (GameAction::ChooseLegend { keep: o }, Act::Legend(i)),
            (GameAction::ChooseX { value: 4 }, Act::X(4)),
            (GameAction::ChooseManaColor { choice: ManaChoice::SingleColor(ManaType::Red), count: 1 }, Act::ManaColor(3)),
        ];
        for (theirs, ours) in same {
            assert_eq!(describe(&empty(), &ours), phases(&theirs), "{ours:?}");
        }
        // Here a card's number and an amount stand under one key.
        let split = GameAction::AssignCombatDamage { mode: Default::default(), assignments: vec![(o, 2), (p, 1)], trample_damage: 4, controller_damage: 0 };
        let ours = Act::Damage { unblocked: false, to: vec![(i, 2), (j, 1)], trample: 4 };
        assert_eq!(describe(&empty(), &ours), phases(&split).replace("assignments=3", "#3").replace("assignments=7", "#7"));
        let split = GameAction::AssignBlockerDamage { assignments: vec![(o, 2)] };
        assert_eq!(describe(&empty(), &Act::BlockerDamage(vec![(i, 2)])), phases(&split).replace("assignments=3", "#3"));
        let split = GameAction::DistributeAmong { distribution: vec![(T::Object(o), 2), (T::Player(PlayerId(1)), 1)] };
        assert_eq!(describe(&empty(), &Act::Distribute(vec![(Tgt::Card(i), 2), (Tgt::Player(1), 1)])), phases(&split));
    }

    #[test]
    fn long_texts_are_cut_as_on_phase() {
        let cards = |n| Act::Select((0..n).map(|k| Id(1000 + k)).collect());
        assert!(describe(&empty(), &cards(10)).ends_with("#1009"));
        let long = describe(&empty(), &cards(60));
        assert!(long.ends_with('…') && long.len() == MOST + '…'.len_utf8(), "{long}");
    }
}

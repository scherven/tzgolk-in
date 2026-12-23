//! A [`View`] from phase's state: for tests only. The encoder tests make views of
//! real phase games with it, and the reader tests compare it with
//! `from_aky::view` on the same position.
//!
//! It must not know anything of Antikythera, and copy phase's reading as
//! `play.rs`, `answers.rs`, `heuristic.rs`, `combat.rs` and `floor.rs` do it, field
//! by field.

use std::fmt::Write;
use std::sync::Arc;

use engine::ai_support::{candidate_actions, AiDecisionContract, BasicLegalityFilter, CandidateAction, CandidateFilter};
use engine::game::combat::{creature_cant_attack, AttackTarget};
use engine::game::filter_state_for_viewer;
use engine::game::game_object::{GameObject, RoomDoor};
use engine::game::mana_abilities::is_mana_source_ability;
use engine::game::object_reads::Reader;
use engine::types::ability::TargetRef;
use engine::types::actions::{AlternativeCastDecision, GameAction, MulliganChoice, UnlessCostBranch};
use engine::types::card_type::CoreType;
use engine::types::game_state::{CastPaymentMode, CombatDamageAssignmentMode, GameState, ManaChoice, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::keywords::Keyword;
use engine::types::mana::ManaType;
use engine::types::phase::Phase;
use engine::types::player::PlayerId;
use engine::types::zones::Zone as There;
use mtg_ai::combat::{self, Declaration, Prompt, To};
use mtg_ai::play::PlayDecision;
use mtg_room::vocab::BASICS;
use serde_json::Value;

use crate::act::{Act, Other, Tgt, Val};
use crate::names::{name, text, Name, HIDDEN};
use crate::steps::id;
use crate::view::{creature_order, Ask, Attacker, Combat, Declare, Entry, Id, Keys, Obj, Player, Split, Step, Types, View, Zone};
use crate::waiting::Waiting;

/// The view of a decision of phase's play layer: from its filtered state,
/// candidates, deck and hidden hand.
///
/// - Ids are phase's `ObjectId`s. The options stand in the order of the
///   candidates; at a step of a declaration `options` is empty and
///   `declare` filled as `Declaration::start` reads it.
/// - `CancelCast` and the like become their `Act`s though Antikythera never
///   offers them, so that phase's own decisions can be encoded whole.
/// - `order` by `view::creature_order`.
/// - A cast or activation whose payment mode isn't `Auto` ("AutoExceptSacrificialMana",
///   about 0.3% of the casts: a Treasure could pay) marks another text in its row.
///   Antikythera pays by itself, so no `Act` says it: `Err` "payment_mode: ...".
/// - `Err`: something the view can't hold, in words: a whole attack or block as an
///   option ("whole_declaration: ..."), a mana payment ("mana_payment: ..."), a
///   `WaitingFor` or action without a counterpart ("unknown: ...").
///   The text before the first ":" is the kind; the encoder check counts by it and
///   fails on a kind that isn't in `check::EXPECTED`.
pub fn view(d: &PlayDecision) -> Result<View, String> {
    let s = &*d.view;
    let me = d.me;
    let options = match &d.step {
        Some(_) => Vec::new(),
        None => d.candidates.iter().map(|c| act(s, &c.action)).collect::<Result<Vec<_>, _>>()?,
    };
    // Cards an option names are in the view wherever they are.
    let mut named: Vec<Id> = options.iter().flat_map(|a| a.named()).collect();
    named.sort();
    let mut objs = Vec::new();
    for o in s.objects.values() {
        let named = || named.binary_search(&id(o.id)).is_ok();
        let seen = match o.zone {
            There::Library => named(),
            There::Hand => o.owner == me || named(),
            There::Command if o.is_emblem => true,
            // Being made: not there yet. It is a token, so no count of cards misses it.
            There::Command if o.is_token => false,
            There::Command => return Err(format!("unknown: {} in the command zone", o.name)),
            There::Battlefield | There::Graveyard | There::Stack | There::Exile => true,
        };
        if seen {
            objs.push(object(s, o)?);
        }
    }
    objs.sort_by_key(|o| o.id);
    let mut players = [Player::default(); 2];
    for p in &s.players {
        *players.get_mut(usize::from(p.id.0)).ok_or("unknown: a third player")? = Player {
            life: p.life,
            poison: p.poison_counters,
            library: p.library.len() as u32,
            hand: p.hand.len() as u32,
            graveyard: p.graveyard.len() as u32,
        };
    }
    // `play.rs` goes through the hand's own list; a view has only the zones.
    let mut hand: Vec<Id> = s.players.iter().filter(|p| p.id == me).flat_map(|p| &p.hand).map(|o| id(*o)).collect();
    hand.sort();
    if !hand.iter().eq(objs.iter().filter(|o| o.zone == Zone::Hand && o.owner == me.0).map(|o| &o.id)) {
        return Err("unknown: the hand isn't what lies in the hand zone".into());
    }
    let known = |o: ObjectId| objs.binary_search_by_key(&id(o), |x| x.id).is_ok();
    let stack = s.stack.iter().map(|e| Entry {
        controller: e.controller.0,
        source: Some(e.source_id).filter(|o| known(*o)).map(id),
        name: s.objects.get(&e.source_id).map(|o| name(&o.name)),
    });
    let mut opp_hand: Vec<Name> = d.hidden_opp_hand.iter().map(|n| name(n)).collect();
    opp_hand.sort_by_key(|n| n.text);
    Ok(View {
        me: me.0,
        turn: s.turn_number,
        active: s.active_player.0,
        step: step(s.phase),
        players,
        order: creature_order(&objs),
        stack: stack.collect(),
        combat: s.combat.as_ref().map(combat_of),
        ask: ask(s, me)?,
        options,
        declare: d.step.as_ref().map(|d| declare(d.prompt())).transpose()?,
        deck: crate::from_aky::deck(&d.deck),
        opp_hand,
        objs,
    })
}

/// The view of a position itself, for the reader tests: at the open question of
/// `state`, whose options are the ones phase's play layer lists there for a seat
/// asked in steps (`play.rs`, `issue`: those phase finds legal, sorted; targets of a
/// spell unchecked; at `AssignCombatDamage` with `combat::more_splits`). It filters
/// `state` for the seat asked.
pub fn position(state: &GameState, me: PlayerId, deck: &[String]) -> Result<View, String> {
    view(&asked(state, me, deck)?)
}

/// The decision [`position`] makes its view of.
pub fn asked(state: &GameState, me: PlayerId, deck: &[String]) -> Result<PlayDecision, String> {
    let players = [PlayerId(0), PlayerId(1)].into_iter().collect();
    let (owner, actor) = phase_ai::auto_play::eligible_ai_decision(state, &players).ok_or("unknown: nobody is asked")?;
    if actor != me {
        return Err(format!("unknown: seat {} is asked, not {}", actor.0, me.0));
    }
    let mut candidates: Vec<CandidateAction> = if matches!(state.waiting_for, WaitingFor::TargetSelection { .. }) {
        let state = &*engine::ai_support::ai_decision_state(state);
        let mut list = candidate_actions(state);
        list.retain(|c| c.metadata.semantic_owner.is_none_or(|o| o == owner) && BasicLegalityFilter.accept(state, c));
        list.sort_by(|a, b| a.action.cmp_stable(&b.action));
        list
    } else {
        AiDecisionContract::issue(state, owner).candidates
    };
    candidates.extend(combat::more_splits(state));
    let opp = PlayerId(1 - me.0);
    let hand = state.players.iter().filter(|p| p.id == opp).flat_map(|p| &p.hand).filter_map(|o| state.objects.get(o)).map(|o| o.name.clone()).collect();
    let mut d = PlayDecision::new(filter_state_for_viewer(state, me), me, candidates, Arc::new(deck.to_vec()), Vec::new(), hand);
    d.mode = combat::STEPS;
    if let Some(step) = Declaration::start(&d.view, me) {
        d.step_to(step);
    }
    Ok(d)
}

fn step(p: Phase) -> Step {
    match p {
        Phase::Untap => Step::Untap,
        Phase::Upkeep => Step::Upkeep,
        Phase::Draw => Step::Draw,
        Phase::PreCombatMain => Step::PreCombatMain,
        Phase::BeginCombat => Step::BeginCombat,
        Phase::DeclareAttackers => Step::DeclareAttackers,
        Phase::DeclareBlockers => Step::DeclareBlockers,
        Phase::CombatDamage => Step::CombatDamage,
        Phase::EndCombat => Step::EndCombat,
        Phase::PostCombatMain => Step::PostCombatMain,
        Phase::End => Step::End,
        Phase::Cleanup => Step::Cleanup,
    }
}

/// Keywords a card can be used by from the graveyard or exile (`floor.rs`,
/// `can_answer`): the beginnings of their names.
const ELSEWHERE: [&str; 15] =
    ["Flashback", "Escape", "JumpStart", "Aftermath", "Disturb", "Retrace", "Harmonize", "Mayhem", "Plot", "Foretell", "Embalm", "Eternalize", "Unearth", "Encore", "Scavenge"];

/// One object of the filtered state.
fn object(s: &GameState, o: &GameObject) -> Result<Obj, String> {
    let on = o.zone == There::Battlefield;
    let types = o.card_types.core_types.iter().fold(0, |t, c| {
        t | match c {
            CoreType::Land => Types::LAND,
            CoreType::Creature => Types::CREATURE,
            CoreType::Artifact => Types::ARTIFACT,
            CoreType::Enchantment => Types::ENCHANTMENT,
            CoreType::Planeswalker => Types::PLANESWALKER,
            CoreType::Instant => Types::INSTANT,
            CoreType::Sorcery => Types::SORCERY,
            CoreType::Battle => Types::BATTLE,
            _ => 0,
        }
    });
    let keys = o.keywords.iter().fold(0, |t, k| {
        t | match k {
            Keyword::Flying => Keys::FLYING,
            Keyword::FirstStrike => Keys::FIRST_STRIKE,
            Keyword::DoubleStrike => Keys::DOUBLE_STRIKE,
            Keyword::Deathtouch => Keys::DEATHTOUCH,
            Keyword::Lifelink => Keys::LIFELINK,
            Keyword::Vigilance => Keys::VIGILANCE,
            Keyword::Trample => Keys::TRAMPLE,
            Keyword::Reach => Keys::REACH,
            Keyword::Indestructible => Keys::INDESTRUCTIBLE,
            Keyword::Defender => Keys::DEFENDER,
            Keyword::Menace => Keys::MENACE,
            Keyword::Infect => Keys::INFECT,
            Keyword::Flash => Keys::FLASH,
            _ => 0,
        }
    });
    let subtype = |t: &str| o.card_types.subtypes.iter().any(|s| s == t);
    // A basic land's name is its type too.
    let basics = BASICS.iter().enumerate().filter(|(_, b)| o.name == **b || subtype(b)).map(|(k, _)| 1 << k).sum();
    let elsewhere = || {
        o.abilities.iter().any(|a| a.activation_zone.is_some())
            || o.keywords.iter().any(|k| {
                let k = format!("{k:?}");
                ELSEWHERE.iter().any(|x| k.starts_with(x))
            })
    };
    let off = matches!(o.zone, There::Graveyard | There::Exile);
    let land = types & Types::LAND != 0;
    Ok(Obj {
        id: id(o.id),
        name: name(&o.name),
        zone: match o.zone {
            There::Library => Zone::Library,
            There::Hand => Zone::Hand,
            There::Battlefield => Zone::Battlefield,
            There::Graveyard => Zone::Graveyard,
            There::Stack => Zone::Stack,
            There::Exile => Zone::Exile,
            There::Command => Zone::Command,
        },
        owner: o.owner.0,
        controller: o.controller.0,
        types: Types(types),
        keys: Keys(keys),
        basics,
        aura: subtype("Aura"),
        power: o.power(Reader::Outside).unwrap_or(0),
        toughness: o.toughness(Reader::Outside).unwrap_or(0),
        damage: o.damage_marked(Reader::Outside),
        loyalty: if on && types & Types::PLANESWALKER != 0 { o.loyalty(Reader::Outside).unwrap_or(0) } else { 0 },
        counters: o.counters(Reader::Outside).values().sum(),
        attachments: o.attachments.len() as u32,
        mana_value: o.mana_cost.mana_value(),
        tapped: on && o.tapped,
        sick: on && o.summoning_sick,
        token: o.is_token,
        face_down: o.face_down,
        fight_trigger: combat::Fighter::new(o).triggers,
        pinned: on && types & Types::CREATURE != 0 && creature_cant_attack(s, o.id),
        activates: on && o.abilities.iter().any(|a| !is_mana_source_ability(a)),
        rule: on
            && (o.static_definitions.iter_unchecked().next().is_some()
                || !land && (o.replacement_definitions.iter_unchecked().next().is_some() || o.trigger_definitions.iter_unchecked().next().is_some())),
        usable_there: off && o.name != HIDDEN && elsewhere(),
        permitted: o.zone == There::Exile && !o.casting_permissions.is_empty(),
    })
}

fn at(t: &AttackTarget) -> Option<Id> {
    match t {
        AttackTarget::Player(_) => None,
        AttackTarget::Planeswalker(p) | AttackTarget::Battle(p) => Some(id(*p)),
    }
}

fn ascending(ids: impl Iterator<Item = ObjectId>) -> Vec<Id> {
    let mut ids: Vec<Id> = ids.map(id).collect();
    ids.sort();
    ids
}

fn combat_of(c: &engine::game::combat::CombatState) -> Combat {
    let mut attackers: Vec<Attacker> = c
        .attackers
        .iter()
        .map(|a| Attacker {
            id: id(a.object_id),
            at: at(&a.attack_target),
            blocked: a.blocked,
            blockers: ascending(c.blocker_assignments.get(&a.object_id).into_iter().flatten().copied()),
        })
        .collect();
    attackers.sort_by_key(|a| a.id);
    let blocks_declared = !attackers.is_empty() && !c.blockers_declared_by.is_empty();
    Combat { attackers, blockers: ascending(c.blocker_to_attacker.keys().copied()), blocks_declared }
}

/// The declaration's fixed parts, as `Declaration::start` has read them.
fn declare(p: &Prompt) -> Result<Declare, String> {
    let ask = |t: &To| match t {
        To::Attack(t) => at(t),
        To::Block(a) => Some(id(*a)),
        To::Stay | To::Steps | To::Set(_) => unreachable!("a prompt lists what a creature may do besides staying"),
    };
    let mut needs: Vec<(Id, u32)> = p.needs.iter().filter(|(_, n)| **n != 1).map(|(a, n)| (id(*a), *n)).collect();
    needs.sort();
    if needs.iter().any(|n| n.1 == 0) {
        return Err("unknown: an attacker that takes no blocker to block".into());
    }
    Ok(Declare {
        blocking: p.blocking,
        asks: p.asks.iter().map(|(x, to)| (id(*x), to.iter().map(ask).collect())).collect(),
        stops_mine: p.stops_mine.clone(),
        stops_theirs: p.stops_theirs.clone(),
        needs,
    })
}

/// The name of an enum's variant: what `{:?}` begins with. Stops there, since the
/// rest of a question can be long.
fn head(w: &WaitingFor) -> String {
    struct Head(String);
    impl Write for Head {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            let end = s.find(['(', ' ', '{']);
            self.0.push_str(&s[..end.unwrap_or(s.len())]);
            if end.is_some() { Err(std::fmt::Error) } else { Ok(()) }
        }
    }
    let mut out = Head(String::new());
    let _ = write!(out, "{w:?}"); // the error only says that the name has ended
    out.0
}

fn ask(s: &GameState, me: PlayerId) -> Result<Ask, String> {
    let head = head(&s.waiting_for);
    let waiting = Waiting::of(&head).ok_or_else(|| format!("unknown: question {head}"))?;
    let (mut before, mut mulligans, mut split) = (None, 0, None);
    match &s.waiting_for {
        WaitingFor::TargetSelection { selection, .. } => {
            let creature = |t: &TargetRef| match t {
                TargetRef::Object(o) => s.objects.get(o).filter(|o| o.card_types.core_types.contains(&CoreType::Creature)).map(|o| id(o.id)),
                TargetRef::Player(_) => None,
            };
            before = selection.selected_slots.iter().flatten().filter_map(creature).last();
        }
        WaitingFor::MulliganDecision { pending, free_first_mulligan, .. } => {
            if *free_first_mulligan {
                return Err("unknown: the first mulligan is free".into());
            }
            mulligans = pending.iter().find(|e| e.player == me).map_or(0, |e| e.mulligan_count.into());
        }
        WaitingFor::AssignCombatDamage { attacker_id, total_damage, blockers, .. } => {
            split = Some(Split { source: id(*attacker_id), power: *total_damage, slots: blockers.iter().map(|b| (id(b.blocker_id), b.lethal_minimum)).collect() });
        }
        WaitingFor::AssignBlockerDamage { blocker_id, total_damage, attackers, .. } => {
            let touch = s.objects.get(blocker_id).is_some_and(|o| o.has_keyword(&Keyword::Deathtouch));
            let lethal = |a: &ObjectId| {
                let left = s.objects.get(a).map_or(0, |o| o.toughness(Reader::Outside).unwrap_or(0) - o.damage_marked(Reader::Outside) as i32).max(0) as u32;
                if touch { left.min(1) } else { left }
            };
            split = Some(Split { source: id(*blocker_id), power: *total_damage, slots: attackers.iter().map(|a| (id(*a), lethal(a))).collect() });
        }
        _ => {}
    }
    if split.as_ref().is_some_and(|s| !s.slots.windows(2).all(|w| w[0].0 < w[1].0)) {
        return Err("unknown: damage is split in another order than by number".into());
    }
    Ok(Ask { waiting, before, mulligans, split })
}

fn tgt(t: &TargetRef) -> Tgt {
    match t {
        TargetRef::Object(o) => Tgt::Card(id(*o)),
        TargetRef::Player(p) => Tgt::Player(p.0),
    }
}

fn number(n: usize) -> Result<u32, String> {
    u32::try_from(n).map_err(|_| format!("unknown: the number {n}"))
}

/// phase's action as an [`Act`]. An action without a variant becomes `Act::Other`
/// with what `answers::answer` would mark. `Err` as for [`view`]: a whole attack or
/// block, a payment mode, a crew of several creatures at once.
pub fn act(_state: &GameState, action: &GameAction) -> Result<Act, String> {
    // phase writes a card number that isn't the object's own as a plain number.
    let own = |o: ObjectId, card: u64| if card == o.0 { Ok(id(o)) } else { Err(format!("unknown: card number {card} of object {}", o.0)) };
    let auto = |m: &CastPaymentMode| if m.is_auto() { Ok(()) } else { Err(format!("payment_mode: {m:?}")) };
    let one = |l: &[ObjectId]| match l {
        [] => Ok(None),
        [o] => Ok(Some(id(*o))),
        _ => Err(format!("crew: {} creatures at once", l.len())),
    };
    let numbers = |l: &[usize]| l.iter().map(|n| number(*n)).collect::<Result<Vec<_>, _>>();
    Ok(match action {
        GameAction::DeclareAttackers { attacks, .. } => return Err(format!("whole_declaration: {} attackers", attacks.len())),
        GameAction::DeclareBlockers { assignments } => return Err(format!("whole_declaration: {} blockers", assignments.len())),
        GameAction::TapLandForMana { .. }
        | GameAction::ActivateManaSource { .. }
        | GameAction::SpendPoolMana { .. }
        | GameAction::UntapLandForMana { .. }
        | GameAction::UnspendPoolMana { .. }
        | GameAction::BackToManaPayment => return Err(format!("mana_payment: {}", kind(action)?.0)),
        GameAction::PassPriority => Act::Pass,
        GameAction::PlayLand { object_id, card_id } => Act::PlayLand(own(*object_id, card_id.0)?),
        GameAction::CastSpell { object_id, card_id, targets, payment_mode } => {
            auto(payment_mode)?;
            if !targets.is_empty() {
                return Err("unknown: a cast with its targets".into());
            }
            Act::Cast(own(*object_id, card_id.0)?)
        }
        GameAction::Foretell { object_id, card_id } => Act::Foretell(own(*object_id, card_id.0)?),
        GameAction::ActivateAbility { source_id, ability_index, payment_mode } => {
            auto(payment_mode)?;
            Act::Activate { source: id(*source_id), index: number(*ability_index)? }
        }
        GameAction::MulliganDecision { choice: MulliganChoice::Keep } => Act::Mulligan { again: false },
        GameAction::MulliganDecision { choice: MulliganChoice::Mulligan } => Act::Mulligan { again: true },
        GameAction::SelectCards { cards } => Act::Select(cards.iter().map(|o| id(*o)).collect()),
        GameAction::SelectTargets { targets } => Act::Targets(targets.iter().map(tgt).collect()),
        GameAction::ChooseTarget { target } => Act::Target(target.as_ref().map(tgt)),
        GameAction::ChooseReplacement { index } => Act::Replacement(number(*index)?),
        GameAction::OrderTriggers { order } => Act::OrderTriggers(numbers(order)?),
        GameAction::CancelCast => Act::Cancel,
        GameAction::CrewVehicle { vehicle_id, creature_ids } => Act::Crew { of: id(*vehicle_id), with: one(creature_ids)? },
        GameAction::ActivateStation { spacecraft_id, creature_id } => Act::Station { of: id(*spacecraft_id), with: creature_id.map(id) },
        GameAction::SaddleMount { mount_id, creature_ids } => Act::Saddle { of: id(*mount_id), with: one(creature_ids)? },
        GameAction::PlayFaceDown { object_id, card_id } => Act::FaceDown(own(*object_id, card_id.0)?),
        GameAction::TurnFaceUp { object_id, x: Some(0) } => Act::TurnFaceUp(id(*object_id)),
        GameAction::ChooseStartingPlayer { player } => Act::StartingPlayer(player.0),
        GameAction::ChooseOption { choice } => Act::Named(text(choice)),
        GameAction::ChooseBranch { index } => Act::Branch(number(*index)?),
        GameAction::SelectModes { indices } => Act::Modes(numbers(indices)?),
        GameAction::DecideOptionalCost { index } => Act::OptionalCost(number(*index)?),
        GameAction::ChooseAdventureFace { creature } => Act::AdventureFace(*creature),
        GameAction::ChooseModalFace { back_face } => Act::ModalFace(*back_face),
        GameAction::ChooseAlternativeCast { choice: AlternativeCastDecision::Normal } => Act::AlternativeCast(false),
        GameAction::ChooseAlternativeCast { choice: AlternativeCastDecision::Alternative } => Act::AlternativeCast(true),
        GameAction::ChooseCastingVariant { index } => Act::CastVariant(number(*index)?),
        GameAction::DecideOptionalEffect { accept } => Act::Optional(*accept),
        GameAction::PayUnlessCost { pay } => Act::PayUnless(*pay),
        GameAction::ChooseUnlessCostBranch { choice: UnlessCostBranch::Decline } => Act::UnlessBranch(None),
        GameAction::ChooseUnlessCostBranch { choice: UnlessCostBranch::Pay { index } } => Act::UnlessBranch(Some(number(*index)?)),
        GameAction::UnlockRoomDoor { object_id, door } => Act::Unlock { room: id(*object_id), right: matches!(door, RoomDoor::Right) },
        GameAction::FreeCastWindowChoice { selection } => Act::FreeCast(selection.map(id)),
        GameAction::ChooseTopOrBottom { top } => Act::TopOrBottom(*top),
        GameAction::ChooseLegend { keep } => Act::Legend(id(*keep)),
        GameAction::AssignCombatDamage { mode, assignments, trample_damage, controller_damage: 0 } => Act::Damage {
            unblocked: *mode == CombatDamageAssignmentMode::AsThoughUnblocked,
            to: assignments.iter().map(|(o, n)| (id(*o), *n)).collect(),
            trample: *trample_damage,
        },
        GameAction::AssignBlockerDamage { assignments } => Act::BlockerDamage(assignments.iter().map(|(o, n)| (id(*o), *n)).collect()),
        GameAction::DistributeAmong { distribution } => Act::Distribute(distribution.iter().map(|(t, n)| (tgt(t), *n)).collect()),
        GameAction::ChooseX { value } => Act::X(*value),
        GameAction::ChooseManaColor { choice: ManaChoice::SingleColor(c), count: 1 } if *c != ManaType::Colorless => Act::ManaColor(match c {
            ManaType::White => 0,
            ManaType::Blue => 1,
            ManaType::Black => 2,
            ManaType::Red => 3,
            _ => 4,
        }),
        _ => other(action)?,
    })
}

/// The action as phase's inputs see it: JSON, {"type": its name, "data": {...}}.
fn json(action: &GameAction) -> Result<Value, String> {
    serde_json::to_value(action).map_err(|e| format!("unknown: {e}"))
}

fn kind(action: &GameAction) -> Result<crate::names::Text, String> {
    json(action)?["type"].as_str().map(text).ok_or_else(|| "unknown: an action without a type".into())
}

fn other(action: &GameAction) -> Result<Act, String> {
    let cards: Vec<Id> = action.related_object_ids().into_iter().map(id).collect();
    let mut values = Vec::new();
    // The type itself is the kind.
    if let Some((_, data)) = json(action)?.as_object().into_iter().flatten().find(|(k, _)| *k == "data") {
        plain(data, "data", &cards, &mut values);
    }
    Ok(Act::Other(Box::new(Other { kind: kind(action)?, cards, values, mana: false })))
}

/// The plain values in `v`, each with the key it stands under (`answers.rs`, `values`).
/// A number that is the id of a card named is one, and not kept.
fn plain(v: &Value, at: &str, cards: &[Id], out: &mut Vec<Val>) {
    match v {
        Value::Object(m) => m.iter().for_each(|(k, v)| plain(v, k, cards, out)),
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| match v {
            Value::Number(_) if at == "order" => plain(v, &format!("order{i}"), cards, out),
            _ => plain(v, at, cards, out),
        }),
        Value::Bool(b) => out.push(Val::Bool(text(at), *b)),
        Value::Number(n) => {
            let n = n.as_i64().unwrap_or(0);
            if crate::answers::is_index(at) || !cards.iter().any(|c| i64::from(c.0) == n) {
                out.push(Val::Num(text(at), n));
            }
        }
        Value::String(s) => out.push(Val::Text(text(at), text(s))),
        Value::Null => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::empty;
    use engine::types::identifiers::CardId;

    /// Every kind of action: our value bytes are those of phase's own code.
    #[test]
    fn values_are_phases_for_every_action() {
        let (o, p, card_id) = (ObjectId(3), ObjectId(5), CardId(3));
        let state = GameState::default();
        let list = [
            GameAction::PassPriority,
            GameAction::PlayLand { object_id: o, card_id },
            GameAction::CastSpell { object_id: o, card_id, targets: vec![], payment_mode: Default::default() },
            GameAction::Foretell { object_id: o, card_id },
            GameAction::ActivateAbility { source_id: o, ability_index: 3, payment_mode: Default::default() },
            GameAction::MulliganDecision { choice: MulliganChoice::Keep },
            GameAction::MulliganDecision { choice: MulliganChoice::Mulligan },
            GameAction::MulliganDecision { choice: MulliganChoice::FreeReveal },
            GameAction::SelectCards { cards: vec![] },
            GameAction::SelectCards { cards: vec![p, o] },
            GameAction::SelectTargets { targets: vec![TargetRef::Object(o), TargetRef::Player(PlayerId(1)), TargetRef::Player(PlayerId(0))] },
            GameAction::ChooseTarget { target: None },
            GameAction::ChooseTarget { target: Some(TargetRef::Object(o)) },
            GameAction::ChooseTarget { target: Some(TargetRef::Player(PlayerId(1))) },
            GameAction::ChooseReplacement { index: 1 },
            GameAction::OrderTriggers { order: vec![2, 0, 1] },
            GameAction::CancelCast,
            GameAction::CrewVehicle { vehicle_id: o, creature_ids: vec![] },
            GameAction::CrewVehicle { vehicle_id: o, creature_ids: vec![p] },
            GameAction::ActivateStation { spacecraft_id: o, creature_id: None },
            GameAction::ActivateStation { spacecraft_id: o, creature_id: Some(p) },
            GameAction::SaddleMount { mount_id: o, creature_ids: vec![p] },
            GameAction::PlayFaceDown { object_id: o, card_id },
            GameAction::TurnFaceUp { object_id: o, x: Some(0) },
            GameAction::ChooseStartingPlayer { player: PlayerId(1) },
            GameAction::ChooseOption { choice: "Black".into() },
            GameAction::ChooseBranch { index: 1 },
            GameAction::SelectModes { indices: vec![0, 2] },
            GameAction::DecideOptionalCost { index: 1 },
            GameAction::ChooseAdventureFace { creature: true },
            GameAction::ChooseModalFace { back_face: false },
            GameAction::ChooseAlternativeCast { choice: AlternativeCastDecision::Normal },
            GameAction::ChooseAlternativeCast { choice: AlternativeCastDecision::Alternative },
            GameAction::ChooseCastingVariant { index: 1 },
            GameAction::DecideOptionalEffect { accept: true },
            GameAction::DecideOptionalEffect { accept: false },
            GameAction::PayUnlessCost { pay: true },
            GameAction::PayUnlessCost { pay: false },
            GameAction::ChooseUnlessCostBranch { choice: UnlessCostBranch::Decline },
            GameAction::ChooseUnlessCostBranch { choice: UnlessCostBranch::Pay { index: 1 } },
            GameAction::UnlockRoomDoor { object_id: o, door: RoomDoor::Left },
            GameAction::UnlockRoomDoor { object_id: o, door: RoomDoor::Right },
            GameAction::FreeCastWindowChoice { selection: None },
            GameAction::FreeCastWindowChoice { selection: Some(o) },
            GameAction::ChooseTopOrBottom { top: true },
            GameAction::ChooseTopOrBottom { top: false },
            GameAction::ChooseLegend { keep: o },
            // 3 and 5 are numbers of cards named: phase drops the 3 and the 5 damage.
            GameAction::AssignCombatDamage { mode: Default::default(), assignments: vec![(o, 3), (p, 2)], trample_damage: 5, controller_damage: 0 },
            GameAction::AssignCombatDamage { mode: CombatDamageAssignmentMode::AsThoughUnblocked, assignments: vec![], trample_damage: 0, controller_damage: 0 },
            GameAction::AssignBlockerDamage { assignments: vec![(o, 1), (p, 5)] },
            GameAction::DistributeAmong { distribution: vec![(TargetRef::Object(o), 2), (TargetRef::Object(p), 3), (TargetRef::Player(PlayerId(1)), 1)] },
            GameAction::ChooseX { value: 3 },
            GameAction::ChooseManaColor { choice: ManaChoice::SingleColor(ManaType::White), count: 1 },
            GameAction::ChooseManaColor { choice: ManaChoice::SingleColor(ManaType::Blue), count: 1 },
            GameAction::ChooseManaColor { choice: ManaChoice::SingleColor(ManaType::Black), count: 1 },
            GameAction::ChooseManaColor { choice: ManaChoice::SingleColor(ManaType::Red), count: 1 },
            GameAction::ChooseManaColor { choice: ManaChoice::SingleColor(ManaType::Green), count: 1 },
            GameAction::ChooseManaColor { choice: ManaChoice::SingleColor(ManaType::Colorless), count: 1 },
            GameAction::ChooseManaColor { choice: ManaChoice::Combination(vec![ManaType::Red, ManaType::Green]), count: 2 },
            // Without a variant of their own.
            GameAction::KeepAllCopyTargets,
            GameAction::Transform { object_id: o },
            GameAction::Equip { equipment_id: o, target_id: p },
            GameAction::OrderCostReductions { order: vec![1, 0], hybrid_announcement: vec![] },
            GameAction::SubmitPayAmount { amount: 4 },
            GameAction::PayCombatTax { accept: false },
            GameAction::CascadeChoice { choice: engine::types::actions::CastChoice::Decline },
            GameAction::ChoosePermanentTypeSlot { slot: CoreType::Creature },
        ];
        for a in &list {
            let ours = act(&state, a).unwrap_or_else(|e| panic!("{a:?}: {e}"));
            let named = a.related_object_ids();
            let ids: Vec<Id> = named.iter().map(|o| id(*o)).collect();
            assert_eq!(ours.named().as_slice(), ids, "{a:?}");
            let theirs = mtg_ai::answers::answer(&state, PlayerId(0), a, &named, false);
            assert_eq!(crate::answers::answer(&empty(), Some(&ours), &ids, true), theirs, "{a:?} {:?}", crate::answers::values(&ours));
        }
    }

    #[test]
    fn what_a_view_cant_hold_has_a_name() {
        let (o, card_id) = (ObjectId(3), CardId(3));
        let kind = |a: GameAction| act(&GameState::default(), &a).unwrap_err().split(':').next().expect("a kind").to_string();
        assert_eq!(kind(GameAction::DeclareBlockers { assignments: vec![] }), "whole_declaration");
        assert_eq!(kind(GameAction::CastSpell { object_id: o, card_id, targets: vec![], payment_mode: CastPaymentMode::AutoExceptSacrificialMana }), "payment_mode");
        assert_eq!(kind(GameAction::BackToManaPayment), "mana_payment");
        assert_eq!(kind(GameAction::CrewVehicle { vehicle_id: o, creature_ids: vec![o, ObjectId(4)] }), "crew");
        assert_eq!(kind(GameAction::PlayLand { object_id: o, card_id: CardId(9) }), "unknown");
    }

    #[test]
    fn the_question_is_named_without_its_text() {
        assert_eq!(head(&WaitingFor::Priority { player: PlayerId(0) }), "Priority");
        assert_eq!(ask(&GameState::default(), PlayerId(0)).expect("a question").waiting, Waiting::Priority);
    }
}

//! phase's decisions with their position changed at random, for `check encoder`: what
//! games never or seldom show (life below -20, a hundred creatures, a face-down card,
//! damage on a card in exile, a tapped card in a graveyard) must be encoded as phase
//! does too. The rules don't hold in such a position; the encoders only read it.

use engine::ai_support::{ActionMetadata, CandidateAction, TacticalClass};
use engine::game::combat::{AttackTarget, AttackerInfo};
use engine::game::game_object::GameObject;
use engine::game::object_reads::Reader;
use engine::types::ability::TargetRef;
use engine::types::actions::{AlternativeCastDecision, GameAction, MulliganChoice, UnlessCostBranch};
use engine::types::card_type::CoreType;
use engine::types::counter::CounterType;
use engine::types::game_state::{CombatDamageAssignmentMode, DamageSlot, GameState, ManaChoice, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::keywords::Keyword;
use engine::types::mana::{ManaCost, ManaType};
use engine::types::phase::Phase;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use mtg_ai::combat::{Declaration, FLOOR};
use mtg_ai::ctx::ctx;
use mtg_ai::floor::Why;
use mtg_ai::play::PlayDecision;
use rand08::rngs::SmallRng;
use rand08::Rng;

use crate::names::HIDDEN;

/// One of `of`.
fn pick<T: Clone>(of: &[T], rng: &mut SmallRng) -> T {
    of[rng.gen_range(0..of.len())].clone()
}

/// A number as games have it, or one at an edge of a byte.
fn size(rng: &mut SmallRng) -> i32 {
    match rng.gen_range(0..8) {
        0 => rng.gen_range(-30..0),
        1 => pick(&[0, 1, 5, 6, 235, 236, 254, 255, 256, 300, 70_000], rng),
        _ => rng.gen_range(0..12),
    }
}

fn name(rng: &mut SmallRng) -> String {
    match rng.gen_range(0..8) {
        0 => HIDDEN.into(),
        1 => "No Such Card".into(),
        2 => "No Such Card // Nor This".into(),
        3 => pick(&["Plains", "Island", "Swamp", "Mountain", "Forest", ""], rng).into(),
        _ => pick(&ctx().vocab.names, rng),
    }
}

/// The keywords any input reads, and some that none does.
const KEYWORDS: [Keyword; 17] = [
    Keyword::Flying, Keyword::FirstStrike, Keyword::DoubleStrike, Keyword::Deathtouch, Keyword::Lifelink, Keyword::Vigilance, Keyword::Trample, Keyword::Reach,
    Keyword::Indestructible, Keyword::Defender, Keyword::Menace, Keyword::Infect, Keyword::Flash, Keyword::Haste, Keyword::Hexproof, Keyword::Fear, Keyword::TrampleOverPlaneswalkers,
];
const TYPES: [CoreType; 8] =
    [CoreType::Land, CoreType::Creature, CoreType::Artifact, CoreType::Enchantment, CoreType::Planeswalker, CoreType::Instant, CoreType::Sorcery, CoreType::Battle];
const SUBTYPES: [&str; 7] = ["Plains", "Island", "Swamp", "Mountain", "Forest", "Aura", "Elf"];

/// Puts it in if it isn't there, else takes it out.
fn flip<T: PartialEq>(list: &mut Vec<T>, x: T) {
    match list.iter().position(|y| *y == x) {
        Some(i) => drop(list.remove(i)),
        None => list.push(x),
    }
}

/// Changes one thing about a card. `stays`: it is asked about, attacks or is dealt damage,
/// so it must stay a creature of its controller on the battlefield.
fn change(o: &mut GameObject, stays: bool, ids: &[ObjectId], rng: &mut SmallRng) {
    let seat = PlayerId(rng.gen_range(0..2));
    let on = o.zone == Zone::Battlefield;
    match rng.gen_range(0..22) {
        0 | 1 => o.set_power(rng.gen_bool(0.9).then(|| size(rng))),
        2 | 3 => o.set_toughness((stays || rng.gen_bool(0.9)).then(|| size(rng))),
        4 => o.set_damage_marked(size(rng).unsigned_abs()),
        5 => drop(o.counters_mut(Reader::Outside).insert(pick(&[CounterType::Plus1Plus1, CounterType::Loyalty, CounterType::Stun], rng), size(rng).unsigned_abs())),
        6 => o.set_loyalty(rng.gen_bool(0.9).then(|| size(rng).unsigned_abs())),
        7 => o.tapped = !o.tapped,
        8 => o.summoning_sick = !o.summoning_sick,
        9 => o.is_token = !o.is_token,
        10 | 11 => o.name = name(rng),
        12 => o.face_down = !o.face_down,
        13 if !stays => o.controller = seat,
        // The hand and the libraries are lists of their own: they must agree.
        14 if !matches!(o.zone, Zone::Hand | Zone::Library) => o.owner = seat,
        15 | 16 => {
            let t = pick(&TYPES, rng);
            if !(stays && t == CoreType::Creature) {
                flip(&mut o.card_types.core_types, t);
            }
        }
        17 => flip(&mut o.card_types.subtypes, pick(&SUBTYPES, rng).to_string()),
        18 | 19 => flip(&mut o.keywords, pick(&KEYWORDS, rng)),
        20 => o.attachments = (0..pick(&[1, 2, 3, 300], rng)).map(|_| pick(ids, rng)).collect(),
        21 if on && !stays => o.zone = pick(&[Zone::Graveyard, Zone::Exile], rng),
        21 => o.mana_cost = pick(&[ManaCost::NoCost, ManaCost::Cost { shards: vec![], generic: size(rng).unsigned_abs() }], rng),
        _ => {}
    }
}

/// Creatures that attack, whom, blocked or not, and by whom.
fn fight(s: &mut GameState, defending: PlayerId, rng: &mut SmallRng) {
    let on: Vec<ObjectId> = s.objects.values().filter(|o| o.zone == Zone::Battlefield).map(|o| o.id).collect();
    if on.is_empty() {
        return;
    }
    let mut c = s.combat.take().unwrap_or_default();
    if rng.gen_bool(0.7) {
        for _ in 0..rng.gen_range(1..5) {
            let x = pick(&on, rng);
            if c.attackers.iter().all(|a| a.object_id != x) {
                c.attackers.push(AttackerInfo::new(x, AttackTarget::Player(defending), defending));
            }
        }
    }
    for a in &mut c.attackers {
        a.blocked ^= rng.gen_bool(0.3);
        if rng.gen_bool(0.3) {
            let at = pick(&on, rng);
            a.attack_target = if rng.gen_bool(0.2) { AttackTarget::Battle(at) } else { AttackTarget::Planeswalker(at) };
        }
        if rng.gen_bool(0.4) {
            let mut by: Vec<ObjectId> = (0..rng.gen_range(0..4)).map(|_| pick(&on, rng)).collect();
            by.sort();
            by.dedup();
            // In any order: a view has them sorted.
            let k = rng.gen_range(0..by.len().max(1));
            by.rotate_left(k);
            by.iter().for_each(|b| drop(c.blocker_to_attacker.insert(*b, vec![a.object_id])));
            c.blocker_assignments.insert(a.object_id, by);
        }
    }
    if rng.gen_bool(0.3) {
        // Its attacker has left the combat.
        c.blocker_to_attacker.insert(pick(&on, rng), vec![]);
    }
    if rng.gen_bool(0.3) {
        c.blockers_declared_by = if c.blockers_declared_by.is_empty() { vec![defending] } else { vec![] };
    }
    if c.attackers.is_empty() {
        // Nobody blocks where nobody attacks: a view says so (`Combat::blocks_declared`).
        c.blockers_declared_by.clear();
    }
    s.combat = Some(c);
}

/// Another question, one with something in it that the inputs read.
fn question(s: &mut GameState, me: PlayerId, ids: &[ObjectId], rng: &mut SmallRng) {
    let mut some: Vec<ObjectId> = (0..rng.gen_range(1..5)).map(|_| pick(ids, rng)).collect();
    some.sort();
    some.dedup();
    let total_damage = size(rng).unsigned_abs();
    match &mut s.waiting_for {
        WaitingFor::TargetSelection { selection, .. } => {
            let t = |rng: &mut SmallRng| if rng.gen_bool(0.2) { TargetRef::Player(PlayerId(rng.gen_range(0..2))) } else { TargetRef::Object(pick(ids, rng)) };
            selection.selected_slots = (0..rng.gen_range(0..4)).map(|_| rng.gen_bool(0.8).then(|| t(rng))).collect();
        }
        w if rng.gen_bool(0.3) => *w = WaitingFor::AssignBlockerDamage { player: me, blocker_id: pick(ids, rng), total_damage, attackers: some },
        w => {
            *w = WaitingFor::AssignCombatDamage {
                player: me,
                attacker_id: pick(ids, rng),
                total_damage,
                blockers: some.into_iter().map(|blocker_id| DamageSlot { blocker_id, lethal_minimum: rng.gen_range(0..5) }).collect(),
                assignment_modes: vec![CombatDamageAssignmentMode::Normal],
                trample: None,
                defending_player: PlayerId(1 - me.0),
                attack_target: AttackTarget::Player(PlayerId(1 - me.0)),
                pw_loyalty: None,
                pw_controller: None,
            }
        }
    }
}

/// An action about any cards and players, whether it makes sense or not. Damage goes only
/// to `solid` cards, those with a toughness: phase writes "None" for others, a view 0.
fn action(ids: &[ObjectId], solid: &[ObjectId], rng: &mut SmallRng) -> GameAction {
    let o = pick(ids, rng);
    let card_id = engine::types::identifiers::CardId(o.0);
    let few = |rng: &mut SmallRng| (0..pick(&[0, 1, 1, 2, 2, 3, 6], rng)).map(|_| pick(ids, rng)).collect::<Vec<_>>();
    let player = |rng: &mut SmallRng| TargetRef::Player(PlayerId(rng.gen_range(0..2)));
    let target = |rng: &mut SmallRng| if rng.gen_bool(0.3) { player(rng) } else { TargetRef::Object(pick(ids, rng)) };
    let n = |rng: &mut SmallRng| pick(&[0usize, 1, 2, 3, 7, 9, 10, 12, 254, 255, 256], rng);
    match rng.gen_range(0..33) {
        0 => GameAction::PassPriority,
        1 => GameAction::PlayLand { object_id: o, card_id },
        2 | 3 => GameAction::CastSpell { object_id: o, card_id, targets: vec![], payment_mode: Default::default() },
        4 | 5 => GameAction::ActivateAbility { source_id: o, ability_index: n(rng), payment_mode: Default::default() },
        6 => GameAction::MulliganDecision { choice: if rng.gen() { MulliganChoice::Keep } else { MulliganChoice::Mulligan } },
        7..=10 => GameAction::SelectCards { cards: few(rng) },
        11 | 12 => GameAction::SelectTargets { targets: (0..rng.gen_range(0..4)).map(|_| target(rng)).collect() },
        13..=16 => GameAction::ChooseTarget { target: rng.gen_bool(0.9).then(|| target(rng)) },
        17 => GameAction::ChooseReplacement { index: n(rng) },
        18 => GameAction::OrderTriggers { order: (0..rng.gen_range(0..13)).collect() },
        19 => GameAction::CancelCast,
        20 => GameAction::CrewVehicle { vehicle_id: o, creature_ids: few(rng).into_iter().take(1).collect() },
        21 => GameAction::ChooseOption { choice: pick(&["Black", "Goblin", "Time Lord", "", "true", "3"], rng).into() },
        22 => GameAction::SelectModes { indices: (0..rng.gen_range(0..5)).map(|_| n(rng)).collect() },
        23 => GameAction::DecideOptionalCost { index: n(rng) },
        24 => GameAction::ChooseAlternativeCast { choice: if rng.gen() { AlternativeCastDecision::Normal } else { AlternativeCastDecision::Alternative } },
        25 => GameAction::DecideOptionalEffect { accept: rng.gen() },
        26 => GameAction::ChooseUnlessCostBranch { choice: if rng.gen() { UnlessCostBranch::Decline } else { UnlessCostBranch::Pay { index: n(rng) } } },
        27 => GameAction::ChooseLegend { keep: o },
        28 | 29 => {
            // Numbers near those of cards, so that phase takes some for one.
            let mut to: Vec<(ObjectId, u32)> = few(rng).into_iter().filter(|x| solid.contains(x)).map(|x| (x, pick(&[0, 1, 2, 3, o.0 as u32, x.0 as u32], rng))).collect();
            to.sort();
            to.dedup_by_key(|x| x.0);
            match rng.gen_range(0..3) {
                0 => GameAction::AssignBlockerDamage { assignments: to },
                k => GameAction::AssignCombatDamage {
                    mode: if k == 1 { CombatDamageAssignmentMode::Normal } else { CombatDamageAssignmentMode::AsThoughUnblocked },
                    assignments: to,
                    trample_damage: size(rng).unsigned_abs(),
                    controller_damage: 0,
                },
            }
        }
        30 => GameAction::DistributeAmong { distribution: (0..rng.gen_range(1..5)).map(|_| (target(rng), size(rng).unsigned_abs())).collect() },
        31 => GameAction::ChooseX { value: n(rng) as u32 },
        _ => GameAction::ChooseManaColor { choice: ManaChoice::SingleColor(pick(&[ManaType::White, ManaType::Blue, ManaType::Black, ManaType::Red, ManaType::Green], rng)), count: 1 },
    }
}

/// The declaration's lists: planeswalkers and battles to attack, blockers needed.
fn choices(s: &mut GameState, rng: &mut SmallRng) {
    let walkers: Vec<AttackTarget> = s
        .objects
        .values()
        .filter(|o| o.zone == Zone::Battlefield)
        .filter_map(|o| {
            let is = |t| o.card_types.core_types.contains(&t);
            // Loyalty is a planeswalker's, and one that is a battle as well isn't in the rules.
            match (is(CoreType::Planeswalker), is(CoreType::Battle)) {
                (true, false) => Some(AttackTarget::Planeswalker(o.id)),
                (false, true) if o.loyalty(Reader::Outside).is_none() => Some(AttackTarget::Battle(o.id)),
                _ => None,
            }
        })
        .collect();
    match &mut s.waiting_for {
        WaitingFor::DeclareAttackers { valid_attack_targets, valid_attack_targets_by_attacker, .. } => {
            let opponent: Vec<AttackTarget> = valid_attack_targets.iter().copied().filter(|t| matches!(t, AttackTarget::Player(_))).collect();
            let some = |rng: &mut SmallRng| opponent.iter().chain(&walkers).copied().filter(|_| rng.gen_bool(0.7)).collect::<Vec<_>>();
            *valid_attack_targets = some(rng);
            if let Some(by) = valid_attack_targets_by_attacker {
                let mut to: Vec<_> = by.iter_mut().collect();
                to.sort_by_key(|x| *x.0);
                to.into_iter().for_each(|x| *x.1 = some(rng));
            }
        }
        WaitingFor::DeclareBlockers { block_requirements, .. } => {
            let mut by: Vec<_> = block_requirements.iter_mut().collect();
            by.sort_by_key(|x| *x.0);
            by.into_iter().for_each(|x| x.1.count = rng.gen_range(1..5));
        }
        _ => {}
    }
}

/// `d` with a few things changed, asked anew: scores, ids and, in a declaration, a step
/// somewhere in it. None if there is nothing to ask then.
pub fn bent(d: &PlayDecision, rng: &mut SmallRng) -> Option<PlayDecision> {
    let mut s = GameState::clone(&d.view);
    let me = d.me;
    let declares = d.step.is_some();
    // Cards in a declaration stay what they are; the opponent's hand isn't in a view.
    let mut stay: Vec<ObjectId> = Vec::new();
    match &s.waiting_for {
        WaitingFor::DeclareAttackers { valid_attacker_ids, .. } => stay.extend(valid_attacker_ids),
        WaitingFor::DeclareBlockers { valid_blocker_ids, valid_block_targets, .. } => {
            stay.extend(valid_blocker_ids);
            stay.extend(valid_block_targets.values().flatten());
        }
        WaitingFor::AssignCombatDamage { blockers, .. } => stay.extend(blockers.iter().map(|b| b.blocker_id)),
        _ => {}
    }
    let mut ids: Vec<ObjectId> = s.objects.values().filter(|o| o.zone != Zone::Command && !(o.zone == Zone::Hand && o.owner != me)).map(|o| o.id).collect();
    ids.sort();
    let near: Vec<ObjectId> = ids.iter().copied().filter(|o| s.objects.get(o).is_some_and(|o| o.zone != Zone::Library)).collect();
    if near.is_empty() {
        return None;
    }
    if rng.gen_bool(0.05) {
        // A crowd: more creatures than slots, more than a mask has places.
        let copy = s.objects.get(&pick(&near, rng))?.clone();
        let first = s.objects.values().map(|o| o.id.0).max()? + 1;
        for k in 0..pick(&[12, 60, 140, 270], rng) {
            let mut o = copy.clone();
            (o.id, o.zone, o.controller, o.is_token) = (ObjectId(first + k), Zone::Battlefield, PlayerId(rng.gen_range(0..2)), true);
            s.objects.insert(o.id, o);
        }
    }
    for _ in 0..rng.gen_range(1..30) {
        let x = pick(&near, rng);
        change(s.objects.get_mut(&x)?, stay.contains(&x), &ids, rng);
    }
    for p in &mut s.players {
        if rng.gen_bool(0.3) {
            p.life = size(rng);
        }
        if rng.gen_bool(0.1) {
            // Only their lengths are read.
            let list = if rng.gen() { &mut p.library } else { &mut p.graveyard };
            (0..pick(&[1, 40, 260], rng)).for_each(|_| list.push_back(ids[0]));
        }
    }
    if rng.gen_bool(0.2) {
        s.turn_number = size(rng).unsigned_abs();
    }
    if rng.gen_bool(0.2) {
        s.active_player = PlayerId(1 - s.active_player.0);
    }
    if rng.gen_bool(0.2) {
        s.phase = pick(
            &[Phase::Untap, Phase::Upkeep, Phase::Draw, Phase::PreCombatMain, Phase::BeginCombat, Phase::DeclareAttackers, Phase::DeclareBlockers, Phase::CombatDamage, Phase::EndCombat,
                Phase::PostCombatMain, Phase::End, Phase::Cleanup],
            rng,
        );
    }
    if rng.gen_bool(0.2) && !s.stack.is_empty() {
        for _ in 0..pick(&[1, 2, 3, 300], rng) {
            let mut e = s.stack[rng.gen_range(0..s.stack.len())].clone();
            e.controller = PlayerId(rng.gen_range(0..2));
            // Any card, one that is hidden, or none any more.
            e.source_id = match rng.gen_range(0..8) {
                0 => ObjectId(9_999_999),
                1 => *s.objects.keys().next()?,
                _ => pick(&ids, rng),
            };
            s.stack.push_back(e);
        }
    }
    if rng.gen_bool(0.4) {
        let defending = if declares { me } else { PlayerId(rng.gen_range(0..2)) };
        fight(&mut s, defending, rng);
    }
    let mut candidates = d.candidates.clone();
    if declares {
        choices(&mut s, rng);
    } else {
        let another = rng.gen_bool(0.3);
        if another {
            question(&mut s, me, &near, rng);
        }
        if another || rng.gen_bool(0.5) {
            let of = |action| CandidateAction { action, metadata: ActionMetadata::for_actor(Some(me), TacticalClass::Utility) };
            let solid: Vec<ObjectId> = near.iter().copied().filter(|x| s.objects.get(x).is_some_and(|o| o.toughness(Reader::Outside).is_some())).collect();
            candidates = (0..pick(&[2, 3, 8, 20, 70, 260], rng)).map(|_| of(action(&ids, &solid, rng))).collect::<Vec<_>>();
            if matches!(s.waiting_for, WaitingFor::AssignBlockerDamage { .. }) {
                // An attacker's damage isn't split at that question.
                candidates.retain(|c| !matches!(c.action, GameAction::AssignCombatDamage { .. }));
            }
            if let WaitingFor::AssignCombatDamage { blockers, .. } = &s.waiting_for {
                // To those that block: enough to kill, or not.
                candidates.extend((0..4).map(|_| {
                    let to = blockers.iter().filter(|b| solid.contains(&b.blocker_id));
                    let assignments = to.map(|b| (b.blocker_id, (b.lethal_minimum + 1).saturating_sub(rng.gen_range(0..3)))).collect();
                    of(GameAction::AssignCombatDamage { mode: CombatDamageAssignmentMode::Normal, assignments, trample_damage: rng.gen_range(0..3), controller_damage: 0 })
                }));
            }
        }
    }
    let mut deck = Vec::clone(&d.deck);
    (0..rng.gen_range(0..4)).for_each(|_| deck.push(name(rng)));
    let mut hand = d.hidden_opp_hand.clone();
    if rng.gen_bool(0.3) {
        (0..pick(&[1, 5, 260], rng)).for_each(|_| hand.push(name(rng)));
    }
    let mut out = PlayDecision::new(s, me, candidates, std::sync::Arc::new(deck), Vec::new(), hand);
    out.mode = d.mode;
    if declares {
        let mut step = Declaration::start(&out.view, me)?;
        for _ in 0..rng.gen_range(0..10) {
            let mut next = step.clone();
            if next.choose(rng.gen_range(0..step.options().len())) {
                step = next;
            }
        }
        out.step_to(step);
    }
    if rng.gen_bool(0.7) {
        out.mode = FLOOR;
        out.advice = out.ids.iter().map(|_| rng.gen_bool(0.5).then(|| pick(&Why::ALL, rng))).collect();
    }
    for k in 0..out.ids.len() {
        if rng.gen_bool(0.1) {
            out.ids[k] = u16::MAX;
        }
    }
    Some(out)
}

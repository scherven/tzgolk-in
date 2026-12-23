//! Combat one creature at a time, on a [`View`]. The maths and the walk through
//! the creatures are `mtg_ai::combat`'s; this file only fills its [`Prompt`] from
//! plain data. `ObjectId`s in there are our ids ([`oid`]).

use engine::game::combat::AttackTarget;
use engine::types::game_state::DamageSlot;
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use mtg_ai::combat::{other_kills, Declaration, Fighter, Prompt, To};

use crate::act::Act;
use crate::view::{Id, Keys, Obj, Split, Types, View};

/// Our id where `mtg_ai::combat` has phase's type.
pub fn oid(id: Id) -> ObjectId {
    ObjectId(u64::from(id.0))
}

pub fn id(o: ObjectId) -> Id {
    Id(u32::try_from(o.0).expect("an id made by `oid`"))
}

/// A creature as combat sees it: `Fighter::new` on phase's object (combat.md 2.2).
pub fn fighter(o: &Obj) -> Fighter {
    let has = |k| o.keys.has(k);
    Fighter {
        id: oid(o.id),
        power: o.power.max(0),
        left: o.toughness - o.damage as i32,
        mana: o.mana_value as i32,
        first: has(Keys::FIRST_STRIKE),
        double: has(Keys::DOUBLE_STRIKE),
        deathtouch: has(Keys::DEATHTOUCH),
        trample: has(Keys::TRAMPLE),
        indestructible: has(Keys::INDESTRUCTIBLE),
        vigilance: has(Keys::VIGILANCE),
        defender: has(Keys::DEFENDER),
        menace: has(Keys::MENACE),
        lifelink: has(Keys::LIFELINK),
        infect: has(Keys::INFECT),
        triggers: o.fight_trigger,
        tapped: o.tapped,
    }
}

/// The declaration asked for by `view.declare`; None where there is none or
/// no creature has a choice. `Prompt`'s fields: combat.md 4.1. `asks` from
/// `Declare::asks` (None: `To::Attack(Player(opponent))`), `pinned` from
/// `Obj::pinned` of theirs, `at_me` and `attackers` from `view.combat`, `loyalty`
/// of the planeswalkers in `asks`. A battle is `AttackTarget::Battle`.
pub fn start(view: &View) -> Option<Declaration> {
    let d = view.declare.as_ref()?;
    let (me, opp) = (view.me, view.opp());
    let to = |t: &Option<Id>| match *t {
        None => To::Attack(AttackTarget::Player(PlayerId(opp))),
        Some(a) if d.blocking => To::Block(oid(a)),
        Some(at) if view.obj(at).is_some_and(|o| o.is(Types::BATTLE)) => To::Attack(AttackTarget::Battle(oid(at))),
        Some(at) => To::Attack(AttackTarget::Planeswalker(oid(at))),
    };
    let attackers = if d.blocking { view.attackers() } else { &[] };
    let walkers = d.asks.iter().filter(|_| !d.blocking).flat_map(|a| a.1.iter().flatten());
    Declaration::of(Prompt {
        me: PlayerId(me),
        blocking: d.blocking,
        asks: d.asks.iter().map(|(x, options)| (oid(*x), options.iter().map(to).collect())).collect(),
        mine: view.creatures(me).map(fighter).collect(),
        theirs: view.creatures(opp).map(fighter).collect(),
        stops_mine: d.stops_mine.clone(),
        stops_theirs: d.stops_theirs.clone(),
        needs: d.needs.iter().map(|(a, n)| (oid(*a), *n)).collect(),
        at_me: attackers.iter().filter(|a| a.at.is_none()).map(|a| oid(a.id)).collect(),
        attackers: attackers.iter().map(|a| oid(a.id)).collect(),
        pinned: view.creatures(opp).filter(|o| o.pinned).map(|o| oid(o.id)).collect(),
        loyalty: walkers.filter_map(|w| view.obj(*w)).map(|o| (oid(o.id), o.loyalty)).collect(),
        my_life: view.players[me as usize].life,
        their_life: view.players[opp as usize].life,
    })
}

/// What an option of the open step names, for ids, rows and answer bytes.
pub fn target(to: To) -> Option<Id> {
    match to {
        To::Block(a) => Some(id(a)),
        _ => None,
    }
}

/// The attack or block of a finished declaration, for `Layer::declare`: attacks as
/// (creature, planeswalker or None for the player), blocks as (blocker,
/// attacker), those that don't add up to enough blockers left out
/// (`Declaration::enough_blocks`).
#[allow(clippy::type_complexity)]
pub fn finished(d: &Declaration) -> (Vec<(Id, Option<Id>)>, Vec<(Id, Id)>) {
    let at = |t: &AttackTarget| match t {
        AttackTarget::Player(_) => None,
        AttackTarget::Planeswalker(p) | AttackTarget::Battle(p) => Some(id(*p)),
    };
    (d.attacks().iter().map(|(x, t)| (id(*x), at(t))).collect(), d.enough_blocks().into_iter().map(|(b, a)| (id(b), id(a))).collect())
}

/// The options at a damage split: phase's own, then ours (combat.md 4.9, 6.4).
///
/// - phase's (engine-decisions.md 9, combat.md 6.4): blockers in the order of
///   `slots`, each its lethal damage, what is left tramples over with trample,
///   else goes to the last one. One exists always. Asked "as though unblocked"
///   as well: one more option after it, `Damage { unblocked: true, to: [], trample:
///   0 }`. The 0 is phase's (candidates.rs, `AssignCombatDamage`): the mode says it all,
///   and the number is an input.
/// - ours: `mtg_ai::combat::other_kills(power, slots)`, those not equal to the
///   first, in its order. The trample damage is 0 in them.
///
/// `blocker`: the damage of a creature that blocks several, as `BlockerDamage`. phase's
/// one split is another there: all on the first attacker, named alone (candidates.rs,
/// `AssignBlockerDamage`). Ours after it start with the split in order above, since the
/// damage may be enough to kill more. Where two do the same, the first stays.
/// `tramples`: what isn't needed goes through. The list is not sorted.
pub fn splits(split: &Split, blocker: bool, tramples: bool, may_ignore_blockers: bool) -> Vec<Act> {
    let act = |to, trample| if blocker { Act::BlockerDamage(to) } else { Act::Damage { unblocked: false, to, trample } };
    let mut left = split.power;
    let mut take = |n: u32| {
        let n = n.min(left);
        left -= n;
        n
    };
    let mut to: Vec<(Id, u32)> = split.slots.iter().map(|(x, lethal)| (*x, take(*lethal))).collect();
    if !tramples {
        if let Some(last) = to.last_mut() {
            last.1 += std::mem::take(&mut left);
        }
    }
    let in_order = act(to, if tramples { left } else { 0 });
    let mut out = match (blocker, split.slots.first()) {
        (true, first) => vec![act(first.map(|(x, _)| (*x, split.power)).into_iter().collect(), 0)],
        (false, _) => vec![],
    };
    let add = |out: &mut Vec<Act>, new: Act| {
        if out.iter().all(|x| dealt(x) != dealt(&new)) {
            out.push(new);
        }
    };
    add(&mut out, in_order);
    if may_ignore_blockers {
        out.push(Act::Damage { unblocked: true, to: Vec::new(), trample: 0 });
    }
    let slots: Vec<DamageSlot> = split.slots.iter().map(|(x, lethal)| DamageSlot { blocker_id: oid(*x), lethal_minimum: *lethal }).collect();
    for kills in other_kills(split.power, &slots) {
        add(&mut out, act(kills.into_iter().map(|(x, n)| (id(x), n)).collect(), 0));
    }
    out
}

/// What a split does: the damage of each creature that gets some, what goes through.
fn dealt(a: &Act) -> (Vec<(Id, u32)>, u32, bool) {
    let some = |to: &[(Id, u32)]| to.iter().copied().filter(|x| x.1 > 0).collect();
    match a {
        Act::Damage { unblocked, to, trample } => (some(to), *trample, *unblocked),
        Act::BlockerDamage(to) => (some(to), 0, false),
        _ => unreachable!("{a:?} is no split"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::tests::plain;
    use crate::view::tests::empty;
    use crate::view::{creature_order, Attacker, Combat, Declare, Zone};
    use engine::ai_support::AiDecisionContract;
    use engine::types::game_state::{GameState, WaitingFor};

    fn creature(id: u32, owner: u8, power: i32) -> Obj {
        Obj { types: Types(Types::CREATURE), power, toughness: 2, ..Obj::plain(Id(id), plain("Bear"), Zone::Battlefield, owner) }
    }

    /// What no FDN game shows, or seldom: a creature kept from attacking, a battle,
    /// loyalty, an attacker that takes two blockers, one that goes for a planeswalker.
    #[test]
    fn a_declaration_has_all_the_view_says() {
        let walker = |types| Obj { types: Types(types), loyalty: 4, ..Obj::plain(Id(5), plain("Walker"), Zone::Battlefield, 1) };
        let mut v = View { objs: vec![creature(1, 0, 2), Obj { pinned: true, ..creature(2, 1, 3) }, creature(3, 1, 1), walker(Types::PLANESWALKER)], ..empty() };
        v.order = creature_order(&v.objs);
        v.declare = Some(Declare { blocking: false, asks: vec![(Id(1), vec![None, Some(Id(5))])], stops_mine: vec![3], stops_theirs: vec![1, 1], needs: vec![(Id(1), 2)] });
        let d = start(&v).expect("a creature to ask about");
        let p = d.prompt();
        assert_eq!((&p.pinned, p.loyalty.get(&ObjectId(5)), p.needs.get(&ObjectId(1))), (&vec![ObjectId(2)], Some(&4), Some(&2)));
        assert_eq!(p.asks, [(ObjectId(1), vec![To::Attack(AttackTarget::Player(PlayerId(1))), To::Attack(AttackTarget::Planeswalker(ObjectId(5)))])]);
        assert!(p.at_me.is_empty() && p.attackers.is_empty());
        v.objs[3] = walker(Types::BATTLE);
        assert_eq!(start(&v).expect("the same").prompt().asks[0].1[1], To::Attack(AttackTarget::Battle(ObjectId(5))));

        let attacker = |id, at: Option<u32>| Attacker { id: Id(id), at: at.map(Id), blocked: false, blockers: vec![] };
        v.combat = Some(Combat { attackers: vec![attacker(2, None), attacker(3, Some(9))], blockers: vec![], blocks_declared: false });
        v.declare = Some(Declare { blocking: true, asks: vec![(Id(1), vec![Some(Id(2)), Some(Id(3))])], stops_mine: vec![0], stops_theirs: vec![1, 1], needs: vec![] });
        let mut d = start(&v).expect("a creature to ask about");
        assert_eq!((&d.prompt().at_me, &d.prompt().attackers), (&vec![ObjectId(2)], &vec![ObjectId(2), ObjectId(3)]));
        d.choose(2);
        assert_eq!(finished(&d), (vec![], vec![(Id(1), Id(3))]));
    }

    fn split(power: u32, lethal: &[u32]) -> Split {
        Split { source: Id(99), power, slots: lethal.iter().enumerate().map(|(i, n)| (Id(i as u32), *n)).collect() }
    }

    fn amounts(a: &Act) -> (Vec<u32>, u32) {
        match a {
            Act::Damage { to, trample, .. } => (to.iter().map(|x| x.1).collect(), *trample),
            Act::BlockerDamage(to) => (to.iter().map(|x| x.1).collect(), 0),
            _ => panic!("{a:?}"),
        }
    }

    #[test]
    fn damage_goes_in_order_and_to_every_other_set_it_kills() {
        let all = |s: &Split, tramples| splits(s, false, tramples, false).iter().map(amounts).collect::<Vec<_>>();
        assert_eq!(all(&split(7, &[2, 3]), true), [(vec![2, 3], 2)]);
        assert_eq!(all(&split(7, &[2, 3]), false), [(vec![2, 5], 0)]);
        assert_eq!(all(&split(4, &[2, 3]), true), [(vec![2, 2], 0), (vec![1, 3], 0)]);
        assert_eq!(all(&split(2, &[3]), true), [(vec![2], 0)]);
        assert_eq!(splits(&split(4, &[2, 3]), false, false, true)[1], Act::Damage { unblocked: true, to: vec![], trample: 0 });
    }

    /// The first option at a blocker's damage is phase's own; ours after it kill what
    /// all the damage on one attacker doesn't.
    #[test]
    fn a_blockers_damage_goes_to_the_first_as_phase_has_it_then_to_others() {
        let all = |power, lethal: &[u32]| splits(&split(power, lethal), true, false, false).iter().map(amounts).map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(all(4, &[2, 3]), [vec![4], vec![2, 2], vec![1, 3]]);
        assert_eq!(all(5, &[2, 3]), [vec![5], vec![2, 3]]);
        assert_eq!(all(2, &[3, 1]), [vec![2], vec![1, 1]]);
        assert_eq!(all(1, &[3, 3]), [vec![1]]);
        assert_eq!(all(3, &[1]), [vec![3]]);
        for power in 0..6 {
            for n in 1..4 {
                let s = split(power, &vec![2; n]);
                let mut there = GameState::default();
                there.waiting_for = WaitingFor::AssignBlockerDamage { player: PlayerId(0), blocker_id: oid(s.source), total_damage: power, attackers: s.slots.iter().map(|x| oid(x.0)).collect() };
                let phase = AiDecisionContract::issue(&there, PlayerId(0)).candidates;
                let theirs: Vec<Act> = phase.iter().map(|c| crate::from_phase::act(&there, &c.action).expect("a split")).collect();
                let ours = splits(&s, true, false, false);
                assert_eq!(theirs, ours[..1], "{power} damage, {n} attackers");
                assert!(ours.iter().all(|a| dealt(a).0.iter().map(|x| x.1).sum::<u32>() == power), "{ours:?}");
            }
        }
    }
}

//! Whether an attack kills whatever the opponent does, by the numbers alone. The combat
//! steps' own count (`mtg_ai::combat::least_through`) is a net's input and lets each
//! attacker be stopped by one blocker: two in front of a creature with trample take more, and
//! one with first strike may kill it before it deals its damage. That is good enough for
//! advice. What is played by force needs a number that no block gets below: this one.
//!
//! Each blocker takes from one attacker at most
//! - all its damage, if it has no trample, or if the blockers with first strike that can block
//!   it could kill it together before its (second) blow;
//! - else, with trample, what is lethal to the blocker (CR 702.19b): 1 a blow with
//!   deathtouch, or its toughness less the damage on it.
//!
//! So an attacker with trample is as good as several without, each worth what its
//! best blocker takes, and `least_through` is exact for those.

use antikythera_core::state::GameState;
use engine::game::combat::AttackTarget;
use mtg_ai::combat::{least_through, Declaration, Fighter, Threat, To};

use crate::steps;
use crate::view::{Obj, View};

/// Whether `d`, an attack, kills the opponent if every creature still to be asked attacks
/// them, too. Where the damage goes by the numbers (`rules::by_numbers`), that is certain.
pub fn surely_lethal(view: &View, d: &Declaration) -> bool {
    let Some(asked) = view.declare.as_ref().filter(|a| !a.blocking) else { return false };
    let mut all = d.clone();
    loop {
        let player = |to: &To| matches!(to, To::Attack(AttackTarget::Player(_)));
        let k = all.options().iter().position(player).unwrap_or(0);
        if !all.choose(k) {
            break;
        }
    }
    let theirs: Vec<&Obj> = view.creatures(view.opp()).collect();
    if theirs.len() > 128 {
        return false;
    }
    let blockers: Vec<Fighter> = theirs.iter().map(|o| steps::fighter(o)).collect();
    let up = (0..).zip(&blockers).filter(|(_, b)| !b.tapped).fold(0u128, |m, (k, _): (u32, _)| m | 1 << k);
    let mut threats = Vec::new();
    for (id, _) in steps::finished(&all).0.iter().filter(|a| a.1.is_none()) {
        let Some(k) = view.creatures(view.me).position(|o| o.id == *id) else { return false };
        let a = steps::fighter(view.creatures(view.me).nth(k).expect("just found"));
        let by = asked.stops_mine[k] & up;
        if a.infect {
            return false;
        }
        threats.extend(stopped(&a, by, &blockers, if a.menace { 2 } else { 1 }));
    }
    // The life they gain comes with the damage (CR 120.3f), whomever they block: also one that
    // attacks because it must, which nobody was asked about.
    let can_block = asked.stops_mine.iter().fold(0, |m, by| m | by) & up;
    let gain: i32 = blockers.iter().enumerate().filter(|(k, b)| b.lifelink && can_block >> k & 1 == 1).map(|(_, b)| b.hits()).sum();
    least_through(threats, up) >= view.players[view.opp() as usize].life + gain
}

/// Attacker `a`, whom `by` can block, as threats of which one blocker each stops a part.
fn stopped(a: &Fighter, by: u128, blockers: &[Fighter], needs: u32) -> Vec<Threat> {
    let can = || blockers.iter().enumerate().filter(|(k, _)| by >> k & 1 == 1).map(|(_, b)| b);
    let quick = || can().filter(|b| (b.first || b.double) && b.power > 0);
    let killed = !a.indestructible && (a.double || !a.first) && (quick().any(|b| b.deathtouch) || quick().map(|b| b.power).sum::<i32>() >= a.left);
    let hits = a.hits();
    let takes = |b: &Fighter| match (a.trample && !killed, a.deathtouch) {
        (false, _) => hits,
        (true, true) => 1 + i32::from(a.double),
        (true, false) => b.left.max(0),
    };
    let most = can().map(takes).max().unwrap_or(0).min(hits);
    if most <= 0 || !a.trample {
        return vec![Threat { open: hits, blocked: hits - most.max(0), by, needs }];
    }
    let mut left = hits;
    let mut out = Vec::new();
    for _ in 0..by.count_ones() {
        let part = most.min(left);
        if part > 0 {
            out.push(Threat { open: part, blocked: 0, by, needs });
            left -= part;
        }
    }
    out.push(Threat { open: left, blocked: left, by: 0, needs });
    out
}

/// Whether no effect without a permanent has a say in who is hurt: a Fog that has resolved,
/// a shield, "can't lose the game this turn", something still to happen. No view shows them.
pub fn undisturbed(s: &GameState) -> bool {
    s.replacements.is_empty() && s.player_rules.is_empty() && s.no_combat_damage.is_empty() && s.delayed_triggers.is_empty()
}

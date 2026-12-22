//! Is an option a sure loss?
//!
//! [`doomed`] plays each option of a decision on to the end of the danger at
//! hand (the attack under way, what is on the stack). The seat may do anything
//! the rules allow along the way: every block, every spell and ability, every
//! target. The opponent only passes, and any choice their own cards give them
//! (a "may", a target) has to kill whichever way it goes. They can always pass (CR 117.3d), so
//! an option that loses on every such line loses whatever they hold: a fact,
//! not a guess about hidden cards. The other way round proves nothing: an
//! option that isn't doomed may still lose.
//!
//! Whatever isn't looked at to the end (the budget ran out, the engine offers
//! only some of the answers, a creature may block several attackers) counts as
//! "may live".

use engine::ai_support::legal_actions;
use engine::game::combat::AttackTarget;
use engine::game::engine::apply_as_current;
use engine::types::actions::GameAction;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::phase::Phase;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;

use crate::combat::Declaration;

/// Engine actions tried per option and world.
const BUDGET: usize = 400;
/// Other deals of the hidden cards a loss has to hold in, besides the first:
/// a card drawn on the way might save the seat.
const WORLDS: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fate {
    Dead,
    May,
}

/// What an option of the decision is: an action, or option `k` of a step.
#[derive(Clone, Copy)]
pub enum Options<'a> {
    Actions(&'a [&'a GameAction]),
    Step(&'a Declaration),
}

struct Walk {
    me: PlayerId,
    left: usize,
}

/// An attack on `me` whose damage may still be to come (with first strike it
/// comes twice in the damage step, CR 510.4).
pub(crate) fn attacked(s: &GameState, me: PlayerId) -> bool {
    matches!(s.phase, Phase::DeclareAttackers | Phase::DeclareBlockers | Phase::CombatDamage)
        && s.combat.as_ref().is_some_and(|c| c.attackers.iter().any(|a| matches!(a.attack_target, AttackTarget::Player(p) if p == me)))
}

fn over(s: &GameState, me: PlayerId) -> Option<Fate> {
    match &s.waiting_for {
        WaitingFor::GameOver { winner } => Some(if winner.is_some_and(|w| w != me) { Fate::Dead } else { Fate::May }),
        WaitingFor::Priority { .. } if s.stack.is_empty() && !attacked(s, me) => Some(Fate::May),
        _ => None,
    }
}

impl Walk {
    fn after(&mut self, s: &GameState, action: GameAction, depth: u32) -> Option<Fate> {
        if self.left == 0 {
            return Some(Fate::May);
        }
        self.left -= 1;
        let mut next = s.clone();
        // An answer the engine refuses isn't one.
        apply_as_current(&mut next, action).ok()?;
        Some(self.fate(next, depth + 1))
    }

    /// Dead if every line from here is.
    fn fate(&mut self, mut s: GameState, depth: u32) -> Fate {
        for _ in 0..64 {
            if let Some(f) = over(&s, self.me) {
                return f;
            }
            if depth > 24 || self.left == 0 {
                return Fate::May;
            }
            let mine = s.waiting_for.acting_player() == Some(self.me);
            match &s.waiting_for {
                WaitingFor::Priority { .. } => {
                    if mine {
                        for a in legal_actions(&s) {
                            if !matches!(a, GameAction::PassPriority) && self.after(&s, a, depth) == Some(Fate::May) {
                                return Fate::May;
                            }
                        }
                    }
                    if apply_as_current(&mut s, GameAction::PassPriority).is_err() {
                        return Fate::May;
                    }
                    continue;
                }
                WaitingFor::DeclareBlockers { .. } if mine => {
                    if let Some(d) = Declaration::start(&s, self.me) {
                        return self.blocks(&s, &d, depth);
                    }
                }
                _ => {}
            }
            let known = matches!(
                s.waiting_for,
                WaitingFor::DeclareBlockers { .. }
                    | WaitingFor::TargetSelection { .. }
                    | WaitingFor::TriggerTargetSelection { .. }
                    | WaitingFor::ModeChoice { .. }
                    | WaitingFor::AbilityModeChoice { .. }
                    | WaitingFor::ChooseXValue { .. }
                    | WaitingFor::OptionalCostChoice { .. }
                    | WaitingFor::OptionalEffectChoice { .. }
            );
            let options: Vec<GameAction> = legal_actions(&s).into_iter().filter(|a| !matches!(a, GameAction::CancelCast)).collect();
            if mine && !known || options.is_empty() {
                return Fate::May;
            }
            let fates: Vec<Fate> = options.into_iter().filter_map(|a| self.after(&s, a, depth)).collect();
            // Theirs too: a choice of theirs that spares me may be the one they make.
            return if !fates.is_empty() && fates.iter().all(|f| *f == Fate::Dead) { Fate::Dead } else { Fate::May };
        }
        Fate::May
    }

    /// The same, over every way to go on with the blocks declared so far.
    fn blocks(&mut self, s: &GameState, d: &Declaration, depth: u32) -> Fate {
        let mut order: Vec<usize> = (0..d.options().len()).collect();
        // Those that keep me alive by the numbers first: one is enough.
        order.sort_by_key(|&k| d.surely_dead(d.options()[k]));
        if order.into_iter().any(|k| self.block(s, d, k, depth) == Fate::May) { Fate::May } else { Fate::Dead }
    }

    fn block(&mut self, s: &GameState, d: &Declaration, k: usize, depth: u32) -> Fate {
        if self.left == 0 || blocks_several(s, self.me) {
            return Fate::May;
        }
        let mut next = d.clone();
        if next.choose(k) {
            return self.blocks(s, &next, depth);
        }
        self.after(s, next.finish(s), depth).unwrap_or(Fate::May)
    }
}

/// A creature of mine may block more than one attacker (CR 509.1b), which a
/// [`Declaration`] doesn't ask about.
fn blocks_several(s: &GameState, me: PlayerId) -> bool {
    let extra = |m: String| m.starts_with("ExtraBlockers");
    s.objects
        .values()
        .any(|o| o.zone == Zone::Battlefield && o.controller == me && o.static_definitions.iter_unchecked().any(|d| extra(format!("{:?}", d.mode))))
}

/// Whether doing nothing at all loses: no spells, no blocks. Cheap, and rarely
/// so; if it doesn't, no option is worth a closer look.
fn idle_loses(view: &GameState, me: PlayerId) -> bool {
    let mut s = view.clone();
    for _ in 0..96 {
        if let Some(f) = over(&s, me) {
            return f == Fate::Dead;
        }
        let action = match &s.waiting_for {
            WaitingFor::Priority { .. } => GameAction::PassPriority,
            WaitingFor::DeclareBlockers { .. } => GameAction::DeclareBlockers { assignments: Vec::new() },
            // Nothing is on the way yet that only this choice could stop.
            _ => match legal_actions(&s).into_iter().find(|a| !matches!(a, GameAction::CancelCast)) {
                Some(a) => a,
                None => return false,
            },
        };
        if apply_as_current(&mut s, action).is_err() {
            return false;
        }
    }
    false
}

/// Which of the options are a sure loss; all false if every one is, or none
/// can be. `view` as for [`crate::floor::judge`].
pub fn doomed(view: &GameState, me: PlayerId, options: Options) -> Vec<bool> {
    let n = match options {
        Options::Actions(a) => a.len(),
        Options::Step(d) => d.options().len(),
    };
    let none = vec![false; n];
    if !(attacked(view, me) || view.stack.iter().any(|e| e.controller != me)) {
        return none;
    }
    // In the middle of a cast or choice doing nothing isn't an option to try.
    if matches!(view.waiting_for, WaitingFor::Priority { .. } | WaitingFor::DeclareBlockers { .. }) && !idle_loses(view, me) {
        return none;
    }
    let dead = |world: &GameState, k: usize| {
        let mut w = Walk { me, left: BUDGET };
        match options {
            // Backing out of a cast is judged where it leads: at priority.
            Options::Actions(a) if matches!(a[k], GameAction::CancelCast) => false,
            Options::Actions(a) => w.after(world, a[k].clone(), 0) == Some(Fate::Dead),
            Options::Step(d) => w.block(world, d, k, 0) == Fate::Dead,
        }
    };
    let mut out: Vec<bool> = (0..n).map(|k| dead(view, k)).collect();
    let mut world = view.clone();
    for _ in 0..WORLDS {
        if !out.contains(&true) || !out.contains(&false) {
            break;
        }
        world = mtg_room::obs::sample_world(&world, me);
        out = (0..n).map(|k| out[k] && dead(&world, k)).collect();
    }
    if out.contains(&false) { out } else { none }
}

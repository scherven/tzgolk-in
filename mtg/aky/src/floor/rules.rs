//! The rules themselves (`mtg_ai::floor::judge_inner` and what it calls): floor.md
//! 4 rule by rule, 1 for the verdict. Everything a rule needs is in the [`View`],
//! but for look-aheads, which play dealt worlds.

use mtg_ai::floor::Verdict;

use super::{Scene, Trouble};
use crate::act::Act;
use crate::view::{Step, View};

/// The verdict and what went wrong. In order:
///
/// - A step: `mtg_ai::floor::combat_step(d, by_numbers(..))`; when blocking and
///   it leans at all, options doom calls dead are struck (`Survive`).
/// - By `view.ask.waiting`: MulliganDecision; Priority; TargetSelection and
///   TriggerTargetSelection; up to 12 options of ModeChoice, AbilityModeChoice,
///   ChooseXValue, OptionalCostChoice, OptionalEffectChoice as targets are.
///   Everything else: no opinion.
/// - Then, unless forced: options doom calls dead are struck (`Loses`).
/// - If everything is struck, nothing is.
///
/// A world is dealt only where phase deals one (`needs_world`, floor.rs:1011),
/// once per decision, seed `scene.seed`.
pub fn judge(scene: &Scene) -> (Verdict, Trouble) {
    let _ = scene;
    todo!("W6")
}

/// A step in which the floor passes unless it could win: upkeep and draw step,
/// and my own end step and cleanup, with an empty stack.
pub fn idle_step(view: &View) -> bool {
    view.stack.is_empty() && (matches!(view.step, Step::Upkeep | Step::Draw) || view.my_turn() && matches!(view.step, Step::End | Step::Cleanup))
}

/// Instants, flash and every ability (`mtg_ai::floor::instant_speed`).
pub fn instant_speed(view: &View, act: &Act) -> bool {
    match act {
        Act::Cast(id) => view.obj(*id).is_some_and(|o| o.is_quick()),
        Act::Activate { .. } => true,
        _ => false,
    }
}

/// Whether `seat` may still change what is about to happen, as `view.me` sees it
/// (floor.md 4.7): a card in the opponent's hand (`players[..].hand`), of my own
/// only quick ones; `Obj::activates`; in graveyard or exile what it owns that is
/// `usable_there`, and in exile also what is face down or `permitted`.
pub fn can_answer(view: &View, seat: u8) -> bool {
    let _ = (view, seat);
    todo!("W6")
}

/// Whether combat damage to `seat` goes by the numbers: it can't answer, there is
/// no emblem, and no permanent has a `rule`.
pub fn by_numbers(view: &View, seat: u8) -> bool {
    let _ = (view, seat);
    todo!("W6")
}

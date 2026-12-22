//! The heuristic agent's score of an option, an input of the net (row 66) and
//! the player `bot:heuristic`: `mtg_room::heuristic::score_actions` on a [`View`].
//! The formulas with all their quirks (marked damage and keywords ignored, all
//! sums in f32 in list order) are in inputs.md 7; they are copied, not
//! improved, since nets were trained on them.

use mtg_ai::combat::Declaration;

use crate::view::View;

/// One score per option of `view.options`.
pub fn score(view: &View) -> Vec<f32> {
    let _ = view;
    todo!("W2")
}

/// One score per option of the open step: the whole declaration so far with the
/// option, less the same with the creature staying out (option 0), so that
/// option 0 scores 0 (`PlayDecision::step_to`).
pub fn score_step(view: &View, d: &Declaration) -> Vec<f32> {
    let _ = (view, d);
    todo!("W2")
}

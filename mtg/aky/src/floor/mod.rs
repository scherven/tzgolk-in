//! The floor on Antikythera: what follows from the rules (facts) and advice
//! (leans). The rules, their reasons, constants and wording are
//! `mtg_ai::floor`'s, whose `Why`, `Verdict`, `Effect`, `Outcome`, `keeps`,
//! `combat_step`, `lethal_from` and `pick` are used as they are; floor.md tells how
//! each works on phase and what changes here (its section 8).
//!
//! - `rules.rs`: [`judge`] and the rules that read a view.
//! - `lookahead.rs`: playing an option out in a dealt world.
//! - `doom.rs`: which options are a sure loss.
//!
//! Deliberate differences from phase's floor (all of them):
//! - `Why::First` never speaks: nobody is asked who starts.
//! - Nothing is ever taken back (`CancelCast` doesn't exist); puzzle F15 ends in
//!   not starting the cast.
//! - Always the whole look-ahead (MTG_FLOOR_QUICK=0). The variable is ignored,
//!   and the program says so once if it is set.
//! - Budgets are counts of questions, never seconds.

pub mod doom;
pub mod lookahead;
pub mod rules;

use std::collections::BTreeMap;

use mtg_ai::combat::Declaration;
use mtg_ai::floor::Verdict;

use crate::layer::Layer;
use crate::view::View;

/// A decision to judge.
pub struct Scene<'a> {
    pub view: &'a View,
    /// The step of an attack or block, if it is one.
    pub step: Option<&'a Declaration>,
    /// The game as it is, with its true hidden cards: only ever looked at through
    /// `Layer::deal(view.me, ..)`. The moves of `view.options` are `layer.options()`,
    /// in the same order, and those of a dealt world are its own `options()`.
    pub layer: &'a Layer,
    /// For dealing worlds: made of the game's seed, the number of the decision and
    /// that of the step (`game::judge`). The same decision always gets the same
    /// verdict, in the game and in every world dealt from it (`AkyGame::reread`).
    pub seed: u64,
}

/// What went wrong while judging, for the game's notes. Expected empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trouble {
    /// "deal: ...", "panic: ...", "step refused: ..." -> times.
    pub seen: BTreeMap<String, u32>,
}

impl Trouble {
    pub fn add(&mut self, what: impl Into<String>) {
        *self.seen.entry(what.into()).or_default() += 1;
    }
}

/// The floor's verdict. Fewer than two options: none. A panic inside means no
/// verdict, never a lost game, and is counted in `trouble`. A world that can't be
/// dealt: rules that need one say nothing, counted too. MTG_FLOOR_OFF (names of
/// `Why`, comma-separated) takes rules out afterwards, as on phase.
pub fn judge(scene: &Scene, trouble: &mut Trouble) -> Verdict {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rules::judge(scene))) {
        Ok((v, t)) => {
            t.seen.into_iter().for_each(|(k, n)| *trouble.seen.entry(k).or_default() += n);
            v
        }
        Err(e) => {
            trouble.add(format!("panic: {}", panic_text(&*e)));
            Verdict::default()
        }
    }
}

/// The message of a caught panic.
pub fn panic_text(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "?".into())
}

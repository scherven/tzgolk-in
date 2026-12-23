//! The floor on Antikythera: what follows from the rules (facts) and advice
//! (leans). The rules, their reasons, constants and wording are
//! `mtg_ai::floor`'s, whose `Why`, `Verdict`, `Effect`, `Outcome`, `keeps`,
//! `combat_step`, `lethal_from` and `pick` are used as they are; floor.md tells how
//! each works on phase and what changes here (its section 8).
//!
//! - `rules.rs`: [`judge`] and the rules that read a view.
//! - `lookahead.rs`: playing an option out in a dealt world.
//! - `doom.rs`: which options are a sure loss.
//! - `numbers.rs`: whether an attack kills however it is blocked.
//! - `spent.rs`: what a play that did nothing may still be good for.
//! - `against.rs`: both floors on the same decisions, for the checks.
//! - `truth.rs`: whether what is certain is so, played out (`check truth`).
//!
//! Deliberate differences from phase's floor (all of them):
//! - Only what is certain is a ban or a forced play, the rest is advice: a choice that does
//!   nothing beside others; a play that does nothing but may be of use (`spent.rs`); a block
//!   that dies by the numbers alone (doom has to say so too); an attack whose damage a block
//!   could get below what kills (`numbers.rs`), or beside a prevention; a win or a loss that
//!   hangs on a hidden card or on chance.
//! - `Why::First` never speaks: nobody is asked who starts.
//! - Nothing is ever taken back (`CancelCast` doesn't exist).
//! - Always the whole look-ahead (MTG_FLOOR_QUICK=0). The variable is ignored,
//!   and the program says so once if it is set.
//! - Budgets are counts of questions, never seconds.

pub mod against;
pub mod doom;
pub mod lookahead;
pub mod numbers;
pub mod rules;
pub mod spent;
pub mod truth;

use std::collections::BTreeMap;

use mtg_ai::combat::Declaration;
use mtg_ai::floor::{Verdict, Why};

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

/// The floor's verdict. Fewer than two options: none. A panic in a look-ahead means
/// that this one says nothing, anywhere else no verdict; never a lost game, and it is
/// counted in `trouble`. A world that can't be
/// dealt: rules that need one say nothing, counted too. MTG_FLOOR_OFF (names of
/// `Why`, comma-separated) takes rules out afterwards, as on phase.
pub fn judge(scene: &Scene, trouble: &mut Trouble) -> Verdict {
    let mut v = guarded(scene, trouble);
    without(&mut v, rules_off());
    v
}

fn without(v: &mut Verdict, off: &[Why]) {
    v.forced = v.forced.filter(|(_, w)| !off.contains(w));
    v.struck.retain(|(_, w)| !off.contains(w));
    v.leans.retain(|(_, w)| !off.contains(w));
}

/// The rules MTG_FLOOR_OFF names. Read once; a name that isn't one ends the program.
pub fn rules_off() -> &'static [Why] {
    static OFF: std::sync::OnceLock<Vec<Why>> = std::sync::OnceLock::new();
    // Outside `guarded`, which would make "no verdict" of the error, decision by decision.
    OFF.get_or_init(|| off(&std::env::var("MTG_FLOOR_OFF").unwrap_or_default()).unwrap_or_else(|e| selfplay::cli::die(&e)))
}

fn off(names: &str) -> Result<Vec<Why>, String> {
    let rule = |n: &str| Why::ALL.iter().find(|w| w.name() == n).copied().ok_or_else(|| format!("MTG_FLOOR_OFF: no rule {n}"));
    names.split(',').filter(|n| !n.is_empty()).map(rule).collect()
}

fn guarded(scene: &Scene, trouble: &mut Trouble) -> Verdict {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_can_be_taken_out_by_name() {
        assert_eq!(off("").as_deref(), Ok(&[][..]));
        assert_eq!(off(&format!("{},{}", Why::Land.name(), Why::Loses.name())), Ok(vec![Why::Land, Why::Loses]));
        assert!(off("no-such-rule").is_err());
        let mut v = Verdict { forced: Some((0, Why::Wins)), struck: vec![(1, Why::Loses), (2, Why::Nothing)], leans: vec![(3, Why::Land)] };
        without(&mut v, &[Why::Loses, Why::Wins]);
        assert_eq!((v.forced, v.struck, v.leans), (None, vec![(2, Why::Nothing)], vec![(3, Why::Land)]));
    }
}

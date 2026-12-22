//! Which options are a sure loss: `mtg_ai::doom` on this engine (floor.md 5,
//! combat.md 7). The seat may do anything legal, the opponent only passes, and
//! what their cards make them choose has to kill whichever way it goes. Whatever
//! isn't looked at to the end counts as "may live", so a mistake here must
//! always be on that side.
//!
//! - Per option and world 400 questions, depth 24, 64 rounds; the option must be
//!   dead in the world of the decision and in 2 more.
//! - Only at an attack on `me` whose damage may still come, or with something of
//!   the opponent's on the stack (what is resolving doesn't count); at priority or
//!   a block only if doing nothing at all loses (96 steps).
//! - Mana abilities that cost more than tapping are tried as well
//!   (`AbilityInfo::costly_mana`), which phase doesn't: stricter.
//! - Payments: any that may live makes the option live.
//! - A creature of mine that can block several (`eng::block_capacity` above 1):
//!   may live.
//! - Damage splits of the opponent: only phase's own and the one with the most
//!   damage to me; if either lets me live, I may live.
//! - A block or attack that comes up on the way has steps only if `steps::start`
//!   gives some; else `Layer::declare_nothing`. What the rules make of a finished
//!   one is `Layer::declare`'s.
//! - If every option is dead, none is called so.

use mtg_ai::combat::Declaration;

use crate::layer::{Layer, Opt};

/// What the options are: those of a question, or of a step of my block.
#[derive(Clone, Copy)]
pub enum Options<'a> {
    Moves(&'a [Opt]),
    Step(&'a Declaration),
}

/// Per option whether it is a sure loss. `worlds`: the world of the decision,
/// then two more, each made by `Layer::deal`; fewer of them: no option is
/// called dead.
pub fn doomed(worlds: &[Layer], me: u8, options: Options, trouble: &mut super::Trouble) -> Vec<bool> {
    let _ = (worlds, me, options, trouble);
    todo!("W6")
}

/// An attack on `me` whose damage may still be to come.
pub fn attacked(world: &Layer, me: u8) -> bool {
    let _ = (world, me);
    todo!("W6")
}

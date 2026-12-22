//! Playing one option out (`mtg_ai::floor::explore` and what it is made of):
//! floor.md 3 line by line, with 8.2 to 8.6, 8.8 and 8.10 for this engine.
//!
//! `world` is always one made by `Layer::deal`, at the question judged: what was
//! there "before" is read from its `eng::shown`. Lines are played on copies of it
//! (`Layer::look_ahead`), whose ends (priority with an empty stack, or the game
//! over) are read from `engine.state()`; choices on the way are `Layer::moves`.
//! Cards are followed by serial. All limits count questions of the layer
//! (`Status::Ask`), not steps of the engine, so silent windows, second passes and
//! payments one after the other cost nothing extra:
//! [`BUDGET`] 48 options tried, 2 responses, depth 6, 48 rounds of passing.
//!
//! - A response: pass first, then casts and abilities; no lands, no mana
//!   abilities. None at all when the player holds nothing quick and controls no
//!   ability (`respond_options`).
//! - A payment (`Move::Pay`) is a question of its own, the best payment counts.
//! - An attack, block or damage split that comes up inside a line: attack and
//!   block none; the split is phase's own, the first of `steps::splits`.
//! - "Is the stack empty" and "before" leave out an activated ability being
//!   announced and what is resolving (floor.md 8.3).
//! - Playing past the end of the turn isn't expected; ids that are gone then
//!   count as gone.

use mtg_ai::floor::Outcome;

use crate::layer::{Layer, Move};
use crate::view::{Id, View};

/// Options tried per option looked at.
pub const BUDGET: u32 = 48;
/// Responses along one line, of both players together.
pub const RESPONSES: u32 = 2;

/// How well `me` stands on this board, in rough points (`mtg_ai::floor::value`):
/// creatures' power plus toughness left (each held above 0), 2 per other nonland
/// permanent, 1 per land, half a point per life point; theirs against. A won game
/// is 1e6, a lost one -1e6, a draw 0.
/// Read from `eng::shown`: at the question judged, or at the end of a line.
pub fn value(world: &Layer, me: u8) -> f32 {
    let _ = (world, me);
    todo!("W5")
}

/// The ways one option can play out, on a copy of `world`. `subject` as
/// `Act::subject`: the card cast, or the ability's source. None: nothing could be
/// resolved. Steps the engine refuses go to `trouble`.
pub fn explore(world: &Layer, me: u8, mv: &Move, subject: Option<(Id, bool)>, trouble: &mut super::Trouble) -> Option<Outcome> {
    let _ = (world, me, mv, subject, trouble);
    todo!("W5")
}

/// The score (`Start::score`) of passing at a stack that isn't empty: what a
/// spell must not fall below. None when it can't be played out.
pub fn passing(world: &Layer, me: u8, trouble: &mut super::Trouble) -> Option<f32> {
    let _ = (world, me, trouble);
    todo!("W5")
}

/// Whether the option also wins in three more worlds dealt from the game
/// (seeds from `scene.seed`; `mtg_ai::floor::wins_anyway`).
pub fn wins_anyway(scene: &super::Scene, option: usize, trouble: &mut super::Trouble) -> bool {
    let _ = (scene, option, trouble);
    todo!("W5")
}

/// How many different cards `me` could cast after playing this land, its enters
/// triggers resolved; None when that needs a choice (`castable_after`). Two copies
/// of a card count twice, as on phase.
pub fn castable_after(world: &Layer, me: u8, land: &Move, trouble: &mut super::Trouble) -> Option<usize> {
    let _ = (world, me, land, trouble);
    todo!("W5")
}

/// `Outcome::harmful`: clearly worse than `base`, a plain loss (more than 0.5) or,
/// with something gained, a bad trade (more than 3) while nothing else is going on.
pub fn harmful(o: &Outcome, view: &View, base: f32) -> bool {
    let quiet = view.stack.is_empty() && view.attackers().is_empty();
    let most = match (o.gains, quiet) {
        (false, _) => 0.5,
        (true, true) => 3.0,
        (true, false) => return false,
    };
    o.complete && o.best < base - most
}

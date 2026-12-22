//! A [`View`] from phase's state: for tests only. The encoder tests make views of
//! real phase games with it, and the reader tests compare it with
//! `from_aky::view` on the same position.
//!
//! It must not know anything of Antikythera, and copy phase's reading as
//! `play.rs`, `answers.rs`, `heuristic.rs`, `combat.rs` and `floor.rs` do it, field
//! by field.

use engine::types::actions::GameAction;
use engine::types::game_state::GameState;
use engine::types::player::PlayerId;
use mtg_ai::play::PlayDecision;

use crate::act::Act;
use crate::view::View;

/// The view of a decision of phase's play layer: from its filtered state,
/// candidates, deck and hidden hand.
///
/// - Ids are phase's `ObjectId`s. The options stand in the order of the
///   candidates; at a step of a declaration `options` is empty and
///   `declare` filled as `Declaration::start` reads it.
/// - `CancelCast` and the like become their `Act`s though Antikythera never
///   offers them, so that phase's own decisions can be encoded whole.
/// - `Err`: something the view can't hold (a whole attack as an option, a
///   mana payment, a `WaitingFor` or action without a counterpart), in words.
///   The encoder test counts those by kind and fails on one it doesn't expect.
pub fn view(d: &PlayDecision) -> Result<View, String> {
    let _ = d;
    todo!("W2")
}

/// The view of a position itself, for the reader tests: at the open question of
/// `state`, whose options are phase's (`ai_support::candidate_actions`, sorted). It
/// filters `state` for the seat asked.
pub fn position(state: &GameState, me: PlayerId, deck: &[String]) -> Result<View, String> {
    let _ = (state, me, deck);
    todo!("W2")
}

/// phase's action as an [`Act`]; None for whole attacks and blocks. An action
/// without a variant becomes `Act::Other` with what `answers::answer` would mark.
pub fn act(state: &GameState, action: &GameAction) -> Option<Act> {
    let _ = (state, action);
    todo!("W2")
}

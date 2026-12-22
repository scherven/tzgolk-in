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
/// - `order` by `view::creature_order`.
/// - A cast or activation whose payment mode isn't `Auto` ("AutoExceptSacrificialMana",
///   about 0.3% of the casts: a Treasure could pay) marks another text in its row.
///   Antikythera pays by itself, so no `Act` says it: `Err` "payment_mode: ...".
/// - `Err`: something the view can't hold, in words: a whole attack or block as an
///   option ("whole_declaration: ..."), a mana payment ("mana_payment: ..."), a
///   `WaitingFor` or action without a counterpart ("unknown: ...").
///   The text before the first ":" is the kind; the encoder check counts by it and
///   fails on a kind that isn't in `check::EXPECTED`.
pub fn view(d: &PlayDecision) -> Result<View, String> {
    let _ = d;
    todo!("W2")
}

/// The view of a position itself, for the reader tests: at the open question of
/// `state`, whose options are phase's (`ai_support::candidate_actions`, sorted; at
/// `AssignCombatDamage` with `combat::more_splits`, as a seat asked in steps gets
/// them). It filters `state` for the seat asked.
pub fn position(state: &GameState, me: PlayerId, deck: &[String]) -> Result<View, String> {
    let _ = (state, me, deck);
    todo!("W2")
}

/// phase's action as an [`Act`]. An action without a variant becomes `Act::Other`
/// with what `answers::answer` would mark. `Err` as for [`view`]: a whole attack or
/// block, a payment mode, a crew of several creatures at once.
pub fn act(state: &GameState, action: &GameAction) -> Result<Act, String> {
    let _ = (state, action);
    todo!("W2")
}

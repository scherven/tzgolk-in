//! Bird powers (RULES-CORE §5). Stage 1: the hooks the turn engine calls.
//! No power is implemented yet; every bird behaves as if it had none. The
//! per-bird table and the power frames land in stage 2 (STATUS.md).

use crate::frame::ActionKind;
use crate::ids::*;
use crate::state::GameState;

/// Does the bird at (p, h, c) have a brown power that can be used right now?
pub fn brown_usable(_s: &GameState, _p: Seat, _h: Habitat, _c: usize) -> bool {
    false
}

/// Push the frames that resolve the brown power at (p, h, c).
pub fn push_brown(_s: &mut GameState, _p: Seat, _h: Habitat, _c: usize) {}

/// Push the frames for the WHEN PLAYED power of the bird just placed at (p, h, c).
pub fn push_when_played(_s: &mut GameState, _p: Seat, _h: Habitat, _c: usize) {}

/// Push pink-power offers for opponents of the active player after a basic action.
pub fn open_pink_after_action(_s: &mut GameState, _action: ActionKind) {}

/// Push pink-power offers after the active player played a bird into `h`.
pub fn open_pink_after_play(_s: &mut GameState, _h: Habitat) {}

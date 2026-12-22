//! Guard against cast-then-cancel loops.
//!
//! phase sometimes offers a cast (or activation) that cannot be completed:
//! every X is refused, or the mana can't be paid, so the only way out is
//! `CancelCast`, which returns to the same priority, where the same cast is
//! offered again. An agent that likes casting loops until the decision cap.
//! The guard strikes a cast or activation that was cancelled at this exact
//! point (turn, step, stack, priority) until the game moves on. A cancel the
//! agent had no choice about (it was the only option left) means the engine
//! offered a cast it could not complete; it is reported as a refusal of kind
//! `CastNotCompletable`.
//!
//! The same goes for a cast begun from an offer during a resolution ("you may
//! cast any number of spells from among them"): cancelling it returns to the
//! same offer, so that pick is struck until the offer changes.

use std::sync::Arc;

use engine::ai_support::CandidateAction;
use engine::types::actions::GameAction;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::identifiers::ObjectId;

use crate::refusal::Refusal;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Start {
    Cast(ObjectId),
    Activate(ObjectId, usize),
    /// A pick at an offer to cast (`WaitingFor::CastOffer`).
    Offer(ObjectId),
}

impl Start {
    fn of(action: &GameAction) -> Option<Start> {
        match action {
            GameAction::CastSpell { object_id, .. } => Some(Start::Cast(*object_id)),
            GameAction::ActivateAbility { source_id, ability_index, .. } => Some(Start::Activate(*source_id, *ability_index)),
            GameAction::FreeCastWindowChoice { selection: Some(id) } => Some(Start::Offer(*id)),
            _ => None,
        }
    }
    fn object(&self) -> ObjectId {
        match self {
            Start::Cast(id) | Start::Activate(id, _) | Start::Offer(id) => *id,
        }
    }
}

/// Where a priority decision is: turn, step, stack size and who has priority;
/// at an offer to cast, the offer itself.
type Point = (u32, String, usize, String);

fn point(state: &GameState) -> Option<Point> {
    match &state.waiting_for {
        WaitingFor::Priority { player } => Some((state.turn_number, format!("{:?}", state.phase), state.stack.len(), format!("{player:?}"))),
        offer @ WaitingFor::CastOffer { .. } => Some((state.turn_number, format!("{:?}", state.phase), state.stack.len(), format!("{offer:?}"))),
        _ => None,
    }
}

#[derive(Clone, Debug, Default)]
pub struct CastGuard {
    /// The cast or activation in progress, the action that began it, and
    /// the state just before it (to rewind to if it can't be completed).
    begun: Option<(Start, GameAction, Arc<GameState>)>,
    /// Starts cancelled at `at`; struck while the game stays there.
    blocked: Vec<Start>,
    at: Option<Point>,
}

impl CastGuard {
    /// Candidate indices to strike at this decision.
    pub fn strikes(&mut self, state: &GameState, candidates: &[CandidateAction]) -> Vec<usize> {
        let Some(here) = point(state) else {
            return Vec::new();
        };
        if self.at.as_ref() != Some(&here) {
            self.blocked.clear();
            self.at = None;
            return Vec::new();
        }
        candidates
            .iter()
            .enumerate()
            .filter(|(_, c)| Start::of(&c.action).is_some_and(|s| self.blocked.contains(&s)))
            .map(|(i, _)| i)
            .collect()
    }

    /// Whether `applied` needs the state from before `action`: only the start
    /// of a cast or activation (kept to rewind to) and a cancel (reported with
    /// its state) do. For every other action the caller can skip the copy; a
    /// refused action needs none either, since the engine's action boundary
    /// restores the state itself.
    pub fn needs_before(state: &GameState, action: &GameAction) -> bool {
        matches!(action, GameAction::CancelCast) || (Start::of(action).is_some() && point(state).is_some())
    }

    /// After `action` was applied (`before` → `after`; `before` may be None
    /// unless `needs_before`). `forced`: it was the only option the seat had.
    /// Returns a refusal to report, if any.
    pub fn applied(&mut self, before: Option<Arc<GameState>>, action: &GameAction, after: &GameState, forced: bool, source: &str, seed: u64) -> Option<Refusal> {
        let mut report = None;
        if let Some(before) = before {
            if let (Some(start), Some(here)) = (Start::of(action), point(&before)) {
                if self.at.as_ref() != Some(&here) {
                    self.blocked.clear();
                    self.at = Some(here);
                }
                self.begun = Some((start, action.clone(), before));
            } else if matches!(action, GameAction::CancelCast) {
                if let Some((start, began, _)) = self.begun.take() {
                    if forced {
                        let mut r = Refusal::new(source, seed, &before, &began, format!("only CancelCast was left at {}", kind(&before.waiting_for)));
                        r.waiting = "CastNotCompletable".into();
                        let name = crate::trace::name_of(&before, start.object());
                        r.cards.retain(|c| c != &name);
                        r.cards.insert(0, name);
                        r.engine = String::new();
                        report = Some(r);
                    }
                    self.blocked.push(start);
                }
            }
        }
        if matches!(after.waiting_for, WaitingFor::Priority { .. }) && !matches!(action, GameAction::CastSpell { .. } | GameAction::ActivateAbility { .. }) {
            // Back at priority: whatever was being cast is finished.
            self.begun = None;
        }
        report
    }
}

fn kind(w: &WaitingFor) -> String {
    format!("{w:?}").chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()
}

impl CastGuard {
    /// With no candidates offered in the middle of a cast or activation: the
    /// state the host returns to. CancelCast if the engine accepts it, else
    /// the state just before the cast began (an action that can't be
    /// completed is reversed). The cast is then struck at that point.
    pub fn host_cancel(&mut self, state: &GameState) -> Option<GameState> {
        let mut next = state.clone();
        let next = if state.pending_cast.is_some() && engine::game::engine::apply_as_current(&mut next, GameAction::CancelCast).is_ok() {
            next
        } else {
            let (_, _, before) = self.begun.as_ref()?;
            (**before).clone()
        };
        if let Some((start, _, _)) = self.begun.take() {
            self.blocked.push(start);
        }
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::ai_support::{ActionMetadata, TacticalClass};
    use engine::types::ability::{ResolutionCastFacePolicy, TargetFilter};
    use engine::types::game_state::CastOfferKind;
    use engine::types::player::PlayerId;

    fn offer(ids: &[u64]) -> GameState {
        let mut s = GameState::new_two_player(1);
        s.waiting_for = WaitingFor::CastOffer {
            player: PlayerId(0),
            kind: CastOfferKind::FreeCastWindow {
                candidates: ids.iter().map(|&i| ObjectId(i)).collect(),
                remaining_casts: None,
                remaining_mv_budget: None,
                face_policy: ResolutionCastFacePolicy::new(TargetFilter::Any, ObjectId(7), PlayerId(0), None),
                zones: Vec::new(),
                graveyard_replacement: None,
                enters_with_modifications: Default::default(),
                member_pool: Vec::new(),
            },
        };
        s
    }

    fn picks(ids: &[u64]) -> Vec<CandidateAction> {
        let options = ids.iter().map(|&i| Some(ObjectId(i))).chain([None]);
        options.map(|selection| CandidateAction { action: GameAction::FreeCastWindowChoice { selection }, metadata: ActionMetadata::for_actor(Some(PlayerId(0)), TacticalClass::Selection) }).collect()
    }

    /// A free cast picked and cancelled isn't offered again at the same offer;
    /// the others and "none" are, and a changed offer starts afresh.
    #[test]
    fn a_cancelled_free_cast_is_not_offered_again() {
        let mut guard = CastGuard::default();
        let (window, targets) = (offer(&[8, 9]), GameState::new_two_player(1));
        let pick = GameAction::FreeCastWindowChoice { selection: Some(ObjectId(9)) };
        assert!(guard.strikes(&window, &picks(&[8, 9])).is_empty());
        assert!(CastGuard::needs_before(&window, &pick));
        let mut mid = targets;
        mid.waiting_for = WaitingFor::GameOver { winner: None };
        guard.applied(Some(Arc::new(window.clone())), &pick, &mid, false, "test", 1);
        assert!(CastGuard::needs_before(&mid, &GameAction::CancelCast));
        guard.applied(Some(Arc::new(mid)), &GameAction::CancelCast, &window, false, "test", 1);
        assert_eq!(guard.strikes(&window, &picks(&[8, 9])), vec![1]);
        assert!(guard.strikes(&offer(&[9]), &picks(&[9])).is_empty());
    }
}

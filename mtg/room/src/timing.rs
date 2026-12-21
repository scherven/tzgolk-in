//! `:timing`: a spell-timing rule layered on a seat's own choices.
//!
//! Traces of phase's search AI (and our heuristic) in FDN showed instant-speed
//! cards played at sorcery speed or when they could do nothing: flash
//! creatures never cast on the opponent's turn, every Aetherize cast in its
//! own upkeep, every Time Stop ending its own turn. Blue, the colour with the
//! most such cards, was the weakest colour for every bot.
//!
//! The rule, read off the card's Oracle text and keywords:
//! - **Flash creatures** are held on the seat's own turn while the stack is
//!   empty (CR 702.8a: flash lets them wait for the opponent's turn), and are
//!   cast at the opponent's end step (CR 513) if still castable there.
//! - **Spells that only touch attacking creatures and name no target**
//!   (e.g. Aetherize) are offered only while the opponent has attackers
//!   (CR 508.1: creatures are attacking only after declaration).
//! - **"End the turn" spells** (CR 723, e.g. Time Stop) are offered only on
//!   the opponent's turn with an opponent's spell or attack to stop.
//!
//! Only casts are struck, never the last option, so the seat can always pass.

use std::collections::HashMap;
use std::sync::Arc;

use engine::ai_support::CandidateAction;
use engine::types::actions::GameAction;
use engine::types::card_type::CoreType;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::keywords::Keyword;
use engine::types::phase::Phase;
use engine::types::player::PlayerId;

use crate::cards::CardPool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    FlashCreature,
    AttackersOnly,
    EndTurn,
}

pub struct Timing {
    cards: Arc<CardPool>,
    kinds: HashMap<String, (Kind, u32)>,
}

/// What the rule does at one decision.
#[derive(Debug, Default)]
pub struct Verdict {
    /// Candidate indices the seat may not choose.
    pub struck: Vec<usize>,
    /// A candidate the rule chooses outright.
    pub forced: Option<usize>,
}

impl Timing {
    pub fn new(cards: Arc<CardPool>) -> Self {
        Self { cards, kinds: HashMap::new() }
    }

    fn kind(&mut self, name: &str) -> (Kind, u32) {
        if let Some(k) = self.kinds.get(name) {
            return *k;
        }
        let db = &self.cards.db;
        let face = db.get_face_by_name(name).or_else(|| name.split(" // ").next().and_then(|f| db.get_face_by_name(f)));
        let k = face.map_or((Kind::Plain, 0), |f| {
            let text = f.oracle_text.as_deref().unwrap_or("").to_lowercase();
            let creature = f.card_type.core_types.contains(&CoreType::Creature);
            let mv = f.mana_cost.mana_value();
            let kind = if creature && f.keywords.contains(&Keyword::Flash) {
                Kind::FlashCreature
            } else if text.contains("end the turn") {
                Kind::EndTurn
            } else if !creature && text.contains("attacking creatures") && !text.contains("target") {
                Kind::AttackersOnly
            } else {
                Kind::Plain
            };
            (kind, mv)
        });
        self.kinds.insert(name.to_string(), k);
        k
    }

    /// `state` is what the seat sees (its own hand is always visible).
    pub fn judge(&mut self, state: &GameState, me: PlayerId, candidates: &[CandidateAction]) -> Verdict {
        let mut v = Verdict::default();
        if !matches!(state.waiting_for, WaitingFor::Priority { .. }) {
            return v;
        }
        let my_turn = state.active_player == me;
        let opp_attacking = state.combat.as_ref().is_some_and(|c| {
            c.attackers.iter().any(|a| state.objects.get(&a.object_id).is_some_and(|o| o.controller != me))
        });
        let opp_on_stack = state.stack.iter().any(|e| e.controller != me);
        let mut best_flash: Option<(u32, usize)> = None;
        for (i, c) in candidates.iter().enumerate() {
            let GameAction::CastSpell { object_id, .. } = &c.action else { continue };
            let Some(o) = state.objects.get(object_id) else { continue };
            let (kind, mv) = self.kind(&o.name);
            let strike = match kind {
                Kind::Plain => false,
                Kind::FlashCreature => my_turn && state.stack.is_empty(),
                Kind::AttackersOnly => !opp_attacking,
                Kind::EndTurn => my_turn || !(opp_on_stack || opp_attacking),
            };
            if strike {
                v.struck.push(i);
            }
            if kind == Kind::FlashCreature && !my_turn && state.phase == Phase::End && state.stack.is_empty() && best_flash.is_none_or(|(m, _)| mv > m) {
                best_flash = Some((mv, i));
            }
        }
        if v.struck.len() >= candidates.len() {
            v.struck.clear();
        }
        v.forced = best_flash.map(|(_, i)| i);
        v
    }
}

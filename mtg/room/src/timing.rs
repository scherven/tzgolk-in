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

use engine::game::object_reads::Reader;
use engine::ai_support::CandidateAction;
use engine::types::actions::GameAction;
use engine::types::card_type::CoreType;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::keywords::Keyword;
use engine::types::phase::Phase;
use engine::types::player::PlayerId;

use crate::cards::CardPool;

/// What a cast may change that counts as an effect: every non-cast object's
/// zone, controller, P/T, damage, counters, attachments, keywords and tapped
/// state (mana sources excluded: tapping them is the payment), every player's
/// life, poison, hand and library, and the game's effect bookkeeping.
pub type Fingerprint = Vec<i64>;
type ObjectId = engine::types::identifiers::ObjectId;

pub fn fingerprint(state: &GameState, skip: ObjectId) -> Fingerprint {
    use engine::game::mana_abilities::is_mana_source_ability;
    let mut ids: Vec<_> = state.objects.keys().copied().filter(|id| *id != skip).collect();
    ids.sort();
    let mut f = vec![
        i64::from(state.turn_number),
        state.phase as i64,
        state.next_continuous_effect_id as i64,
        state.delayed_triggers.len() as i64,
        state.transient_continuous_effects.len() as i64,
        state.stack.len() as i64,
        i64::from(matches!(state.waiting_for, WaitingFor::GameOver { .. })),
    ];
    for p in &state.players {
        f.extend([i64::from(p.life), i64::from(p.poison_counters), p.library.len() as i64]);
        f.push(p.hand.iter().filter(|id| **id != skip).count() as i64);
    }
    for id in ids {
        let o = &state.objects[&id];
        let mana_source = o.card_types.core_types.contains(&CoreType::Land) || o.abilities.iter().any(is_mana_source_ability);
        let mut counters: Vec<u32> = o.counters(Reader::Outside).values().copied().collect();
        counters.sort();
        f.extend([
            id.0 as i64,
            o.zone as i64,
            i64::from(o.controller.0),
            i64::from(o.power(Reader::Outside).unwrap_or(-99)),
            i64::from(o.toughness(Reader::Outside).unwrap_or(-99)),
            i64::from(o.damage_marked(Reader::Outside)),
            i64::from(!mana_source && o.tapped),
            o.keywords.len() as i64,
            o.attachments.len() as i64,
            i64::from(o.attached_to.is_some()),
        ]);
        f.extend(counters.into_iter().map(i64::from));
    }
    f
}

/// Simulates casting `action` on a copy until the spell leaves the stack,
/// every player passing priority (CR 117.4: the top object resolves when all
/// pass in succession). Some(true) when nothing changed but paying for it;
/// None when the cast needs a choice the copy can't make (targets, modes,
/// payment), so the caller leaves it alone.
pub fn cast_does_nothing(state: &GameState, action: &GameAction) -> Option<bool> {
    use engine::game::engine::apply_as_current;
    let GameAction::CastSpell { object_id, .. } = action else { return None };
    let before = fingerprint(state, *object_id);
    let mut copy = state.clone();
    apply_as_current(&mut copy, action.clone()).ok()?;
    let mut budget = 48usize;
    resolve_all(copy, *object_id, &before, &mut budget, 0)
}

/// Every way the cast can play out (each choice the engine asks for along the
/// way: targets, modes, payments, the opponent's choices), within a budget of
/// explored states. Some(true): every branch resolved and changed nothing;
/// Some(false): some branch did something; None: undecided.
fn resolve_all(mut copy: GameState, object_id: ObjectId, before: &Fingerprint, budget: &mut usize, depth: u32) -> Option<bool> {
    use engine::game::engine::apply_as_current;
    for _ in 0..32 {
        let on_stack = copy.stack.iter().any(|e| e.source_id == object_id || e.id == object_id);
        if !on_stack && matches!(copy.waiting_for, WaitingFor::Priority { .. } | WaitingFor::GameOver { .. }) {
            // CR 608.3: a resolving permanent spell becomes a permanent; that
            // is its effect, whatever else changes.
            if copy.objects.get(&object_id).is_some_and(|o| o.zone == engine::types::zones::Zone::Battlefield) {
                return Some(false);
            }
            return Some(fingerprint(&copy, object_id) == *before);
        }
        match copy.waiting_for {
            WaitingFor::Priority { .. } => apply_as_current(&mut copy, GameAction::PassPriority).ok()?,
            WaitingFor::GameOver { .. } => return Some(false),
            _ => {
                // A choice: every option must come to nothing.
                if depth > 6 {
                    return None;
                }
                let options = engine::ai_support::legal_actions(&copy);
                if options.is_empty() {
                    return None;
                }
                let mut all_nothing = true;
                for a in options {
                    if *budget == 0 {
                        return None;
                    }
                    *budget -= 1;
                    let mut branch = copy.clone();
                    if apply_as_current(&mut branch, a).is_err() {
                        continue;
                    }
                    match resolve_all(branch, object_id, before, budget, depth + 1) {
                        Some(true) => {}
                        Some(false) => return Some(false),
                        None => all_nothing = false,
                    }
                }
                return if all_nothing { Some(true) } else { None };
            }
        };
    }
    None
}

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
    /// Which rules are on: the text rules (`timing`) and/or the simulated
    /// no-effect check (`noeffect`).
    pub text_rules: bool,
    pub no_effect: bool,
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
        Self { cards, kinds: HashMap::new(), text_rules: true, no_effect: false }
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
            if self.no_effect && cast_does_nothing(state, &c.action) == Some(true) {
                v.struck.push(i);
                continue;
            }
            if !self.text_rules {
                continue;
            }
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

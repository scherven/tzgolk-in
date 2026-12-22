//! Reads a [`View`] off the engine. The rules of what a view says are in
//! `view.rs`; the field by field recipe is in inputs.md 2 and 4.1,
//! engine-state.md 2 and 3 and combat.md 5.
//!
//! Always from `eng::shown`. One pass over the battlefield; `battlefield_chars`
//! once. Ids are made by `Layer::id`. What `me` may not see never enters: a face-down
//! card it can't look at has the name "Hidden Card", no types, no keys and no
//! numbers, as in phase's filtered state; the opponent's hand isn't in `objs`
//! (but for a card shown at this question). `tests/reader.rs` deals the hidden
//! cards anew and wants the same view.

use std::sync::Arc;

use antikythera_core::ids::ObjId;
use antikythera_core::state::GameState;

use crate::layer::Layer;
use crate::names::Name;
use crate::view::{Obj, View};

/// The view of the seat asked at the open question, its options
/// `Layer::options`; `deck` is the seat's own. It reads the layer alone, so two layers
/// in the same position give the same view whatever was read before.
///
/// - `ask.waiting`, `ask.before`, `ask.mulligans`, `ask.split` from the decision
///   and `Layer::memory` (`split`: `eng::damage_question`).
/// - `declare` at DeclareAttackers and DeclareBlockers ([`declare`]).
/// - Objects named by options but hidden otherwise (a library card found) are
///   added with their true zone.
/// - `order` by `view::creature_order`, once.
/// - From the command zone only emblems (`ObjKind::Emblem`): a token being made
///   sits there too while something about it is asked.
/// - The stack without an activated ability being announced and without what is
///   resolving (`eng::resolving`: that entry and no other; it need not be the last,
///   since abilities may trigger meanwhile, and at a legend rule there is none); a card being announced counts in the zone it came from as well.
pub fn view(layer: &Layer, deck: &Arc<Vec<(Name, u32)>>) -> View {
    let _ = (layer, deck);
    todo!("W1")
}

/// The opponent's true hand as the layer has it now, sorted by text (`View::opp_hand`).
/// The only reader of cards hidden from `me`.
pub fn opp_hand(layer: &Layer, me: u8) -> Vec<Name> {
    let _ = (layer, me);
    todo!("W1")
}

/// phase's step for the engine's: both combat damage steps are one.
pub fn step(s: antikythera_core::turn::Step) -> crate::view::Step {
    use crate::view::Step as V;
    use antikythera_core::turn::Step as S;
    match s {
        S::Untap => V::Untap,
        S::Upkeep => V::Upkeep,
        S::Draw => V::Draw,
        S::PrecombatMain => V::PreCombatMain,
        S::BeginningOfCombat => V::BeginCombat,
        S::DeclareAttackers => V::DeclareAttackers,
        S::DeclareBlockers => V::DeclareBlockers,
        S::FirstStrikeDamage | S::CombatDamage => V::CombatDamage,
        S::EndOfCombat => V::EndCombat,
        S::PostcombatMain => V::PostCombatMain,
        S::End => V::End,
        S::Cleanup => V::Cleanup,
    }
}

/// One object of `state` as `me` sees it.
pub fn object(layer: &Layer, state: &GameState, id: ObjId, me: u8) -> Obj {
    let _ = (layer, state, id, me);
    todo!("W1")
}

/// The attack or block to declare (`View::declare`): whom each creature may
/// attack or block taken by itself, and who could stop whom. combat.md 4.1, 5.2,
/// 5.3. `needs`: when blocking `eng::min_blockers` above 1, when attacking 2 for
/// menace alone, as phase has it.
pub fn declare(layer: &Layer) -> crate::view::Declare {
    let _ = layer;
    todo!("W1")
}

/// A deck list as a view holds it: each name once, with its count, by text.
pub fn deck(names: &[String]) -> Arc<Vec<(Name, u32)>> {
    let mut sorted: Vec<&String> = names.iter().collect();
    sorted.sort();
    let mut out: Vec<(Name, u32)> = Vec::new();
    for n in sorted {
        match out.last_mut() {
            Some((x, k)) if x.text == n => *k += 1,
            _ => out.push((crate::names::name(n), 1)),
        }
    }
    Arc::new(out)
}

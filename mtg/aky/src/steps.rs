//! Combat one creature at a time, on a [`View`]. The maths and the walk through
//! the creatures are `mtg_ai::combat`'s; this file only fills its [`Prompt`] from
//! plain data. `ObjectId`s in there are our ids ([`oid`]).

use engine::types::identifiers::ObjectId;
use mtg_ai::combat::{Declaration, Fighter, Prompt, To};

use crate::act::Act;
use crate::view::{Id, Obj, Split, View};

/// Our id where `mtg_ai::combat` has phase's type.
pub fn oid(id: Id) -> ObjectId {
    ObjectId(u64::from(id.0))
}

pub fn id(o: ObjectId) -> Id {
    Id(u32::try_from(o.0).expect("an id made by `oid`"))
}

/// A creature as combat sees it: `Fighter::new` on phase's object (combat.md 2.2).
pub fn fighter(o: &Obj) -> Fighter {
    let _ = o;
    todo!("W2")
}

/// The declaration asked for by `view.declare`; None where there is none or
/// no creature has a choice. `Prompt`'s fields: combat.md 4.1. `asks` from
/// `Declare::asks` (None: `To::Attack(Player(opponent))`), `pinned` from
/// `Obj::pinned` of theirs, `at_me` and `attackers` from `view.combat`, `loyalty`
/// of the planeswalkers in `asks`. A battle is `AttackTarget::Battle`.
pub fn start(view: &View) -> Option<Declaration> {
    let prompt: Prompt = { let _ = view; todo!("W2") };
    #[allow(unreachable_code)]
    Declaration::of(prompt)
}

/// What an option of the open step names, for ids, rows and answer bytes.
pub fn target(to: To) -> Option<Id> {
    match to {
        To::Block(a) => Some(id(a)),
        _ => None,
    }
}

/// The attack or block of a finished declaration, for `Layer::declare`: attacks as
/// (creature, planeswalker or None for the player), blocks as (blocker,
/// attacker), those that don't add up to enough blockers left out
/// (`Declaration::enough_blocks`).
#[allow(clippy::type_complexity)]
pub fn finished(d: &Declaration) -> (Vec<(Id, Option<Id>)>, Vec<(Id, Id)>) {
    let _ = d;
    todo!("W2")
}

/// The options at a damage split: phase's own, then ours (combat.md 4.9, 6.4).
///
/// - phase's (engine-decisions.md 9, combat.md 6.4): blockers in the order of
///   `slots`, each its lethal damage, what is left tramples over with trample,
///   else goes to the last one. One exists always. Asked "as though unblocked"
///   as well: one more option, `Damage { unblocked: true, to: [], trample: power }`
///   where phase puts it.
/// - ours: `mtg_ai::combat::other_kills(power, slots)`, those not equal to the
///   first, in its order. The trample damage is 0 in them.
///
/// A creature that blocks several gives `BlockerDamage` in the same way.
/// `tramples`: what isn't needed goes through. The list is not sorted.
pub fn splits(split: &Split, blocker: bool, tramples: bool, may_ignore_blockers: bool) -> Vec<Act> {
    let _ = (split, blocker, tramples, may_ignore_blockers);
    todo!("W2")
}

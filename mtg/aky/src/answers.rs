//! What an option says, as 64 inputs: `mtg_ai::answers::answer` from an [`Act`]
//! and a [`View`] (inputs.md 6.4). `mark`, `places` and `add` are shared; for
//! names use `Name::marks` (the same places, worked out once), and for texts that
//! never change ("type=CastSpell", "accept=true") tables of places made at
//! compile or start time: this runs per option of every decision, without
//! `format!` but for damage splits.

use mtg_ai::answers::ANSWER;

use crate::act::Act;
use crate::view::{Id, View};

/// The values an option marks: "key=text" strings, the numbers added, yes and no.
/// Each variant's are in its comment in `act.rs`. The one place that knows them:
/// `answer` writes them, tests compare them with phase's JSON.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values {
    pub marks: Vec<String>,
    pub number: i64,
    pub yes: i64,
    pub no: i64,
}

/// In words, for tests and debugging; `answer` doesn't call it.
pub fn values(act: &Act) -> Values {
    let _ = act;
    todo!("W2")
}

/// The inputs of one option. At a combat step `act` is None, and `named` the
/// creature asked about (also when it stays out) and the attacker it would
/// block; else `named` is `Act::named`.
///
/// phase leaves out a number that happens to equal the id of a named card (but for
/// keys with "ind" or "order" in them, "value" and "count"); we don't: an accident of
/// numbering (inputs.md 6.4, ENGINE_SWITCH.md). `like_phase` does as phase does, so that
/// tests can want every byte equal, and count the rows this changes.
pub fn answer(view: &View, act: Option<&Act>, named: &[Id], like_phase: bool) -> [u8; ANSWER] {
    let _ = (view, act, named, like_phase);
    todo!("W2")
}

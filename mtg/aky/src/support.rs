//! What tests need: one description of a position, set up in both engines, with a
//! few moves in words; and the golden file of the encoder.
//!
//! ## Positions
//!
//! A [`Position`] is played up to the question it is about in both engines, by the
//! same moves in words. `to_phase` uses `mtg_room::puzzle::build` (a real game, the
//! cards moved into place) and then our own changes on the state; `to_aky` uses
//! `eng::start_from`. Then the test compares `from_phase::position(..).ranked()` with
//! `from_aky::view(..).ranked()`; [`diff`] says field by field what differs.
//!
//! Equal numbers of cards must exist in both for equal ranks: both decks are made
//! from the position alone, the same names in the same order, and tokens are
//! made by playing cards.
//!
//! ## Data
//!
//! Tests that play phase games need the card data and decks (MTG_* variables as
//! `mtg-play`, see the README). They are `#[ignore]`d and run by name.

use std::sync::Arc;

use engine::types::game_state::GameState;
use mtg_room::puzzle::Side;
use serde::{Deserialize, Serialize};

use crate::layer::Layer;
use crate::view::View;

/// A position and how to come to the question from it. JSON as in puzzles, so
/// `tests/positions.json` can be read and extended by hand.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Position {
    pub name: String,
    /// Seat 0's cards and seat 1's, as in a puzzle: life, hand, battlefield
    /// (tapped or not), graveyard, library (bottom first).
    pub sides: [Side; 2],
    #[serde(default = "five")]
    pub turn: u32,
    /// Seat 1 is active.
    #[serde(default)]
    pub theirs: bool,
    /// What each seat does from the first main phase on; when the list is done, the
    /// open question is the position. See [`Do`].
    #[serde(default)]
    pub moves: Vec<Do>,
}

fn five() -> u32 {
    5
}

/// One move in words. A move that doesn't fit the open question is an error in the
/// test, with the question and its options in the message. Questions with one
/// option answer themselves, in both engines.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Do {
    /// Both players pass priority until the turn is at this step ("Upkeep",
    /// "BeginCombat", ... as `view::Step`), however many turns that takes.
    PassTo(String),
    Pass,
    /// Play a land, cast a card, use an ability of the card with this name.
    Play(String),
    Cast(String),
    Activate(String),
    /// The target with this name; "me" and "opp" for players, "none".
    Target(String),
    /// Attack with these, or block: (blocker, attacker).
    Attack(Vec<String>),
    Block(Vec<(String, String)>),
    /// Pick this card; answer yes or no; mode or number n.
    Select(String),
    Yes,
    No,
    Number(u32),
}

impl Position {
    /// phase's state at the question (unfiltered).
    pub fn to_phase(&self) -> Result<GameState, String> {
        todo!("W1")
    }

    /// Ours at the same question.
    pub fn to_aky(&self) -> Result<Layer, String> {
        todo!("W1")
    }
}

/// The differences between two views, field by field in words, at most 20;
/// cards by name and rank. Empty: equal.
pub fn diff(a: &View, b: &View) -> Vec<String> {
    let (a, b) = (serde_json::to_value(a.ranked()).expect("a view is JSON"), serde_json::to_value(b.ranked()).expect("a view is JSON"));
    let mut out = Vec::new();
    walk("", &a, &b, &mut out);
    out.truncate(20);
    out
}

fn walk(at: &str, a: &serde_json::Value, b: &serde_json::Value, out: &mut Vec<String>) {
    use serde_json::Value::{Array, Object};
    match (a, b) {
        (Object(x), Object(y)) if x.keys().eq(y.keys()) => x.iter().for_each(|(k, v)| walk(&format!("{at}.{k}"), v, &y[k], out)),
        (Array(x), Array(y)) if x.len() == y.len() => x.iter().zip(y).enumerate().for_each(|(i, (v, w))| {
            let name = v.get("name").and_then(|n| n.as_str()).map_or(String::new(), |n| format!("({n})"));
            walk(&format!("{at}[{i}]{name}"), v, w, out)
        }),
        _ if a != b => out.push(format!("{at}: {a} | {b}")),
        _ => {}
    }
}

/// One decision with what phase's own encoder made of it: a line of
/// `tests/golden/encoder.jsonl`, written by `aky-play check golden`, so that a
/// change of the encoder shows without playing phase games. Bytes in hex, sparse
/// ids sorted. It holds views made from phase, of about 200 decisions of every kind.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Golden {
    pub view: View,
    pub mode: u8,
    /// At an attack or block: the options taken in the steps before this one.
    pub steps: Vec<usize>,
    pub ids: Vec<u16>,
    pub obs: String,
    pub sparse: Vec<u32>,
    pub hidden: String,
    pub rows: String,
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `tests/FILE` of this crate.
pub fn test_file(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(name)
}

/// The positions of `tests/positions.json`.
pub fn positions() -> Vec<Position> {
    let path = test_file("positions.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A deck as views hold it, from a position's side.
pub fn deck_of(side: &Side) -> Arc<Vec<(crate::names::Name, u32)>> {
    crate::from_aky::deck(&mtg_room::puzzle::deck(side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_positions_can_be_read() {
        assert!(positions().len() >= 30);
    }
}

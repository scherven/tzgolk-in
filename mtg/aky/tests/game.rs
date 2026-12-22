//! W4's acceptance: whole games. The large runs are `aky-play check leaks`,
//! `replay` and `sound`, which use the same functions of `check.rs`.
#![recursion_limit = "1024"]

use mtg_aky::check;

/// The same deal and actions give the same decisions, inputs and end, also from a
/// copy, and also from the actions alone.
#[test]
#[ignore = "W4: needs everything, MTG_FORMAT and MTG_HUMAN_DECKS"]
fn games_replay_exactly() {
    for bot in ["random", "floor_random"] {
        for deal in 0..20 {
            check::replay(deal, bot).unwrap_or_else(|e| panic!("{bot} deal {deal}: {e}"));
        }
    }
}

/// Worlds with other hidden cards, read anew from the engine, look the same to the
/// seat that decides, floor and all, and so do the decisions that follow
/// (`check::leaks`); and the test can fail: hidden cards did change.
#[test]
#[ignore = "W4: needs everything, MTG_FORMAT and MTG_HUMAN_DECKS"]
fn nothing_hidden_shows() {
    let mut seen = check::Leaks::default();
    for bot in ["random", "floor_random"] {
        for deal in 0..20 {
            check::leaks(deal, bot, &mut seen).unwrap_or_else(|e| panic!("{bot} deal {deal}: {e}"));
        }
    }
    seen.proves_something().unwrap_or_else(|e| panic!("{e}"));
}

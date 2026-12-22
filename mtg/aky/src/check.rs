//! `aky-play check WHAT ...`: the large versions of the tests, for proof runs and
//! experiment records. Each prints one JSON line of counts, then "ok" or the first
//! differences, and ends with exit code 1 if anything differs. Work is done in
//! parts by several threads (`--threads`, 5 by default); games are numbered from
//! `--seed`, so a run can be continued by its next number.
//!
//! | WHAT | what it proves | options |
//! |---|---|---|
//! | `encoder` | encoding a view made from phase gives phase's own bytes, ids and rows, over real phase games (heuristic, random and floor players, both seats) | `--games N` |
//! | `golden` | writes `tests/golden/encoder.jsonl` from such games | `--games N` |
//! | `reader` | the positions of `tests/positions.json` give equal views from both engines | `--only NAME` |
//! | `leaks` | after dealing the hidden cards anew the seat's inputs are the same, at every decision of N games | `--games N` |
//! | `replay` | the same seed and actions give the same inputs and end; and a game from its action ids | `--games N` |
//! | `sound` | N random games: no panic, no unforeseen question, nothing unknown, no option without id, under 1% cut off | `--games N` |
//! | `floors` | both floors on the same positions: facts and advice side by side | `--only NAME` |
//! | `games` | per-game counts by question kind (options, one-option share), as phase's from `room games --trace` | `--games N --a BOT --b BOT` |
//!
//! W4 owns this file and `leaks`, `replay`, `sound`, `games`; W2 writes `encoder` and
//! `golden`, W1 `reader`, W6 `floors`, each in a function of its own file or here.

pub fn main(args: &[String]) {
    let _ = args;
    todo!("W4")
}

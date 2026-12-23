//! Our play layer on the Antikythera rules engine: the inputs, actions, floor
//! and command line of `mtg_ai`'s on phase, so that nets move between the two.
//! Design: `mtg/ENGINE_SWITCH.md`. Module map, contracts, work packages and test
//! commands: `README.md` in this folder.
//!
//! ```text
//! engine -> eng -> layer (questions, moves) -> from_aky -> View -> encode, heuristic, steps, answers -> bytes
//!                    |                                      |
//!                  floor (look-ahead in dealt worlds)     floor's simple rules         game = all of it as selfplay::Game
//! ```

// phase's state is a deeply nested type (as in mtg-ai).
#![recursion_limit = "512"]

pub mod act;
pub mod answers;
pub mod bend;
pub mod cards;
pub mod check;
pub mod check_encoder;
pub mod differences;
pub mod encode;
pub mod eng;
pub mod floor;
pub mod from_aky;
pub mod from_phase;
pub mod game;
pub mod heuristic;
pub mod layer;
pub mod names;
pub mod puzzle;
pub mod speed;
pub mod steps;
pub mod support;
pub mod view;
pub mod waiting;
pub mod words;

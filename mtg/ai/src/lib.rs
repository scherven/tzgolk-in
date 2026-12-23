#![recursion_limit = "1024"]
//! Learned agents for the draft room: encoders, selfplay game layers and the
//! net-driven room agent. See `mtg/TRAINING.md`.
//!
//! - [`draft`]: the pod draft (`mtg-draft` binary), pick encoder.
//! - [`build`]: deck building one decision at a time (`mtg-build`).
//! - [`play`]: one game of Magic (`mtg-play`), the game encoder.
//! - [`combat`]: attackers and blockers declared one creature at a time.
//! - [`extras`]: coming draws and visible objects for logged games (`mtg-play extras`).
//! - [`guess`]: the opponent's deck as search imagines it (`MTG_GUESS_DECKS`).
//! - [`net_agent`]: `net:pick=..,build=..,play=..` agents for `room run`
//!   (the `mtg` binary is `room` plus these agents).
//! - [`ctx`]: the format and banks every layer reads (environment variables).
//! - [`deck_model`]: deck strength S(D), S*(P) for draft and build rewards.

pub mod answers;
pub mod build;
pub mod built;
pub mod choices;
pub mod combat;
pub mod ctx;
pub mod deck_model;
pub mod draft;
pub mod encoder;
pub mod extras;
pub mod doom;
pub mod floor;
pub mod guess;
pub mod human;
pub mod net_agent;
pub mod overrule;
pub mod play;
pub mod sweep;

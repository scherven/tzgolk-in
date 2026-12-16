//! phase's heuristic drafting bot and deck builder, compiled natively.
//!
//! `draft-wasm` is a `cdylib`, so its pure-Rust modules cannot be depended on.
//! We include the two source files by path, unchanged. Their `#[cfg(test)]`
//! modules reference `draft-wasm` internals, so this crate is never tested on
//! its own; `mtg-room` exercises it.
#![allow(dead_code, clippy::all)]

#[path = "../../phase.nosync/crates/draft-wasm/src/bot_ai.rs"]
pub mod bot_ai;
#[path = "../../phase.nosync/crates/draft-wasm/src/suggest.rs"]
pub mod suggest;

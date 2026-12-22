//! Game-agnostic self-play layer.
//!
//! - [`game`]: the `Game` trait a game layer implements, and the `Spec` the
//!   Python trainer reads.
//! - [`nn`]: network inference (the architecture is defined by
//!   `train/model.py`).
//! - [`runner`]: plays many games per thread, batching network decisions.
//! - [`records`]: training shards and compact game logs.
//! - [`cli`]: the `spec` / `collect` / `arena` / `replay-check` commands.
//! - [`bank`]: decisions with their options played out, to measure search.
//! - [`progress`]: progress bars.
//!
//! Nothing here knows any game's rules.

pub mod bank;
pub mod chance;
pub mod cli;
pub mod game;
pub mod nn;
pub mod progress;
pub mod records;
pub mod runner;
pub mod search;

pub use game::{BotFn, Game, Spec};

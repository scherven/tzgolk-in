//! Wingspan rules engine for self-play search.
//!
//! - Rules contract: `RULES-CORE.md` (every rule cited to the rulebook/appendix/rulings).
//! - Engine design: `DESIGN.md`.
//! - Progress: `STATUS.md`.

pub mod agent;
pub mod cardset;
pub mod data;
pub mod determinize;
pub mod encode;
pub mod engine;
pub mod frame;
pub mod hum;
pub mod ids;
pub mod invariants;
pub mod mcts;
pub mod plan;
pub mod nn;
pub mod pay;
pub mod power;
pub mod record;
pub mod score;
pub mod state;
pub mod ui;
pub mod xbridge;

pub use engine::{apply_chance, apply_step, chance_outcomes, legal_steps, new_game, node, sample_chance, Node};
pub use frame::{Outcome, Step};
pub use state::{Config, GameState};

//! Draft room: one complete limited event on phase-rs.
//!
//! packs → pick-and-pass → each seat builds 40 → Swiss matches → standings,
//! with every seat driven by an [`agent::Agent`] that sees only what a human
//! in that seat would see. See `mtg/DRAFT_ROOM.md` and `mtg/REWARDS.md`.

pub mod agent;
pub mod build;
pub mod cards;
pub mod cli;
pub mod draft;
pub mod format;
pub mod game;
pub mod guard;
pub mod heuristic;
pub mod obs;
pub mod phase_agent;
pub mod puzzle;
pub mod record;
pub mod refusal;
pub mod rules_tokens;
pub mod room;
pub mod swiss;
pub mod timing;
pub mod trace;
pub mod vocab;

pub use cards::CardPool;
pub use format::{Format, FormatSpec};
pub use record::EventRecord;
pub use room::{run_room, RoomSpec};

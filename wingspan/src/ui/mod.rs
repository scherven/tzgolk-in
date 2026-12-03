//! The GUI's engine side (served by `src/bin/gui.rs` to `web/gui.html`):
//! agents, text for frames and steps, and the game session as JSON. Kept out
//! of the engine modules so engine work can proceed independently; see
//! README-GUI.md.

pub mod advice;
pub mod agent;
pub mod describe;
pub mod json;
pub mod session;

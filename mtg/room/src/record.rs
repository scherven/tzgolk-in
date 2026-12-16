//! Event records: one JSON line per room, enough to replay the event exactly
//! and to compute every reward in REWARDS.md.

use serde::{Deserialize, Serialize};

use crate::draft::PickRecord;
use crate::format::FormatSpec;
use crate::game::GameRecord;
use crate::swiss::Standing;

pub const RECORD_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchRecord {
    pub round: u8,
    pub seats: [u8; 2],
    pub games: Vec<GameRecord>,
    /// Room seat of the match winner; None for a drawn match.
    pub winner: Option<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BuildTrace {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pool_weights: Vec<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventRecord {
    pub version: u32,
    /// Index of this room in its run (resume key).
    pub room: u64,
    pub seed: u64,
    /// phase commit the engine was built from.
    pub phase_commit: String,
    pub format: FormatSpec,
    pub banned: Vec<String>,
    pub agents: Vec<String>,
    pub best_of: u8,
    /// Card names of every pack as opened: `packs[seat][pack_number]`.
    pub packs: Vec<Vec<Vec<String>>>,
    pub picks: Vec<Vec<PickRecord>>,
    /// Submitted main decks, basics included.
    pub decks: Vec<Vec<String>>,
    /// Build problems that forced a fallback deck, per seat.
    pub build_errors: Vec<Option<String>>,
    /// Per seat: the agent's score for each pool card (pool = picks order)
    /// and its note on how it built. Empty for agents that give none.
    #[serde(default)]
    pub builds: Vec<BuildTrace>,
    pub matches: Vec<MatchRecord>,
    pub standings: Vec<Standing>,
    pub ms: u64,
}

impl EventRecord {
    /// Every game of the event, in play order.
    pub fn games(&self) -> impl Iterator<Item = &GameRecord> {
        self.matches.iter().flat_map(|m| m.games.iter())
    }

    /// Match win rate per seat (draws count half). The raw event outcome:
    /// recorded and used for evaluation, but not the pick reward on its own
    /// (REWARDS.md §1).
    pub fn match_win_rate(&self) -> Vec<f64> {
        self.standings
            .iter()
            .map(|s| {
                let played = f64::from(s.match_wins + s.match_losses + s.match_draws);
                if played == 0.0 {
                    0.5
                } else {
                    (f64::from(s.match_wins) + 0.5 * f64::from(s.match_draws)) / played
                }
            })
            .collect()
    }
}

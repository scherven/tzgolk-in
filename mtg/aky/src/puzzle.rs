//! The puzzles (`mtg/puzzles/*.json`) on this engine: the same files, goals,
//! seeds and summary as `room puzzles` (`mtg_room::puzzle`), so that the two
//! results can be laid side by side.
//!
//! ```text
//! aky-play puzzles --file F.json --agents A[,B] --out-dir DIR [--runs 3] [--seed 1] [--threads 5]
//! ```
//!
//! The agent under test sits in seat 0; run r of puzzle p has the seed
//! `seed * 1_000_003 + r * 7919 + p` (wrapping), as there. Agents, for either seat:
//!
//! - `floor`: the floor with its advice followed, then the heuristic's scores
//!   (`mtg_ai::floor::pick`), as the room's agent of that name. `floor:random`:
//!   at random among what is left. (`bot:floor` of an arena follows the facts only.)
//! - `net:SPEC`: a net as in an arena (`net:PATH@T`), in its own mode.
//! - `heuristic`, `random`; `allin`: attacks the player with everything, never
//!   blocks, passes otherwise (`mtg_ai::floor::AllInAgent`).
//!
//! It writes `DIR/puzzles-summary.json` in `room puzzles`' format, `{agent:
//! {"solved", "puzzles": [{"puzzle", "passed", "runs", "goals"}]}}`, prints it, and
//! `DIR/puzzles-AGENT.jsonl` with one line per run: puzzle, run, seed, and per
//! decision the options in words, what the floor made of them and the choice.
//! A puzzle with a card the engine doesn't have counts as not solved and says so
//! ("missing" in its row).

use mtg_ai::floor::Verdict;
use mtg_room::puzzle::Puzzle;

use crate::game::AkyGame;
use crate::layer::Layer;

/// The position on this engine: `Setup` (engine-decisions.md 1.1) with the cards
/// of `mtg_room::puzzle::deck`, the rest of the library shuffled by `seed`, life
/// 20 unless given, `turn`, the active side, at the first priority of the first
/// main phase. Nobody is summoning sick, no land has been played, as on phase.
/// `Err`: a card the engine doesn't have, or a Setup it can't make, in words.
pub fn build(p: &Puzzle, seed: u64) -> Result<Layer, String> {
    let _ = (p, seed);
    todo!("W6")
}

/// One decision of the seat under test, for the goals `open:` and `open-at:`.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Seen {
    /// phase's name of the question.
    pub waiting: String,
    /// `words::option` per option.
    pub options: Vec<String>,
    /// Per option: the floor has nothing against it (nor plays another).
    pub open: Vec<bool>,
    pub chosen: usize,
}

impl Seen {
    pub fn new(waiting: String, options: Vec<String>, v: &Verdict, chosen: usize) -> Seen {
        let open = (0..options.len()).map(|i| v.why(i).is_none()).collect();
        Seen { waiting, options, open, chosen }
    }
}

/// Each goal and whether the finished game met it: `mtg_room::puzzle::grade` goal
/// by goal (win, survive, land, cast, keep, kill, alive, pt, open, open-at). A game
/// that ended in a panic or with a refused move meets none.
///
/// `open:A|B`: a decision left at least two options open, one naming A and one
/// naming B. `open-at:W`: the same for a decision waiting for W; an attack or
/// block counts where some creature's step had two open options.
/// The board is read through `AkyGame::with_layer`.
pub fn grade(p: &Puzzle, end: &AkyGame, seen: &[Seen]) -> Vec<(String, bool)> {
    let _ = (p, end, seen);
    todo!("W6")
}

/// The subcommand. Threads have 64 MB of stack. Exit code 0 also when puzzles
/// fail; 2 for bad arguments.
pub fn main(args: &[String]) {
    let _ = args;
    todo!("W6")
}

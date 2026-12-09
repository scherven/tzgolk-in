//! Brass: Birmingham rules engine for self-play search.
//!
//! - Rules contract: `RULES.md` (every rule cited to the rulebook).
//! - Same search contract as the Wingspan engine: `node`, `legal_steps`,
//!   `apply_step`, chance outcomes, and `determinize` for hidden hands.

pub mod data;
pub mod describe;
pub mod determinize;
pub mod engine;
pub mod invariants;
pub mod state;
pub mod trace;

pub use engine::{apply_chance, apply_step, chance_outcomes, legal_steps, new_game, node, sample_chance, Node, Outcome, Step};
pub use state::{Config, GameState};

use rand::Rng;

/// Play chance events and random decisions to the end (for tests and fuzzing).
/// `pick` chooses among the legal steps.
pub fn playout<R: Rng>(s: &mut GameState, rng: &mut R, mut pick: impl FnMut(&GameState, &[Step], &mut R) -> usize) {
    loop {
        match node(s) {
            Node::Terminal => return,
            Node::Chance => {
                let o = sample_chance(s, rng);
                apply_chance(s, o);
            }
            Node::Decision(_) => {
                let ls = legal_steps(s);
                let i = pick(s, &ls, rng);
                apply_step(s, ls[i]);
            }
        }
    }
}

/// A random policy that prefers doing something over Pass/Loan/Scout, so
/// random games exercise building, selling and networks.
pub fn busy_random<R: Rng>(_s: &GameState, ls: &[Step], rng: &mut R) -> usize {
    let w: Vec<u32> = ls
        .iter()
        .map(|st| match st {
            Step::Pass => 1,
            Step::Loan => 2,
            Step::Scout => 1,
            Step::Sell { .. } => 40,
            Step::Build { .. } => 3,
            Step::Network { .. } => 3,
            Step::Develop { .. } => 2,
            Step::Stop => 3,
            _ => 5,
        })
        .collect();
    let tot: u32 = w.iter().sum();
    let mut x = rng.gen_range(0..tot);
    for (i, &wi) in w.iter().enumerate() {
        if x < wi {
            return i;
        }
        x -= wi;
    }
    ls.len() - 1
}

/// Version of the rules as implemented. Bump it whenever a change to
/// `engine.rs`, `data.rs` or `state.rs` can change any game; anything trained
/// or recorded stores the version it was made with. `tests/version.rs`
/// fails when those files change without `RULES_HASH` being updated, which
/// is the reminder to decide whether this needs a bump.
pub const RULES_VERSION: u32 = 2;
pub const RULES_HASH: u64 = 0x8228df92eb132880;

/// FNV-1a over the rules source files (what `RULES_HASH` records).
pub fn rules_source_hash() -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for src in [include_str!("engine.rs"), include_str!("data.rs"), include_str!("state.rs")] {
        for b in src.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

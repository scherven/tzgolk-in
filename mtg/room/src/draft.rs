//! Pick-and-pass: every seat picks one card from the pack in front of it,
//! then all packs move one seat (left in packs 1 and 3, right in pack 2).

use draft_core::types::DraftCardInstance;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::agent::Agent;
use crate::obs::{Direction, PickObs, SeatMemory, SeenPack};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PickRecord {
    pub pack: u8,
    pub pick: u8,
    /// Index into the pack as the seat saw it (pack order is the generator's).
    pub index: u16,
    pub card: String,
    /// Cards in the pack when it arrived.
    pub pack_size: u8,
    /// The pack as it arrived, by name (same order as `index`).
    #[serde(default)]
    pub seen: Vec<String>,
    /// The agent's weight for each card of `seen` (empty if it gave none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weights: Vec<f32>,
}

pub struct DraftResult {
    pub pools: Vec<Vec<DraftCardInstance>>,
    pub picks: Vec<Vec<PickRecord>>,
    pub memories: Vec<SeatMemory>,
}

pub fn direction(pack_number: u8) -> Direction {
    if pack_number % 2 == 0 {
        Direction::Left
    } else {
        Direction::Right
    }
}

/// Run the whole draft. `packs[seat][pack_number]`.
pub fn run_draft(
    packs: Vec<Vec<Vec<DraftCardInstance>>>,
    agents: &mut [Box<dyn Agent>],
    rngs: &mut [ChaCha8Rng],
    card_list: &[String],
) -> DraftResult {
    let seats = packs.len();
    let pack_count = packs.first().map_or(0, Vec::len);
    let mut pools: Vec<Vec<DraftCardInstance>> = vec![Vec::new(); seats];
    let mut picks: Vec<Vec<PickRecord>> = vec![Vec::new(); seats];
    let mut memories: Vec<SeatMemory> = vec![SeatMemory::default(); seats];
    let mut by_round: Vec<Vec<Vec<DraftCardInstance>>> = (0..pack_count)
        .map(|round| packs.iter().map(|seat| seat[round].clone()).collect())
        .collect();

    for (round, current) in by_round.iter_mut().enumerate() {
        let pack_number = round as u8;
        let dir = direction(pack_number);
        let mut pick_number: u8 = 0;
        while current.iter().any(|pack| !pack.is_empty()) {
            for seat in 0..seats {
                if current[seat].is_empty() {
                    continue;
                }
                let decided = {
                    let obs = PickObs {
                        seat: seat as u8,
                        pod_size: seats as u8,
                        pack_number,
                        pick_number,
                        direction: dir,
                        pack: &current[seat],
                        pool: &pools[seat],
                        memory: &memories[seat],
                        card_list,
                    };
                    agents[seat].pick(&obs, &mut rngs[seat])
                };
                let index = decided.index.min(current[seat].len() - 1);
                let seen: Vec<String> = current[seat].iter().map(|c| c.name.clone()).collect();
                let card = current[seat].remove(index);
                memories[seat].seen.push(SeenPack {
                    pack_number,
                    pick_number,
                    cards: seen.clone(),
                    picked: card.name.clone(),
                });
                picks[seat].push(PickRecord {
                    pack: pack_number,
                    pick: pick_number,
                    index: index as u16,
                    card: card.name.clone(),
                    pack_size: seen.len() as u8,
                    seen,
                    weights: round_weights(&decided.weights),
                });
                pools[seat].push(card);
            }
            // Pass: seat s's pack goes to s+1 (left) or s-1 (right).
            let mut passed = vec![Vec::new(); seats];
            for (seat, pack) in current.drain(..).enumerate() {
                let to = match dir {
                    Direction::Left => (seat + 1) % seats,
                    Direction::Right => (seat + seats - 1) % seats,
                };
                passed[to] = pack;
            }
            *current = passed;
            pick_number += 1;
        }
    }
    DraftResult {
        pools,
        picks,
        memories,
    }
}

/// Weights rounded to 4 significant decimals, for compact records.
pub fn round_weights(weights: &[f32]) -> Vec<f32> {
    weights.iter().map(|w| (w * 10_000.0).round() / 10_000.0).collect()
}

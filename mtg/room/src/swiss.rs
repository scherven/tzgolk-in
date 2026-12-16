//! Swiss pairings for a pod: round 1 pairs across the table (seat s vs s+n/2),
//! later rounds pair by match points without rematches where possible.

use std::collections::HashSet;

use rand::seq::SliceRandom;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Standing {
    pub seat: u8,
    pub match_wins: u8,
    pub match_losses: u8,
    pub match_draws: u8,
    pub game_wins: u8,
    pub game_losses: u8,
    pub byes: u8,
}

impl Standing {
    pub fn points(&self) -> u32 {
        3 * u32::from(self.match_wins) + u32::from(self.match_draws)
    }
}

/// Pairings for the next round. Returns (a, b) pairs and an optional bye.
pub fn pair_round(
    round: u8,
    standings: &[Standing],
    played: &HashSet<(u8, u8)>,
    rng: &mut ChaCha8Rng,
) -> (Vec<(u8, u8)>, Option<u8>) {
    let n = standings.len();
    if round == 0 {
        let half = n / 2;
        let pairs = (0..half).map(|s| (s as u8, (s + half) as u8)).collect();
        let bye = (n % 2 == 1).then(|| (n - 1) as u8);
        return (pairs, bye);
    }
    // Shuffle first so ties in points break randomly, then stable-sort by points.
    let mut order: Vec<&Standing> = standings.iter().collect();
    order.shuffle(rng);
    order.sort_by_key(|s| std::cmp::Reverse(s.points()));
    let mut seats: Vec<u8> = order.iter().map(|s| s.seat).collect();

    let mut bye = None;
    if seats.len() % 2 == 1 {
        // Bye to the lowest-ranked seat that has not had one.
        let pos = seats
            .iter()
            .rposition(|&s| standings[s as usize].byes == 0)
            .unwrap_or(seats.len() - 1);
        bye = Some(seats.remove(pos));
    }
    let mut pairs = Vec::new();
    while let Some(a) = seats.first().copied() {
        seats.remove(0);
        let pos = seats
            .iter()
            .position(|&b| !played.contains(&key(a, b)))
            .unwrap_or(0);
        let b = seats.remove(pos);
        pairs.push((a, b));
    }
    (pairs, bye)
}

pub fn key(a: u8, b: u8) -> (u8, u8) {
    (a.min(b), a.max(b))
}

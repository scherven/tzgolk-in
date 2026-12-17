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

/// A draft in progress, one pick at a time. Seats pick in seat order within
/// a pick round; since each seat sees only its own pack, the order leaks
/// nothing. `run_draft` drives it with agents; the selfplay draft layer
/// (`mtg/ai`) drives it one decision at a time.
#[derive(Clone)]
pub struct DraftState {
    pub seats: usize,
    pub pack_count: usize,
    /// Unopened rounds: `rounds[round][seat]`.
    rounds: Vec<Vec<Vec<DraftCardInstance>>>,
    /// Packs on the table this round, by the seat they sit in front of.
    pub current: Vec<Vec<DraftCardInstance>>,
    pub round: usize,
    pub pick_number: u8,
    /// Next seat to pick in this pick round.
    seat: usize,
    pub pools: Vec<Vec<DraftCardInstance>>,
    pub picks: Vec<Vec<PickRecord>>,
    pub memories: Vec<SeatMemory>,
}

impl DraftState {
    /// `packs[seat][pack_number]`.
    pub fn new(packs: Vec<Vec<Vec<DraftCardInstance>>>) -> Self {
        let seats = packs.len();
        let pack_count = packs.first().map_or(0, Vec::len);
        let mut rounds: Vec<Vec<Vec<DraftCardInstance>>> = (0..pack_count)
            .map(|round| packs.iter().map(|seat| seat[round].clone()).collect())
            .collect();
        let current = if rounds.is_empty() { vec![Vec::new(); seats] } else { rounds.remove(0) };
        let mut state = Self {
            seats,
            pack_count,
            rounds,
            current,
            round: 0,
            pick_number: 0,
            seat: 0,
            pools: vec![Vec::new(); seats],
            picks: vec![Vec::new(); seats],
            memories: vec![SeatMemory::default(); seats],
        };
        state.skip_empty();
        state
    }

    /// The seat to pick next, or None when the draft is over.
    pub fn to_move(&self) -> Option<usize> {
        (self.seat < self.seats && !self.current[self.seat].is_empty()).then_some(self.seat)
    }

    pub fn direction(&self) -> Direction {
        direction(self.round as u8)
    }

    pub fn obs<'a>(&'a self, seat: usize, card_list: &'a [String]) -> PickObs<'a> {
        PickObs {
            seat: seat as u8,
            pod_size: self.seats as u8,
            pack_number: self.round as u8,
            pick_number: self.pick_number,
            direction: self.direction(),
            pack: &self.current[seat],
            pool: &self.pools[seat],
            memory: &self.memories[seat],
            card_list,
        }
    }

    /// The seat to move takes `index` from its pack.
    pub fn pick(&mut self, index: usize, weights: &[f32]) {
        let seat = self.to_move().expect("draft is over");
        let index = index.min(self.current[seat].len() - 1);
        let seen: Vec<String> = self.current[seat].iter().map(|c| c.name.clone()).collect();
        let card = self.current[seat].remove(index);
        self.memories[seat].seen.push(SeenPack {
            pack_number: self.round as u8,
            pick_number: self.pick_number,
            cards: seen.clone(),
            picked: card.name.clone(),
        });
        self.picks[seat].push(PickRecord {
            pack: self.round as u8,
            pick: self.pick_number,
            index: index as u16,
            card: card.name.clone(),
            pack_size: seen.len() as u8,
            seen,
            weights: round_weights(weights),
        });
        self.pools[seat].push(card);
        self.seat += 1;
        self.skip_empty();
    }

    /// Advance past seats with empty packs, passing and opening as needed.
    fn skip_empty(&mut self) {
        loop {
            while self.seat < self.seats && self.current[self.seat].is_empty() {
                self.seat += 1;
            }
            if self.seat < self.seats {
                return;
            }
            // Pick round over: pass. Seat s's pack goes to s+1 (left) or s-1 (right).
            let seats = self.seats;
            let dir = self.direction();
            let mut passed = vec![Vec::new(); seats];
            for (seat, pack) in self.current.drain(..).enumerate() {
                let to = match dir {
                    Direction::Left => (seat + 1) % seats,
                    Direction::Right => (seat + seats - 1) % seats,
                };
                passed[to] = pack;
            }
            self.current = passed;
            self.pick_number += 1;
            self.seat = 0;
            if self.current.iter().all(Vec::is_empty) {
                if self.rounds.is_empty() {
                    self.seat = seats; // over
                    return;
                }
                self.current = self.rounds.remove(0);
                self.round += 1;
                self.pick_number = 0;
            }
        }
    }

    /// Replace what `observer` can't see with a sample consistent with what
    /// it has seen, for search (`Game::determinize`). `fresh[seat][round]` are
    /// newly opened packs; `rand(n)` is a uniform index below n.
    /// - Unopened rounds: the fresh packs of those rounds.
    /// - Other seats' packs this round: a pack the observer saw earlier this
    ///   round (the latest sighting) keeps those cards minus the observer's
    ///   pick, cut at random to its current size (the others' picks since
    ///   are unknown); a pack it never saw is a fresh pack cut the same way.
    /// - Kept as they are: the observer's own pack, every pool and every
    ///   memory. Other seats' pools are not resampled, so a search knows
    ///   its neighbours' colours somewhat better than a human would.
    pub fn resample_hidden(&mut self, observer: usize, fresh: &[Vec<Vec<DraftCardInstance>>], rand: &mut dyn FnMut(usize) -> usize) {
        let seats = self.seats;
        // Name -> a card instance, to rebuild seen packs from names.
        let mut by_name: std::collections::HashMap<String, DraftCardInstance> = std::collections::HashMap::new();
        for c in self.pools.iter().chain(self.current.iter()).flatten().chain(fresh.iter().flatten().flatten()) {
            by_name.entry(c.name.clone()).or_insert_with(|| c.clone());
        }
        let cut = |mut cards: Vec<DraftCardInstance>, n: usize, rand: &mut dyn FnMut(usize) -> usize| {
            while cards.len() > n {
                let i = rand(cards.len());
                cards.remove(i);
            }
            cards
        };
        // Latest sighting this round of the pack now in front of each seat.
        let k = self.pick_number as usize;
        let mut known: Vec<Option<Vec<String>>> = vec![None; seats];
        for s in self.memories[observer].seen.iter().filter(|s| s.pack_number as usize == self.round) {
            let i = s.pick_number as usize;
            if i >= k {
                continue;
            }
            let steps = k - i;
            let to = match self.direction() {
                Direction::Left => (observer + steps) % seats,
                Direction::Right => (observer + seats - steps % seats) % seats,
            };
            let mut left = s.cards.clone();
            if let Some(j) = left.iter().position(|c| *c == s.picked) {
                left.remove(j);
            }
            known[to] = Some(left); // later sightings overwrite earlier ones
        }
        for seat in 0..seats {
            if seat == observer {
                continue;
            }
            let n = self.current[seat].len();
            let cards = match &known[seat] {
                Some(names) => names.iter().filter_map(|nm| by_name.get(nm).cloned()).collect(),
                None => fresh[seat].get(self.round).cloned().unwrap_or_default(),
            };
            self.current[seat] = cut(cards, n, rand);
        }
        for (idx, round) in self.rounds.iter_mut().enumerate() {
            let r = self.round + 1 + idx;
            for (seat, pack) in round.iter_mut().enumerate() {
                if let Some(p) = fresh.get(seat).and_then(|s| s.get(r)) {
                    *pack = p.clone();
                }
            }
        }
    }

    pub fn finish(self) -> DraftResult {
        DraftResult {
            pools: self.pools,
            picks: self.picks,
            memories: self.memories,
        }
    }
}

/// Run the whole draft. `packs[seat][pack_number]`.
pub fn run_draft(
    packs: Vec<Vec<Vec<DraftCardInstance>>>,
    agents: &mut [Box<dyn Agent>],
    rngs: &mut [ChaCha8Rng],
    card_list: &[String],
) -> DraftResult {
    let mut state = DraftState::new(packs);
    while let Some(seat) = state.to_move() {
        let decided = agents[seat].pick(&state.obs(seat, card_list), &mut rngs[seat]);
        state.pick(decided.index, &decided.weights);
    }
    state.finish()
}

/// Weights rounded to 4 significant decimals, for compact records.
pub fn round_weights(weights: &[f32]) -> Vec<f32> {
    weights.iter().map(|w| (w * 10_000.0).round() / 10_000.0).collect()
}

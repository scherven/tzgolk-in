//! Helpers for the `Game` chance contract: every chance outcome must follow
//! from the deal seed alone, so that (deal, actions) replays a game and two
//! games on one deal share their luck as far as possible (paired evaluation).
//!
//! Two patterns cover most board games:
//!
//! - **Draws without replacement** (shuffled decks, tile bags, turn order):
//!   fix the whole order up front with [`shuffled`]. Each draw takes the next
//!   item, which is the same distribution as drawing at random, but the
//!   sequence no longer depends on the moves played. (Brass: `dealer.rs`.)
//! - **Independent events** (dice, random rerolls): give every event its own
//!   number with [`event`], keyed by (deal, stream, index), e.g. stream =
//!   "birdfeeder", index = how many rolls so far. Paired games then get the
//!   same k-th roll even when they reach it by different moves.
//!
//! For search, the hidden future must be resampled: the layer's
//! `determinize` should regenerate whatever it fixed in advance from a fresh
//! RNG (Brass: `Dealer::reshuffle_future`).

use rand::rngs::SmallRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;

/// SplitMix64: a well-mixed 64-bit hash.
pub fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A stream id from a name (stable across builds).
pub fn stream(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// A uniform u64 for the `index`-th event of `stream` in the game `deal`.
pub fn event(deal: u64, stream: u64, index: u64) -> u64 {
    mix(mix(deal ^ mix(stream)) ^ index)
}

/// A uniform integer in 0..n for that event (n > 0).
pub fn event_below(deal: u64, stream: u64, index: u64, n: u64) -> u64 {
    // Multiply-shift: unbiased enough for board-game sized n.
    ((event(deal, stream, index) as u128 * n as u128) >> 64) as u64
}

/// An RNG seeded for (deal, stream), for setup work done once.
pub fn rng(deal: u64, stream: u64) -> SmallRng {
    SmallRng::seed_from_u64(event(deal, stream, 0))
}

/// `counts[k]` copies of each item k, in an order fixed by (deal, stream).
pub fn shuffled(counts: &[u32], deal: u64, stream: u64) -> Vec<u32> {
    let mut v: Vec<u32> = counts.iter().enumerate().flat_map(|(k, &c)| std::iter::repeat(k as u32).take(c as usize)).collect();
    v.shuffle(&mut rng(deal, stream));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_deterministic_and_uniform() {
        assert_eq!(event(1, 2, 3), event(1, 2, 3));
        assert_ne!(event(1, 2, 3), event(1, 2, 4));
        let mut c = [0u32; 6];
        for i in 0..60_000 {
            c[event_below(42, stream("dice"), i, 6) as usize] += 1;
        }
        for &k in &c {
            assert!((k as i32 - 10_000).abs() < 400, "{c:?}");
        }
    }

    #[test]
    fn shuffles_keep_the_multiset() {
        let v = shuffled(&[2, 0, 3], 7, stream("deck"));
        let mut s = v.clone();
        s.sort();
        assert_eq!(s, vec![0, 0, 2, 2, 2]);
        assert_eq!(v, shuffled(&[2, 0, 3], 7, stream("deck")));
    }
}

//! Hidden information: other players' hands, the face-down Canal discards and
//! the order of the Draw Deck. Wild cards in hand are public (they are only
//! ever taken by the Scout action), so they are never resampled.

use crate::data::*;
use crate::state::*;
use rand::Rng;

/// A full state consistent with what `observer` can see, with everything
/// hidden from them redrawn from the unseen cards.
pub fn determinize<R: Rng>(s: &GameState, observer: u8, rng: &mut R) -> GameState {
    let mut t = *s;
    let mut pool = [0u32; N_CARD];
    for c in 0..N_CARD {
        pool[c] = s.deck[c] as u32;
    }
    let mut hand_sizes = [0u8; MAX_P];
    for p in 0..s.n as usize {
        let pl = &mut t.players[p];
        if pl.facedown != NONE {
            pool[pl.facedown as usize] += 1;
        }
        if p as u8 == observer {
            continue;
        }
        for c in 0..N_CARD {
            if !is_wild(c as u8) {
                pool[c] += pl.hand[c] as u32;
                hand_sizes[p] += pl.hand[c];
                pl.hand[c] = 0;
            }
        }
    }
    let mut take = |rng: &mut R| -> u8 {
        let tot: u32 = pool.iter().sum();
        let mut x = rng.gen_range(0..tot);
        for c in 0..N_CARD {
            if x < pool[c] {
                pool[c] -= 1;
                return c as u8;
            }
            x -= pool[c];
        }
        unreachable!()
    };
    for p in 0..s.n as usize {
        if p as u8 != observer {
            for _ in 0..hand_sizes[p] {
                let c = take(rng);
                t.players[p].hand[c as usize] += 1;
            }
        }
        if s.players[p].facedown != NONE {
            t.players[p].facedown = take(rng);
        }
    }
    for c in 0..N_CARD {
        t.deck[c] = pool[c] as u8;
    }
    t
}

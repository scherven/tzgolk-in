//! Chance from a deal seed (common random numbers).
//!
//! The engine treats chance as draws from multisets (deck, merchant pool,
//! turn-order pool). The dealer fixes every outcome in advance from the seed:
//! a shuffled merchant-tile list, a turn-order permutation, and one shuffled
//! card order per era. Each chance node takes the next item. Drawing in a
//! pre-shuffled order is the same distribution as drawing uniformly, but the
//! cards dealt no longer depend on the moves played, so two games on the same
//! deal get the same cards in the same order (paired evaluation), and
//! (deal, actions) replays a game exactly.
//!
//! What the dealer holds beyond the engine state is hidden information (the
//! future card order). `reshuffle_future` replaces it for determinization.

use brass::data::*;
use brass::engine::{self, Outcome};
use brass::state::{Frame, GameState};
use rand::rngs::SmallRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;

const MAX_DECK: usize = 64;

#[derive(Clone, Copy, Debug)]
pub struct Dealer {
    merchants: [u8; N_MSPACE],
    order: [u8; 4],
    cards: [[u8; MAX_DECK]; 2],
    len: [u8; 2],
    pos: [u8; 2],
    mpos: u8,
}

fn expand(counts: &[u8], out: &mut [u8]) -> u8 {
    let mut k = 0;
    for (c, &n) in counts.iter().enumerate() {
        for _ in 0..n {
            out[k] = c as u8;
            k += 1;
        }
    }
    k as u8
}

impl Dealer {
    /// `s` is the engine's freshly created game (its pools and composition).
    pub fn new(s: &GameState, deal: u64) -> Dealer {
        let mut rng = SmallRng::seed_from_u64(deal);
        let mut d = Dealer { merchants: [0; N_MSPACE], order: [0, 1, 2, 3], cards: [[0; MAX_DECK]; 2], len: [0; 2], pos: [0; 2], mpos: 0 };
        let nm = expand(&s.mpool, &mut d.merchants) as usize;
        d.merchants[..nm].shuffle(&mut rng);
        d.order[..s.n as usize].shuffle(&mut rng);
        for era in 0..2 {
            d.len[era] = expand(s.composition(), &mut d.cards[era]);
            let l = d.len[era] as usize;
            d.cards[era][..l].shuffle(&mut rng);
        }
        d
    }

    /// The cards still to be dealt in `era`, in dealing order (for mirroring
    /// a deal into another engine, e.g. the external-AI bridge).
    pub fn future(&self, era: u8) -> Vec<u8> {
        let e = era as usize;
        self.cards[e][self.pos[e] as usize..self.len[e] as usize].to_vec()
    }

    /// The outcome for the chance node on top of `s`.
    pub fn outcome(&mut self, s: &GameState) -> Outcome {
        match s.stack.top() {
            Some(Frame::SetupMerchant { .. }) => {
                let k = self.merchants[self.mpos as usize];
                self.mpos += 1;
                Outcome(k)
            }
            Some(Frame::SetupOrder { pos }) => Outcome(self.order[pos as usize]),
            Some(Frame::Deal { .. } | Frame::DealFacedown { .. }) => {
                let e = s.era as usize;
                assert!(self.pos[e] < self.len[e], "dealer ran out of era {e} cards");
                let c = self.cards[e][self.pos[e] as usize];
                self.pos[e] += 1;
                debug_assert!(s.deck[c as usize] > 0, "dealer and deck disagree");
                Outcome(c)
            }
            f => panic!("dealer asked for a non-chance frame {f:?}"),
        }
    }

    /// Apply chance events until a decision or the end.
    pub fn settle(&mut self, s: &mut GameState) {
        while engine::node(s) == engine::Node::Chance {
            let o = self.outcome(s);
            engine::apply_chance(s, o);
        }
    }

    /// Replace everything not yet dealt with a fresh shuffle of what's left
    /// (used after the engine's determinize has redrawn the hidden cards).
    /// `s.deck` must already be the deck contents to deal from.
    pub fn reshuffle_future(&mut self, s: &GameState, rng: &mut SmallRng) {
        let e = s.era as usize;
        let l = expand(&s.deck, &mut self.cards[e]);
        self.len[e] = l;
        self.pos[e] = 0;
        self.cards[e][..l as usize].shuffle(rng);
        if e == 0 {
            self.len[1] = expand(s.composition(), &mut self.cards[1]);
            self.pos[1] = 0;
            let l1 = self.len[1] as usize;
            self.cards[1][..l1].shuffle(rng);
        }
        // Setup draws (merchants, order) happen before any decision, so they
        // are never in the future of a decision node.
    }
}

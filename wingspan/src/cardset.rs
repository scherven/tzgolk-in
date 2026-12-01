//! Fixed-capacity bitsets over bird cards and bonus cards.

use crate::data::N_BIRDS;
use crate::ids::{BonusId, CardId};

const WORDS: usize = (N_BIRDS + 63) / 64;

/// A set of bird cards. `Copy`, no heap; iteration is in ascending id order,
/// which is what keeps move generation deterministic.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CardSet([u64; WORDS]);

impl CardSet {
    pub const EMPTY: CardSet = CardSet([0; WORDS]);

    pub fn from_one(c: CardId) -> CardSet {
        let mut s = CardSet::EMPTY;
        s.insert(c);
        s
    }

    pub fn insert(&mut self, c: CardId) {
        let i = c.0 as usize;
        debug_assert!(i < N_BIRDS);
        self.0[i / 64] |= 1 << (i % 64);
    }
    pub fn remove(&mut self, c: CardId) {
        let i = c.0 as usize;
        self.0[i / 64] &= !(1 << (i % 64));
    }
    pub fn contains(&self, c: CardId) -> bool {
        let i = c.0 as usize;
        self.0[i / 64] >> (i % 64) & 1 == 1
    }
    pub fn len(&self) -> u32 {
        self.0.iter().map(|w| w.count_ones()).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&w| w == 0)
    }
    pub fn union(&self, o: &CardSet) -> CardSet {
        let mut r = *self;
        for (a, b) in r.0.iter_mut().zip(o.0.iter()) {
            *a |= b;
        }
        r
    }
    pub fn intersect(&self, o: &CardSet) -> CardSet {
        let mut r = *self;
        for (a, b) in r.0.iter_mut().zip(o.0.iter()) {
            *a &= b;
        }
        r
    }
    pub fn minus(&self, o: &CardSet) -> CardSet {
        let mut r = *self;
        for (a, b) in r.0.iter_mut().zip(o.0.iter()) {
            *a &= !b;
        }
        r
    }
    pub fn is_disjoint(&self, o: &CardSet) -> bool {
        self.0.iter().zip(o.0.iter()).all(|(a, b)| a & b == 0)
    }
    /// The k-th smallest member (0-based). Panics if k >= len.
    pub fn nth(&self, mut k: u32) -> CardId {
        for (wi, &w) in self.0.iter().enumerate() {
            let n = w.count_ones();
            if k < n {
                let mut w = w;
                for _ in 0..k {
                    w &= w - 1;
                }
                return CardId((wi * 64 + w.trailing_zeros() as usize) as u16);
            }
            k -= n;
        }
        panic!("CardSet::nth out of range");
    }
    pub fn iter(&self) -> impl Iterator<Item = CardId> + '_ {
        self.0.iter().enumerate().flat_map(|(wi, &w)| {
            let mut w = w;
            std::iter::from_fn(move || {
                if w == 0 {
                    None
                } else {
                    let b = w.trailing_zeros();
                    w &= w - 1;
                    Some(CardId((wi * 64 + b as usize) as u16))
                }
            })
        })
    }
}

impl std::fmt::Debug for CardSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.iter().map(|c| c.0)).finish()
    }
}

/// A set of bonus cards (fewer than 128 in all sets).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct BonusSet(pub u128);

impl BonusSet {
    pub const EMPTY: BonusSet = BonusSet(0);
    pub fn insert(&mut self, b: BonusId) {
        self.0 |= 1 << b.0;
    }
    pub fn remove(&mut self, b: BonusId) {
        self.0 &= !(1 << b.0);
    }
    pub fn contains(&self, b: BonusId) -> bool {
        self.0 >> b.0 & 1 == 1
    }
    pub fn len(&self) -> u32 {
        self.0.count_ones()
    }
    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }
    pub fn nth(&self, mut k: u32) -> BonusId {
        let mut w = self.0;
        while k > 0 {
            w &= w - 1;
            k -= 1;
        }
        assert!(w != 0, "BonusSet::nth out of range");
        BonusId(w.trailing_zeros() as u8)
    }
    pub fn iter(&self) -> impl Iterator<Item = BonusId> {
        let mut w = self.0;
        std::iter::from_fn(move || {
            if w == 0 {
                None
            } else {
                let b = w.trailing_zeros();
                w &= w - 1;
                Some(BonusId(b as u8))
            }
        })
    }
}

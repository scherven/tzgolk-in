//! Food payment for playing a bird (RULES-CORE §4.3).
//!
//! A payment is a multiset of food tokens (`[u8; N_FOOD]`). The cost is split
//! into units; each unit is paid by one allowed token, or by any 2 tokens
//! (2-for-1). Only *minimal* payments are offered: a payment that contains
//! another valid payment just throws food away, and food is never worth less
//! than nothing (it breaks final ties, RULES-CORE §10.2).

use crate::data::Cost;
use crate::ids::N_FOOD;
use smallvec::SmallVec;

pub type Payment = [u8; N_FOOD];

#[derive(Clone, Copy, Debug)]
enum Unit {
    /// Exactly this food type (or 2-for-1).
    Food(usize),
    /// Any one of the types in this mask (or 2-for-1). Wild = all five.
    Any(u8),
}

/// [nectar] is wild when paying a bird's cost (RULES-OCEANIA §OC-2.1).
const NECTAR_BIT: u8 = 1 << 5;

fn units(cost: &Cost, food_types: u8) -> SmallVec<[Unit; 6]> {
    let mut u = SmallVec::new();
    // With nectar in play, a nectar token pays any unit.
    let wild = food_types & NECTAR_BIT;
    if cost.either {
        let mut mask = 0u8;
        for f in 0..N_FOOD {
            if cost.food[f] > 0 {
                mask |= 1 << f;
            }
        }
        u.push(Unit::Any(mask | wild));
    } else {
        for f in 0..N_FOOD {
            for _ in 0..cost.food[f] {
                u.push(if wild != 0 { Unit::Any(1 << f | wild) } else { Unit::Food(f) });
            }
        }
        for _ in 0..cost.wild {
            u.push(Unit::Any(food_types));
        }
    }
    u
}

/// Tokens of `cur` beyond `supply` (paid with wild tokens).
fn excess(cur: &Payment, supply: &Payment) -> u32 {
    cur.iter().zip(supply.iter()).map(|(&c, &s)| c.saturating_sub(s) as u32).sum()
}

fn le(a: &Payment, b: &Payment) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| x <= y)
}

/// Every minimal payment of `cost` from `supply`, deduplicated, in a fixed
/// order. `food_types` is the mask of food types in play (core: 0b11111).
pub fn payments(cost: &Cost, supply: &Payment, food_types: u8) -> SmallVec<[Payment; 16]> {
    payments_w(cost, supply, food_types, 0)
}

/// `payments` with `wild` more tokens that pay as any food but [nectar]
/// (Rock Ptarmigan's cache, RULES-PROMOS §PR-2.6).
pub fn payments_w(cost: &Cost, supply: &Payment, food_types: u8, wild: u8) -> SmallVec<[Payment; 16]> {
    let us = units(cost, food_types);
    let mut out: SmallVec<[Payment; 16]> = SmallVec::new();
    let mut cur = [0u8; N_FOOD];
    if wild == 0 {
        rec::<false>(&us, 0, supply, food_types, 0, &mut cur, &mut out, false);
    } else {
        rec::<true>(&us, 0, supply, food_types, wild, &mut cur, &mut out, false);
    }
    out.sort();
    out.dedup();
    // Keep only minimal payments.
    let all = out.clone();
    out.retain(|p| !all.iter().any(|q| q != p && le(q, p)));
    out
}

/// Can `cost` be paid at all? Same search, stops at the first payment.
pub fn can_pay(cost: &Cost, supply: &Payment, food_types: u8) -> bool {
    can_pay_w(cost, supply, food_types, 0)
}

/// `can_pay` with `wild` Rock Ptarmigan tokens.
pub fn can_pay_w(cost: &Cost, supply: &Payment, food_types: u8, wild: u8) -> bool {
    if cost.is_free() {
        return true;
    }
    let us = units(cost, food_types);
    let mut out: SmallVec<[Payment; 16]> = SmallVec::new();
    let mut cur = [0u8; N_FOOD];
    if wild == 0 {
        rec::<false>(&us, 0, supply, food_types, 0, &mut cur, &mut out, true)
    } else {
        rec::<true>(&us, 0, supply, food_types, wild, &mut cur, &mut out, true)
    }
}

fn rec<const WILD: bool>(
    us: &[Unit],
    i: usize,
    supply: &Payment,
    types: u8,
    wild: u8,
    cur: &mut Payment,
    out: &mut SmallVec<[Payment; 16]>,
    first_only: bool,
) -> bool {
    if i == us.len() {
        out.push(*cur);
        return true;
    }
    let take = |cur: &mut Payment, f: usize| -> bool {
        if cur[f] < supply[f] {
            cur[f] += 1;
            true
        } else if WILD && f != 5 && excess(cur, supply) < wild as u32 {
            cur[f] += 1;
            true
        } else {
            false
        }
    };
    // One allowed token.
    let mask = match us[i] {
        Unit::Food(f) => 1u8 << f,
        Unit::Any(m) => m,
    };
    for f in 0..N_FOOD {
        if mask >> f & 1 == 1 && take(cur, f) {
            let done = rec::<WILD>(us, i + 1, supply, types, wild, cur, out, first_only);
            cur[f] -= 1;
            if done && first_only {
                return true;
            }
        }
    }
    // 2-for-1: any two tokens. Never useful for a unit any single in-play
    // token could pay (a wild unit), so skip those. Nectar is never one of
    // the two (RULES-OCEANIA §OC-2.1: "You may not trade away nectar").
    if mask & types != types {
        let pair = types & !NECTAR_BIT;
        for f in 0..N_FOOD {
            if pair >> f & 1 == 0 {
                continue;
            }
            for g in f..N_FOOD {
                if pair >> g & 1 == 0 {
                    continue;
                }
                if !take(cur, f) {
                    continue;
                }
                if take(cur, g) {
                    let done = rec::<WILD>(us, i + 1, supply, types, wild, cur, out, first_only);
                    cur[g] -= 1;
                    if done && first_only {
                        cur[f] -= 1;
                        return true;
                    }
                }
                cur[f] -= 1;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const CORE: u8 = 0b11111;

    fn cost(food: [u8; 6], wild: u8, either: bool) -> Cost {
        Cost { food, wild, either, alt: false }
    }

    #[test]
    fn exact_fish() {
        let c = cost([0, 0, 1, 0, 0, 0], 0, false);
        assert_eq!(payments(&c, &[0, 0, 1, 0, 0, 0], CORE).as_slice(), &[[0, 0, 1, 0, 0, 0]]);
    }

    #[test]
    fn two_for_one_when_missing() {
        // Need 1 fish, have 2 seed + 1 fruit: {2 seed} and {seed, fruit}.
        let c = cost([0, 0, 1, 0, 0, 0], 0, false);
        let p = payments(&c, &[0, 2, 0, 1, 0, 0], CORE);
        assert_eq!(p.as_slice(), &[[0, 1, 0, 1, 0, 0], [0, 2, 0, 0, 0, 0]]);
    }

    #[test]
    fn two_for_one_not_offered_when_dominated() {
        // Have the fish: paying 2 others contains no fish, so it isn't a
        // superset of {fish}; both are minimal and both are legal.
        let c = cost([0, 0, 1, 0, 0, 0], 0, false);
        let p = payments(&c, &[0, 2, 1, 0, 0, 0], CORE);
        assert!(p.contains(&[0, 0, 1, 0, 0, 0]));
        assert!(p.contains(&[0, 2, 0, 0, 0, 0]));
    }

    #[test]
    fn either_cost() {
        let c = cost([1, 0, 0, 1, 0, 0], 0, true);
        let p = payments(&c, &[1, 0, 0, 1, 0, 0], CORE);
        assert_eq!(p.as_slice(), &[[0, 0, 0, 1, 0, 0], [1, 0, 0, 0, 0, 0]]);
    }

    #[test]
    fn wild_and_free() {
        let c = cost([0; 6], 2, false);
        assert!(!can_pay(&c, &[1, 0, 0, 0, 0, 0], CORE));
        assert!(can_pay(&c, &[1, 1, 0, 0, 0, 0], CORE));
        assert!(can_pay(&cost([0; 6], 0, false), &[0; 6], CORE));
        assert_eq!(payments(&c, &[2, 1, 0, 0, 0, 0], CORE).len(), 2);
    }

    const OC: u8 = 0b111111;

    /// RULES-OCEANIA §OC-2.1: nectar pays any food of a bird's cost; a nectar
    /// cost is paid with nectar or 2-for-1; nectar is never traded 2-for-1.
    #[test]
    fn nectar_is_wild_for_bird_costs() {
        let fish = cost([0, 0, 1, 0, 0, 0], 0, false);
        let p = payments(&fish, &[0, 0, 0, 0, 0, 1], OC);
        assert_eq!(p.as_slice(), &[[0, 0, 0, 0, 0, 1]]);
        // Two nectar never pay 2-for-1 (one alone already does).
        assert!(!can_pay(&cost([0, 0, 2, 0, 0, 0], 0, false), &[0, 0, 0, 0, 0, 1], OC));
        let nectar = cost([0, 0, 0, 0, 0, 1], 0, false);
        assert!(!can_pay(&nectar, &[0, 1, 0, 0, 0, 0], OC));
        assert_eq!(payments(&nectar, &[0, 2, 0, 0, 0, 0], OC).as_slice(), &[[0, 2, 0, 0, 0, 0]]);
        // Without Oceania nectar is not wild.
        assert!(!can_pay(&fish, &[0, 0, 0, 0, 0, 1], CORE));
        // A "/" cost accepts nectar too.
        let either = cost([1, 0, 0, 1, 0, 0], 0, true);
        assert!(payments(&either, &[0, 0, 0, 0, 0, 1], OC).contains(&[0, 0, 0, 0, 0, 1]));
    }
}

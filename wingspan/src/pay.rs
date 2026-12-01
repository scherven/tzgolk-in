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
///
/// The payments are the minimal sums of one choice per unit (`minimal`),
/// in ascending order.
pub fn payments_w(cost: &Cost, supply: &Payment, food_types: u8, wild: u8) -> SmallVec<[Payment; 16]> {
    // A pure function, asked again and again with the same arguments while
    // a bird is paid for token by token (the supply plus the tokens paid so
    // far stays the same): remember the last few answers.
    let mut k = [0u8; 16];
    k[..6].copy_from_slice(&cost.food);
    k[6] = cost.wild;
    // Bit 7: the entry is in use.
    k[7] = 0x80 | cost.either as u8;
    k[8..14].copy_from_slice(supply);
    k[14] = food_types;
    k[15] = wild;
    let key = u128::from_le_bytes(k);
    PAY_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(i) = c.keys.iter().position(|&x| x == key) {
            return c.vals[i].clone();
        }
        let v = payments_w_uncached(cost, supply, food_types, wild);
        let i = c.next;
        c.next = (i + 1) % PAY_CACHE_LEN;
        c.keys[i] = key;
        c.vals[i] = v.clone();
        v
    })
}

const PAY_CACHE_LEN: usize = 4;

struct PayCache {
    keys: [u128; PAY_CACHE_LEN],
    vals: [SmallVec<[Payment; 16]>; PAY_CACHE_LEN],
    next: usize,
}

thread_local! {
    static PAY_CACHE: std::cell::RefCell<PayCache> = std::cell::RefCell::new(PayCache {
        keys: [0; PAY_CACHE_LEN],
        vals: Default::default(),
        next: 0,
    });
}

fn payments_w_uncached(cost: &Cost, supply: &Payment, food_types: u8, wild: u8) -> SmallVec<[Payment; 16]> {
    let us = units(cost, food_types);
    let mut out: SmallVec<[Payment; 16]> = SmallVec::new();
    if wild == 0 && supply.iter().all(|&n| n < 100) {
        let mut ps = minimal_packed(&us, pack(supply), food_types);
        // Big-endian packing orders like the arrays.
        ps.sort_unstable();
        out.extend(ps.into_iter().map(unpack));
        return out;
    }
    out.extend(minimal(&us, supply, food_types, wild));
    out.sort_unstable();
    out
}

/// A payment as bytes of a u64, food 0 most significant: comparing packed
/// payments compares the arrays lexicographically.
fn pack(p: &Payment) -> u64 {
    let mut b = [0u8; 8];
    b[..N_FOOD].copy_from_slice(p);
    u64::from_be_bytes(b)
}

fn unpack(x: u64) -> Payment {
    let b = x.to_be_bytes();
    let mut p = [0u8; N_FOOD];
    p.copy_from_slice(&b[..N_FOOD]);
    p
}

const HIGH: u64 = 0x8080_8080_8080_8080;

/// `le` on packed payments with every count below 128: per byte,
/// (b + 128) - a keeps its high bit exactly when a <= b, with no borrow.
#[inline]
fn le_packed(a: u64, b: u64) -> bool {
    ((b | HIGH) - a) & HIGH == HIGH
}

/// `minimal` with no Ptarmigan tokens, on packed payments (counts < 128:
/// the supply's are below 100 and a fitting payment is within it).
fn minimal_packed(us: &[Unit], supply: u64, types: u8) -> SmallVec<[u64; 32]> {
    let one = |f: usize| 1u64 << (8 * (7 - f));
    let mut cur: SmallVec<[u64; 32]> = SmallVec::new();
    cur.push(0);
    let mut next: SmallVec<[u64; 32]> = SmallVec::new();
    let pair = types & !NECTAR_BIT;
    let add = |a: &mut SmallVec<[u64; 32]>, p: u64| {
        if !le_packed(p, supply) || a.iter().any(|&q| le_packed(q, p)) {
            return;
        }
        a.retain(|q| !le_packed(p, *q));
        a.push(p);
    };
    for u in us {
        let mask = match *u {
            Unit::Food(f) => 1u8 << f,
            Unit::Any(m) => m,
        };
        let pairs = mask & types != types;
        next.clear();
        for &c in &cur {
            for f in 0..N_FOOD {
                if mask >> f & 1 == 1 {
                    add(&mut next, c + one(f));
                }
            }
            if pairs {
                for f in 0..N_FOOD {
                    if pair >> f & 1 == 0 {
                        continue;
                    }
                    for g in f..N_FOOD {
                        if pair >> g & 1 == 1 {
                            add(&mut next, c + one(f) + one(g));
                        }
                    }
                }
            }
        }
        std::mem::swap(&mut cur, &mut next);
        if cur.is_empty() {
            break;
        }
    }
    cur
}

/// Can `cost` be paid at all?
pub fn can_pay(cost: &Cost, supply: &Payment, food_types: u8) -> bool {
    can_pay_w(cost, supply, food_types, 0)
}

/// `can_pay` with `wild` Rock Ptarmigan tokens.
pub fn can_pay_w(cost: &Cost, supply: &Payment, food_types: u8, wild: u8) -> bool {
    if cost.is_free() {
        return true;
    }
    if wild == 0 {
        return can_pay_counts(cost, supply, food_types);
    }
    let us = units(cost, food_types);
    let mut cur = [0u8; N_FOOD];
    any::<true>(&us, supply, food_types, wild, &mut cur)
}

/// `can_pay` (no Ptarmigan tokens) by counting, the same answer as the
/// search over `units`:
/// - a "/" cost is one unit: one token of a shown food (or [nectar] when it
///   is wild), else 2-for-1 when a token in play cannot pay it alone;
/// - otherwise each unit of food f is paid with an f token first (an
///   exchange argument: an f token used anywhere else can trade places with
///   whatever paid that unit). Each unit left over takes a wild [nectar] or
///   two other tokens; each [wild] unit one token of a type in play.
///   [nectar] goes to left-over units first (it saves 2 tokens there, 1 on
///   a [wild] unit), and then what remains must cover the rest.
fn can_pay_counts(cost: &Cost, supply: &Payment, types: u8) -> bool {
    let nb = types & NECTAR_BIT;
    let pair = types & !NECTAR_BIT;
    if cost.either {
        let mut mask = nb;
        for f in 0..N_FOOD {
            if cost.food[f] > 0 {
                mask |= 1 << f;
            }
        }
        if (0..N_FOOD).any(|f| mask >> f & 1 == 1 && supply[f] > 0) {
            return true;
        }
        if mask & types == types {
            return false;
        }
        let r: u32 = (0..N_FOOD).filter(|&f| pair >> f & 1 == 1).map(|f| supply[f] as u32).sum();
        return r >= 2;
    }
    let mut deficit = 0u32;
    let mut rest = 0u32;
    let mut nectar = 0u32;
    for f in 0..N_FOOD {
        let need = cost.food[f];
        let own = need.min(supply[f]);
        deficit += (need - own) as u32;
        let left = (supply[f] - own) as u32;
        if pair >> f & 1 == 1 {
            rest += left;
        } else if f == 5 && nb != 0 {
            nectar = left;
        }
    }
    let wild = cost.wild as u32;
    let kd = deficit.min(nectar);
    let kw = wild.min(nectar - kd);
    2 * (deficit - kd) + (wild - kw) <= rest
}

/// Depth-first search for one payment of the units `us` (as `minimal`
/// pays them), stopping at the first.
fn any<const WILD: bool>(us: &[Unit], supply: &Payment, types: u8, wild: u8, cur: &mut Payment) -> bool {
    let Some((u, rest)) = us.split_first() else {
        return true;
    };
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
    let mask = match *u {
        Unit::Food(f) => 1u8 << f,
        Unit::Any(m) => m,
    };
    for f in 0..N_FOOD {
        if mask >> f & 1 == 1 && take(cur, f) {
            let done = any::<WILD>(rest, supply, types, wild, cur);
            cur[f] -= 1;
            if done {
                return true;
            }
        }
    }
    if mask & types != types {
        let pair = types & !NECTAR_BIT;
        for f in 0..N_FOOD {
            if pair >> f & 1 == 0 || !take(cur, f) {
                continue;
            }
            for g in f..N_FOOD {
                if pair >> g & 1 == 1 && take(cur, g) {
                    let done = any::<WILD>(rest, supply, types, wild, cur);
                    cur[g] -= 1;
                    if done {
                        cur[f] -= 1;
                        return true;
                    }
                }
            }
            cur[f] -= 1;
        }
    }
    false
}

/// Can `cur` be taken from `supply`: [nectar] only from the supply, any
/// other food beyond the supply from the `wild` tokens.
#[inline]
fn fits(cur: &Payment, supply: &Payment, wild: u8) -> bool {
    if cur[5] > supply[5] {
        return false;
    }
    if wild == 0 {
        le(cur, supply)
    } else {
        excess(cur, supply) <= wild as u32
    }
}

type Antichain = SmallVec<[Payment; 32]>;

/// Add `p` to the antichain `a` of payments unless one of them is <= `p`;
/// drop those >= `p`.
#[inline]
fn add_minimal(a: &mut Antichain, p: Payment) {
    if a.iter().any(|q| le(q, &p)) {
        return;
    }
    a.retain(|q| !le(&p, q));
    a.push(p);
}

/// The minimal elements (unordered) of the set of payments that pay unit
/// `i` with one allowed token or (unless every token in play pays it) any
/// two tokens but [nectar] (2-for-1), for every unit, and fit the supply.
///
/// Unit by unit, keeping only the minimal partial payments: fitting is
/// monotone (a payment below a fitting one fits), so an extension of a
/// dominated partial payment is dominated by the same extension of the
/// dominating one, and dropping it loses no minimal payment.
fn minimal(us: &[Unit], supply: &Payment, types: u8, wild: u8) -> Antichain {
    let mut cur: Antichain = SmallVec::new();
    cur.push([0u8; N_FOOD]);
    let mut next: Antichain = SmallVec::new();
    let pair = types & !NECTAR_BIT;
    for u in us {
        let mask = match *u {
            Unit::Food(f) => 1u8 << f,
            Unit::Any(m) => m,
        };
        let pairs = mask & types != types;
        next.clear();
        for c in &cur {
            for f in 0..N_FOOD {
                if mask >> f & 1 == 1 {
                    let mut p = *c;
                    p[f] += 1;
                    if fits(&p, supply, wild) {
                        add_minimal(&mut next, p);
                    }
                }
            }
            if pairs {
                for f in 0..N_FOOD {
                    if pair >> f & 1 == 0 {
                        continue;
                    }
                    for g in f..N_FOOD {
                        if pair >> g & 1 == 0 {
                            continue;
                        }
                        let mut p = *c;
                        p[f] += 1;
                        p[g] += 1;
                        if fits(&p, supply, wild) {
                            add_minimal(&mut next, p);
                        }
                    }
                }
            }
        }
        std::mem::swap(&mut cur, &mut next);
        if cur.is_empty() {
            break;
        }
    }
    cur
}

/// The original exhaustive search, kept to check `minimal` against.
#[cfg(test)]
fn rec<const WILD: bool>(
    us: &[Unit],
    i: usize,
    supply: &Payment,
    types: u8,
    wild: u8,
    cur: &mut Payment,
    out: &mut Vec<Payment>,
) {
    if i == us.len() {
        out.push(*cur);
        return;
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
    let mask = match us[i] {
        Unit::Food(f) => 1u8 << f,
        Unit::Any(m) => m,
    };
    for f in 0..N_FOOD {
        if mask >> f & 1 == 1 && take(cur, f) {
            rec::<WILD>(us, i + 1, supply, types, wild, cur, out);
            cur[f] -= 1;
        }
    }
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
                    rec::<WILD>(us, i + 1, supply, types, wild, cur, out);
                    cur[g] -= 1;
                }
                cur[f] -= 1;
            }
        }
    }
}

/// `payments_w` as originally written: exhaustive search, sort, dedup,
/// keep the minimal ones.
#[cfg(test)]
fn payments_w_ref(cost: &Cost, supply: &Payment, food_types: u8, wild: u8) -> Vec<Payment> {
    let us = units(cost, food_types);
    let mut out = Vec::new();
    let mut cur = [0u8; N_FOOD];
    if wild == 0 {
        rec::<false>(&us, 0, supply, food_types, 0, &mut cur, &mut out);
    } else {
        rec::<true>(&us, 0, supply, food_types, wild, &mut cur, &mut out);
    }
    out.sort();
    out.dedup();
    let all = out.clone();
    out.retain(|p| !all.iter().any(|q| q != p && le(q, p)));
    out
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

    /// `payments_w` / `can_pay_w` agree with the original exhaustive search
    /// on every printed bird cost (and its rodent / ignored-food variants)
    /// over small supplies, with and without nectar and Ptarmigan tokens.
    #[test]
    fn matches_exhaustive_search() {
        check_against_search(3, 100_000);
    }

    /// The same with supplies up to 3 of each food (about 80 s).
    #[test]
    #[ignore]
    fn matches_exhaustive_search_large() {
        check_against_search(4, 1_000_000);
    }

    fn check_against_search(base: u32, min_cases: u64) {
        use crate::data::BIRDS;
        let mut costs: Vec<Cost> = Vec::new();
        for b in BIRDS.iter() {
            let c = b.cost;
            for r in 0..=c.food[4] {
                let mut v = c;
                v.food[4] -= r;
                costs.push(v);
                for f in 0..N_FOOD {
                    if v.food[f] > 0 {
                        let mut w = v;
                        if w.either {
                            w.food = [0; N_FOOD];
                        } else {
                            w.food[f] -= 1;
                        }
                        costs.push(w);
                    }
                }
            }
        }
        costs.push(cost([0; 6], 0, true));
        costs.push(cost([0, 0, 0, 0, 0, 1], 0, true));
        costs.push(cost([1, 1, 0, 0, 0, 1], 2, false));
        costs.push(cost([0, 0, 0, 0, 0, 2], 1, false));
        costs.push(cost([2, 0, 0, 0, 0, 0], 3, false));
        costs.sort_by_key(|c| (c.food, c.wild, c.either));
        costs.dedup_by_key(|c| (c.food, c.wild, c.either));
        let mut n = 0u64;
        for c in &costs {
            for code in 0..base.pow(6) {
                let mut sup = [0u8; N_FOOD];
                let mut x = code;
                for f in 0..N_FOOD {
                    sup[f] = (x % base) as u8;
                    x /= base;
                }
                for &types in &[CORE, OC] {
                    if types == CORE && sup[5] > 0 && c.food[5] == 0 {
                        continue;
                    }
                    for wild in 0..3u8 {
                        let want = payments_w_ref(c, &sup, types, wild);
                        let got = payments_w(c, &sup, types, wild);
                        assert_eq!(payments_w_uncached(c, &sup, types, wild).as_slice(), want.as_slice());
                        assert_eq!(got.as_slice(), want.as_slice(), "{c:?} {sup:?} {types:b} {wild}");
                        assert_eq!(can_pay_w(c, &sup, types, wild), c.is_free() || !want.is_empty());
                        n += 1;
                    }
                }
            }
        }
        assert!(n > min_cases, "{n} cases");
    }

    /// The counting test agrees with the search on larger supplies.
    #[test]
    fn counts_match_search() {
        use crate::data::BIRDS;
        let mut costs: Vec<Cost> = BIRDS.iter().map(|b| b.cost).collect();
        for c in costs.clone() {
            for f in 0..N_FOOD {
                if c.food[f] > 0 {
                    let mut w = c;
                    w.food[f] -= 1;
                    costs.push(w);
                }
            }
        }
        costs.push(cost([0, 0, 0, 0, 0, 1], 0, true));
        costs.push(cost([1, 1, 0, 0, 0, 1], 2, false));
        costs.push(cost([0, 0, 0, 0, 0, 2], 1, false));
        costs.push(cost([2, 0, 0, 0, 0, 0], 3, false));
        costs.sort_by_key(|c| (c.food, c.wild, c.either));
        costs.dedup_by_key(|c| (c.food, c.wild, c.either));
        for c in &costs {
            if c.is_free() {
                continue;
            }
            let us_core = units(c, CORE);
            let us_oc = units(c, OC);
            for code in 0..6u32.pow(6) {
                let mut sup = [0u8; N_FOOD];
                let mut x = code;
                for f in 0..N_FOOD {
                    sup[f] = (x % 6) as u8;
                    x /= 6;
                }
                for (types, us) in [(CORE, &us_core), (OC, &us_oc)] {
                    let mut cur = [0u8; N_FOOD];
                    let want = any::<false>(us, &sup, types, 0, &mut cur);
                    assert_eq!(can_pay_counts(c, &sup, types), want, "{c:?} {sup:?} {types:b}");
                }
            }
        }
    }
}

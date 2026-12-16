//! Determinization (DESIGN.md §3; RULES-CORE §1 hidden information, §1.9 Q3
//! private hands, §1.3 public discards, §5.12 Q8 public hunts).
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::determinize::{determinize, determinize_fast, hidden_birds, view};
use wingspan::engine::{self, Node};
use wingspan::ids::*;
use wingspan::{invariants, Config};

fn counts(s: &wingspan::GameState) -> Vec<u32> {
    let mut v = vec![s.deck.len(), s.tucked.len(), s.limbo.len(), s.bonus_deck.len(), s.bonus_limbo.len()];
    for q in 0..s.n() as usize {
        v.push(s.players[q].hand.len());
        v.push(s.players[q].bonus.len());
    }
    v
}

/// The observer's view, every count, and the observer's legal moves are
/// unchanged; the result is a valid state that plays on to the end.
#[test]
fn determinize_preserves_what_the_observer_sees() {
    determinize_check(&[], 40);
}

/// The same with the European and Oceania expansions (new hidden zones:
/// held-aside, drawn and given cards, bonus cards from the discard pile;
/// RULES-EUROPEAN §EU-8.1, RULES-OCEANIA §OC-8.1).
#[test]
fn determinize_preserves_what_the_observer_sees_expansions() {
    use wingspan::data::Set;
    determinize_check(&[Set::Oceania], 30);
    determinize_check(&[Set::European, Set::Oceania], 30);
    // Promo packs: known deck-top cards, given bonus cards (RULES-PROMOS §PR-8.1).
    determinize_check(&[Set::PromoUs, Set::PromoCa, Set::PromoUk, Set::PromoNz, Set::PromoEurope, Set::PromoAsia], 30);
}

type Det = fn(&wingspan::GameState, Seat, &mut SmallRng) -> wingspan::GameState;

fn determinize_check(sets: &[wingspan::data::Set], seeds: u64) {
    determinize_check_with(sets, seeds, determinize);
    determinize_check_with(sets, seeds, determinize_fast);
}

fn determinize_check_with(sets: &[wingspan::data::Set], seeds: u64, det: Det) {
    let mut moved = 0;
    let mut checked = 0;
    for seed in 0..seeds {
        let n = 2 + (seed % 4) as u8;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::with_sets(n, sets));
        let mut step_no = 0;
        loop {
            if step_no % 37 == 0 {
                for o in 0..n {
                    let o = Seat(o);
                    let t = det(&s, o, &mut rng);
                    invariants::validate(&t).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
                    assert_eq!(view(&t, o), view(&s, o), "seed {seed}: view changed");
                    assert_eq!(counts(&t), counts(&s));
                    if engine::node(&s) == Node::Decision(o) {
                        assert_eq!(engine::legal_steps(&t), engine::legal_steps(&s), "seed {seed}: mover's options changed");
                    }
                    // Cards visible to o never move; hidden ones (usually) do.
                    let hid = hidden_birds(&s, o);
                    for q in s.seats().filter(|&q| q != o) {
                        let priv_s = s.player(q).hand.intersect(&hid);
                        let priv_t = t.player(q).hand.intersect(&hidden_birds(&t, o));
                        if priv_s != priv_t {
                            moved += 1;
                        }
                    }
                    checked += 1;
                    // The determinized state plays on.
                    let mut u = t;
                    let mut r2 = SmallRng::seed_from_u64(seed + 1000);
                    for _ in 0..50 {
                        match engine::node(&u) {
                            Node::Terminal => break,
                            Node::Chance => {
                                let oc = engine::sample_chance(&u, &mut r2);
                                engine::apply_chance(&mut u, oc)
                            }
                            Node::Decision(_) => {
                                let ls = engine::legal_steps(&u);
                                engine::apply_step(&mut u, ls[r2.gen_range(0..ls.len())]);
                            }
                        }
                        invariants::validate(&u).unwrap();
                    }
                }
            }
            step_no += 1;
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
    assert!(checked > 700);
    assert!(moved > checked / 4, "hidden hands should usually be resampled ({moved}/{checked})");
}

/// §1.3 / §4.6 cards taken from the tray stay known; §2.5 own setup discards are
/// known to their owner only until the reveal.
#[test]
fn public_and_private_knowledge() {
    let mut rng = SmallRng::seed_from_u64(5);
    let mut s = engine::new_game(Config::core(3));
    while engine::node(&s) == Node::Chance {
        let o = engine::sample_chance(&s, &mut rng);
        engine::apply_chance(&mut s, o);
    }
    let first = s.first;
    let c = s.player(first).hand.iter().next().unwrap();
    engine::apply_step(&mut s, wingspan::Step::Card(c)); // setup discard
    for o in s.seats() {
        let hidden = hidden_birds(&s, o).contains(c);
        assert_eq!(hidden, o != first, "only the discarder knows it before the reveal");
    }
}

/// `determinize_fast` (`fastdet=1`) draws from the same distribution as
/// `determinize`: per hidden zone (each opponent's hand, tucked, limbo, ...),
/// how often each card lands there agrees within sampling noise.
#[test]
fn determinize_fast_matches_distribution() {
    use std::collections::HashMap;
    let sets: Vec<wingspan::data::Set> = wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).collect();
    let mut rng = SmallRng::seed_from_u64(5);
    let mut states = Vec::new();
    let mut s = engine::new_game(Config::with_sets(4, &sets));
    let mut k = 0;
    loop {
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, o)
            }
            Node::Decision(_) => {
                k += 1;
                if k % 150 == 0 {
                    states.push(s);
                }
                let ls = engine::legal_steps(&s);
                engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
            }
        }
    }
    assert!(states.len() >= 3);
    let n = 20_000;
    let zones = |t: &wingspan::GameState, hid: &wingspan::cardset::CardSet, out: &mut HashMap<(u8, u16), u32>| {
        for c in hid.iter() {
            let z = if t.tucked.contains(c) {
                10
            } else if t.limbo.contains(c) {
                11
            } else if t.aside.contains(c) {
                12
            } else if t.drawn.contains(c) {
                13
            } else if t.gift.contains(c) {
                14
            } else if let Some(q) = t.seats().find(|&q| t.player(q).hand.contains(c)) {
                q.0
            } else {
                continue; // deck
            };
            *out.entry((z, c.0)).or_default() += 1;
        }
    };
    let mut compared = 0;
    for (i, st) in states.iter().enumerate() {
        let o = Seat(0);
        let hid = hidden_birds(st, o);
        let (mut a, mut b) = (HashMap::new(), HashMap::new());
        let mut r = SmallRng::seed_from_u64(100 + i as u64);
        for _ in 0..n {
            zones(&determinize(st, o, &mut r), &hid, &mut a);
            zones(&determinize_fast(st, o, &mut r), &hid, &mut b);
        }
        let keys: std::collections::BTreeSet<_> = a.keys().chain(b.keys()).copied().collect();
        for key in keys {
            let (x, y) = (*a.get(&key).unwrap_or(&0) as f64, *b.get(&key).unwrap_or(&0) as f64);
            let p = (x + y) / (2.0 * n as f64);
            let sd = (2.0 * n as f64 * p * (1.0 - p)).sqrt().max(1.0);
            assert!((x - y).abs() <= 5.0 * sd + 3.0, "state {i} zone/card {key:?}: {x} vs {y} (sd {sd:.1})");
            compared += 1;
        }
    }
    assert!(compared > 100, "too few zone/card cells compared ({compared})");
}

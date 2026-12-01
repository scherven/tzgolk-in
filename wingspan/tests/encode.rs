//! The observation encoder sees only what its seat can see (TRAINING.md §3).
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::determinize::{determinize, hidden_birds};
use wingspan::encode::{encode, rel_action_id, CARD_CAP, D_DENSE, N_CARD_ROWS};
use wingspan::engine::{self, Node};
use wingspan::frame::N_STEP_IDS;
use wingspan::ids::*;
use wingspan::Config;

/// A state and any determinization of it for seat `o` differ only in what `o`
/// cannot see, so they must encode identically for `o`. The test also checks
/// that the determinizations really did move hidden cards, so it is not
/// passing vacuously.
#[test]
fn hidden_information_does_not_change_the_encoding() {
    let mut moved = 0;
    let mut checked = 0;
    for seed in 0..30u64 {
        let n = 2 + (seed % 4) as u8;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::core(n));
        let mut k = 0;
        loop {
            if k % 7 == 0 {
                for o in 0..n {
                    let o = Seat(o);
                    let base = encode(&s, o);
                    for _ in 0..3 {
                        let t = determinize(&s, o, &mut rng);
                        if (0..n as usize).any(|q| t.players[q].hand != s.players[q].hand) || t.deck != s.deck {
                            moved += 1;
                        }
                        let e = encode(&t, o);
                        assert_eq!(&base.dense[..], &e.dense[..], "seed {seed} step {k}: dense differs");
                        let (mut a, mut b) = (base.cards.clone(), e.cards.clone());
                        a.sort();
                        b.sort();
                        assert_eq!(a, b, "seed {seed} step {k}: cards differ");
                        checked += 1;
                    }
                }
            }
            k += 1;
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let oc = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, oc);
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
    assert!(checked > 1000, "{checked}");
    assert!(moved > checked / 2, "determinizations rarely moved anything: {moved}/{checked}");
}

/// Changing a card the observer cannot see (swap an opponent's private hand
/// card with a deck card by hand) leaves the encoding unchanged; changing one
/// of the observer's own cards changes it.
#[test]
fn swapping_an_opponents_private_card_is_invisible() {
    let mut rng = SmallRng::seed_from_u64(7);
    let mut s = engine::new_game(Config::core(4));
    // Play into round 1 so hands have private cards.
    for _ in 0..200 {
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let oc = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, oc);
            }
            Node::Decision(_) => {
                let ls = engine::legal_steps(&s);
                engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
            }
        }
    }
    let me = Seat(0);
    let opp = Seat(1);
    let hidden = hidden_birds(&s, me);
    let private = s.players[1].hand.minus(&s.players[1].hand_public);
    let a = private.iter().next().expect("opponent has a private card");
    let b = s.deck.iter().next().expect("deck not empty");
    assert!(hidden.contains(a) && hidden.contains(b));
    let mut t = s;
    t.player_mut(opp).hand.remove(a);
    t.player_mut(opp).hand.insert(b);
    t.deck.remove(b);
    t.deck.insert(a);
    let (ea, eb) = (encode(&s, me), encode(&t, me));
    assert_eq!(&ea.dense[..], &eb.dense[..]);
    assert_eq!(ea.cards, eb.cards);
    // The opponent sees its own hand change.
    assert_ne!(encode(&s, opp).cards, encode(&t, opp).cards);
}

#[test]
fn encoding_is_in_range() {
    let mut rng = SmallRng::seed_from_u64(3);
    for seed in 0..10u64 {
        let mut s = engine::new_game(Config::core(2 + (seed % 4) as u8));
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let oc = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, oc);
                }
                Node::Decision(m) => {
                    let e = encode(&s, m);
                    assert_eq!(e.dense.len(), D_DENSE);
                    assert!(e.cards.len() <= CARD_CAP && !e.truncated);
                    assert!(e.cards.iter().all(|&c| (c as usize) < N_CARD_ROWS));
                    let ls = engine::legal_steps(&s);
                    for &st in &ls {
                        assert!((rel_action_id(st, m, s.n()) as usize) < N_STEP_IDS);
                    }
                    // Distinct steps keep distinct policy ids.
                    let mut ids: Vec<u16> = ls.iter().map(|&st| rel_action_id(st, m, s.n())).collect();
                    ids.sort();
                    ids.dedup();
                    assert_eq!(ids.len(), ls.len());
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
}

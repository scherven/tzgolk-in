//! Pre-flight checks for the Brass layer. Each guards against a bug that
//! once silently corrupted training in Tzolk'in or Wingspan.

use brass::engine;
use brass_ai::{actions, encode, BrassGame};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use selfplay::runner::replay;
use selfplay::Game;

/// Play random games on deals 0..games and call `f` at every decision.
fn walk(players: u8, games: u64, mut f: impl FnMut(&BrassGame, &[u16])) {
    let mut rng = SmallRng::seed_from_u64(99);
    let mut legal = Vec::new();
    for d in 0..games {
        let mut g = BrassGame::new(players, d);
        while g.to_move().is_some() {
            g.legal(&mut legal);
            f(&g, &legal);
            let a = legal[rng.gen_range(0..legal.len())];
            g.apply(a);
        }
    }
}

#[test]
fn action_ids_round_trip_and_are_unique() {
    for n in 2..=4 {
        walk(n, 40, |g, legal| {
            let steps = engine::legal_steps(&g.s);
            assert_eq!(steps.len(), legal.len());
            let mut seen = std::collections::HashSet::new();
            for (st, &id) in steps.iter().zip(legal) {
                assert!((id as usize) < actions::N_ACTIONS);
                assert_eq!(actions::decode(id), *st, "id {id} round trip");
                assert!(seen.insert(id), "two legal steps share id {id}");
            }
            assert!(legal.len() >= 2, "a forced decision reached the caller");
        });
    }
}

#[test]
fn observation_has_no_hidden_information() {
    // The mover's observation must be identical in every world consistent
    // with what they know.
    let spec = BrassGame::spec();
    let mut rng = SmallRng::seed_from_u64(5);
    let (mut a, mut b) = (vec![0u8; spec.d_obs], vec![0u8; spec.d_obs]);
    let mut checked = 0;
    for n in 2..=4 {
        walk(n, 15, |g, _| {
            let mover = g.s.current();
            g.encode(&mut a);
            for _ in 0..3 {
                let h = g.determinize(mover, &mut rng);
                assert_eq!(h.s.current(), mover);
                h.encode(&mut b);
                if a != b {
                    let names = encode::obs_layout().0;
                    let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap();
                    panic!("feature {} ({}) depends on hidden information", i, names[i]);
                }
            }
            checked += 1;
        });
    }
    assert!(checked > 1000);
}

#[test]
fn determinize_keeps_the_mover_view_and_changes_hidden_cards() {
    let mut rng = SmallRng::seed_from_u64(6);
    let mut changed = 0;
    let spec = BrassGame::spec();
    let (mut a, mut b) = (vec![0u8; spec.d_hidden], vec![0u8; spec.d_hidden]);
    walk(2, 10, |g, _| {
        let mover = g.s.current();
        let h = g.determinize(mover, &mut rng);
        assert_eq!(h.s.players[mover as usize].hand, g.s.players[mover as usize].hand);
        g.encode_hidden(&mut a);
        h.encode_hidden(&mut b);
        if a != b {
            changed += 1;
        }
    });
    assert!(changed > 100, "determinize never changed the hidden cards");
}

#[test]
fn games_replay_exactly_from_deal_and_actions() {
    let mut rng = SmallRng::seed_from_u64(1);
    let mut legal = Vec::new();
    for n in 2..=4 {
        for d in 0..30u64 {
            let mut g = BrassGame::new(n, 1000 + d);
            let mut acts = Vec::new();
            while g.to_move().is_some() {
                g.legal(&mut legal);
                let a = legal[rng.gen_range(0..legal.len())];
                acts.push(a);
                g.apply(a);
            }
            let r: BrassGame = replay(n, 1000 + d, &acts).expect("replay");
            assert_eq!(r.scores(), g.scores());
            assert_eq!(r.s.players.map(|p| p.vp_src), g.s.players.map(|p| p.vp_src));
        }
    }
}

#[test]
fn a_deal_fixes_the_cards_whatever_is_played() {
    // Paired evaluation: different moves on the same deal draw the same cards.
    for d in 0..20u64 {
        let mut g1 = BrassGame::new(2, d);
        let mut g2 = BrassGame::new(2, d);
        g1.to_move();
        g2.to_move();
        assert_eq!(g1.s.players.map(|p| p.hand), g2.s.players.map(|p| p.hand));
        assert_eq!(g1.s.mtile, g2.s.mtile);
        assert_eq!(g1.s.order, g2.s.order);
        // Play the first turn differently: Pass vs something else, then
        // finish each turn with first options until the next player is up.
        let first = g1.s.order[0];
        let mut l = Vec::new();
        g1.legal(&mut l);
        let other = *l.iter().find(|&&a| a != actions::PASS).unwrap();
        g1.apply(actions::PASS);
        g2.apply(other);
        for g in [&mut g1, &mut g2] {
            while g.to_move() == Some(first) {
                g.legal(&mut l);
                g.apply(l[0]);
            }
        }
        assert_ne!(g1.s.players[first as usize].vp_src, [9; 8]);
        let drawn1 = g1.s.players[first as usize].hand.iter().sum::<u8>();
        assert_eq!(drawn1, 8, "refilled to 8");
        let (drawn1, drawn2) = (g1.s.deck, g2.s.deck);
        assert_eq!(drawn1, drawn2, "deal {d}: the two lines drew different cards");
    }
}

#[test]
fn dealt_cards_are_uniform() {
    // First card dealt to seat 0 across deals matches the deck composition.
    let comp = brass::data::DECK[0];
    let total: u32 = comp.iter().map(|&c| c as u32).sum();
    let mut counts = [0u32; brass::data::N_CARD];
    let games = 20000;
    for d in 0..games {
        let mut g = BrassGame::new(2, d);
        g.to_move();
        for c in 0..brass::data::N_CARD {
            counts[c] += g.s.players[0].hand[c] as u32;
        }
    }
    for c in 0..brass::data::N_CARD {
        let want = games as f64 * 8.0 * comp[c] as f64 / total as f64;
        let got = counts[c] as f64;
        assert!((got - want).abs() < 5.0 * want.sqrt() + 1.0, "card {c}: {got} dealt, expected about {want:.0}");
    }
}

#[test]
fn invariants_hold_and_aux_targets_add_up() {
    walk(3, 40, |g, _| {
        brass::invariants::validate(&g.s).unwrap();
    });
    let mut rng = SmallRng::seed_from_u64(3);
    let mut legal = Vec::new();
    for d in 0..30 {
        let mut g = BrassGame::new(2, d);
        while g.to_move().is_some() {
            g.legal(&mut legal);
            let i = brass_ai::greedy::choose(&g, &legal, &mut rng);
            g.apply(legal[i]);
        }
        for p in 0..2u8 {
            let mut a = vec![0.0; brass_ai::AUX_NAMES.len()];
            g.aux(p, &mut a);
            let src: f32 = a[..8].iter().sum();
            assert_eq!(src, g.scores()[p as usize], "VP by source must add up to the final VP");
            assert!(a[8] <= g.scores()[p as usize] + 0.1 || a[7] < 0.0);
        }
    }
}

#[test]
fn spec_layout_matches_encoder() {
    let spec = BrassGame::spec();
    let mut g = BrassGame::new(4, 1);
    g.to_move();
    let mut obs = vec![0u8; spec.d_obs + 8];
    let mut l = encode::Layout { out: &mut obs, k: 0, names: None };
    encode::encode_into(&g.s, g.s.current(), &mut l);
    assert_eq!(l.k, spec.d_obs);
    let (names, _) = encode::obs_layout();
    let mut u = std::collections::HashSet::new();
    for n in &names {
        assert!(u.insert(n.clone()), "duplicate feature name {n}");
    }
}

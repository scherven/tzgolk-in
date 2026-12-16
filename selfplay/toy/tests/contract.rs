//! The layer-contract checks every game layer should pass. Copy and adapt
//! for a new game (Brass's versions: brass/ai/tests/layer.rs).

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use selfplay::runner::replay;
use selfplay::Game;
use toy_game::Toy;

fn walk(n: u8, games: u64, mut f: impl FnMut(&Toy, &[u16])) {
    let mut rng = SmallRng::seed_from_u64(1);
    let mut legal = Vec::new();
    for d in 0..games {
        let mut g = Toy::new(n, d);
        while g.to_move().is_some() {
            g.legal(&mut legal);
            f(&g, &legal);
            g.apply(legal[rng.gen_range(0..legal.len())]);
        }
    }
}

#[test]
fn decisions_have_two_or_more_distinct_ids() {
    let spec = Toy::spec();
    for n in 2..=4 {
        walk(n, 50, |_, l| {
            assert!(l.len() >= 2);
            let mut s = l.to_vec();
            s.sort();
            s.dedup();
            assert_eq!(s.len(), l.len());
            assert!(l.iter().all(|&a| (a as usize) < spec.n_actions));
        });
    }
}

#[test]
fn observation_has_no_hidden_information() {
    let spec = Toy::spec();
    let mut rng = SmallRng::seed_from_u64(2);
    let (mut a, mut b) = (vec![0u8; spec.d_obs], vec![0u8; spec.d_obs]);
    for n in 2..=4 {
        walk(n, 30, |g, _| {
            let me = g.clone().to_move().unwrap();
            g.encode(&mut a);
            let h = g.determinize(me, &mut rng);
            h.encode(&mut b);
            assert_eq!(a, b);
            // The sparse public ids and the action features too.
            let (mut sa, mut sb) = (Vec::new(), Vec::new());
            g.encode_sparse(&mut sa);
            h.encode_sparse(&mut sb);
            sa.sort();
            sb.sort();
            assert_eq!(sa, sb);
            assert!(sa.iter().all(|&x| (x as usize) < spec.n_sparse));
            let mut legal = Vec::new();
            g.legal(&mut legal);
            let (mut fa, mut fb) = (vec![0u8; legal.len() * spec.d_action], vec![0u8; legal.len() * spec.d_action]);
            g.action_features(&legal, &mut fa);
            h.action_features(&legal, &mut fb);
            assert_eq!(fa, fb);
        });
    }
}

#[test]
fn games_replay_exactly() {
    let mut rng = SmallRng::seed_from_u64(3);
    let mut legal = Vec::new();
    for d in 0..50 {
        let mut g = Toy::new(3, d);
        let mut acts = Vec::new();
        while g.to_move().is_some() {
            g.legal(&mut legal);
            let a = legal[rng.gen_range(0..legal.len())];
            acts.push(a);
            g.apply(a);
        }
        let r: Toy = replay(3, d, &acts).unwrap();
        assert_eq!(r.scores(), g.scores());
    }
}

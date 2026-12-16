//! A short random-playout fuzz on every `cargo test`: every step must keep the
//! state invariants (card conservation, egg limits, cube counts, ...).
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::engine::{self, Node};
use wingspan::{invariants, Config};

#[test]
fn random_playouts_keep_invariants() {
    for seed in 0..120u64 {
        let n = 2 + (seed % 4) as u8;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::core(n));
        loop {
            invariants::validate(&s).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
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
}

/// Draw-heavy play at 5 players exhausts deck, discard and tray, which random
/// play never does: forced draws must then fizzle cleanly (audit bug 1).
#[test]
fn draw_heavy_playouts_exhaust_the_deck() {
    use wingspan::frame::Step;
    let mut exhausted = 0;
    for seed in 0..40u64 {
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::core(5));
        // Play setup, then deal all but a handful of the deck into hands, as
        // if the game had been draw-heavy so far.
        while !matches!(s.stack.top(), Some(wingspan::frame::Frame::ChooseAction)) {
            match engine::node(&s) {
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                _ => {
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
        let keep = (seed % 6) as u32;
        let extra: Vec<_> = s.deck.iter().skip(keep as usize).collect();
        for (i, c) in extra.into_iter().enumerate() {
            s.deck.remove(c);
            s.players[i % 5].hand.insert(c);
        }
        loop {
            invariants::validate(&s).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
            if s.deck.is_empty() && s.discard.is_empty() {
                exhausted += 1;
            }
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    // Prefer drawing, taking cards, and never discarding by choice.
                    let pick = ls
                        .iter()
                        .copied()
                        .find(|st| *st == Step::Action(3) || *st == Step::Deck || *st == Step::Yes)
                        .or_else(|| ls.iter().copied().find(|st| matches!(st, Step::Card(_)) && rng.gen_bool(0.5)))
                        .unwrap_or(ls[rng.gen_range(0..ls.len())]);
                    engine::apply_step(&mut s, pick);
                }
            }
        }
    }
    assert!(exhausted > 0, "the deck was never exhausted; the test is not exercising the edge");
}

/// The same random-playout check with the European expansion in the game
/// (RULES-EUROPEAN §EU-1.1, `fuzz --sets european`).
#[test]
fn random_playouts_keep_invariants_european() {
    use wingspan::data::Set;
    for seed in 0..120u64 {
        let n = 2 + (seed % 4) as u8;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::with_sets(n, &[Set::European]));
        loop {
            invariants::validate(&s).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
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
}

/// The same random-playout check with the Oceania expansion, alone and with
/// the European one (RULES-OCEANIA §OC-1.1, `fuzz --sets oceania` and
/// `fuzz --sets european,oceania`).
#[test]
fn random_playouts_keep_invariants_oceania() {
    use wingspan::data::Set;
    for (sets, seeds) in [(&[Set::Oceania][..], 0..100u64), (&[Set::European, Set::Oceania][..], 100..200u64)] {
        for seed in seeds {
            let n = 2 + (seed % 4) as u8;
            let mut rng = SmallRng::seed_from_u64(seed);
            let mut s = engine::new_game(Config::with_sets(n, sets));
            loop {
                invariants::validate(&s).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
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
    }
}

/// The random-playout check with the Asia birds, alone and with every other
/// set (RULES-ASIA §AS-1.1, `fuzz --sets asia`, `fuzz --sets
/// european,oceania,asia`).
#[test]
fn random_playouts_keep_invariants_asia() {
    use wingspan::data::Set;
    for (sets, seeds) in
        [(&[Set::Asia][..], 0..100u64), (&[Set::European, Set::Oceania, Set::Asia][..], 100..200u64)]
    {
        for seed in seeds {
            let n = 2 + (seed % 4) as u8;
            let mut rng = SmallRng::seed_from_u64(seed);
            let mut s = engine::new_game(Config::with_sets(n, sets));
            loop {
                invariants::validate(&s).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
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
    }
}

/// The random-playout check with the Americas birds and hummingbirds, alone
/// and with every other set (RULES-AMERICAS §AM-1.1, §AM-7.2, `fuzz --sets
/// americas`, `fuzz --sets european,oceania,asia,americas`).
#[test]
fn random_playouts_keep_invariants_americas() {
    use wingspan::data::Set;
    for (sets, seeds) in [
        (&[Set::Americas][..], 0..100u64),
        (&[Set::European, Set::Oceania, Set::Asia, Set::Americas][..], 100..200u64),
        (&[Set::Oceania, Set::Americas][..], 200..250u64),
    ] {
        for seed in seeds {
            let n = 2 + (seed % 4) as u8;
            let mut rng = SmallRng::seed_from_u64(seed);
            let mut s = engine::new_game(Config::with_sets(n, sets));
            loop {
                invariants::validate(&s).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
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
    }
}

/// Every implemented expansion at once, in a debug build so that
/// `engine::legal_steps`' "decision with no legal steps" debug_assert (and
/// every other debug_assert) is live. Odd seeds force a "birds with no eggs"
/// and a "food in supply" goal, so the E17 egg declines and the E4 seed
/// source choice are exercised too. Sized to run well under a minute.
#[test]
fn random_playouts_all_sets_debug() {
    use wingspan::data::{Goal, Set};
    use wingspan::frame::Frame;
    const ALL_SETS: [Set; 10] = [
        Set::European,
        Set::Oceania,
        Set::Asia,
        Set::Americas,
        Set::PromoUs,
        Set::PromoCa,
        Set::PromoUk,
        Set::PromoNz,
        Set::PromoEurope,
        Set::PromoAsia,
    ];
    if !cfg!(debug_assertions) {
        eprintln!("note: built without debug assertions; the zero-step check is off");
    }
    let t0 = std::time::Instant::now();
    for seed in 1000..1600u64 {
        let n = 2 + (seed % 4) as u8;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::with_sets(n, &ALL_SETS));
        let mut goals_set = seed % 2 == 0;
        loop {
            invariants::validate(&s).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
            if !goals_set && matches!(s.stack.top(), Some(Frame::ChooseAction)) {
                s.goals = [Goal::BirdsNoEggs, Goal::FoodInSupply, Goal::BirdsNoEggs, Goal::FoodInSupply];
                goals_set = true;
            }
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
    assert!(t0.elapsed().as_secs() < 120, "too slow for cargo test: {:?}", t0.elapsed());
}

/// Each promo pack alone, the six together, and with European (whose egg
/// declines and tuck windows interact with them) (RULES-PROMOS §PR-1.1).
#[test]
fn random_playouts_keep_invariants_promos() {
    use wingspan::data::Set;
    const P: [Set; 6] = [Set::PromoUs, Set::PromoCa, Set::PromoUk, Set::PromoNz, Set::PromoEurope, Set::PromoAsia];
    let mut runs: Vec<(Vec<Set>, std::ops::Range<u64>)> = P.iter().enumerate().map(|(i, &p)| (vec![p], 3000 + 40 * i as u64..3040 + 40 * i as u64)).collect();
    runs.push((P.to_vec(), 4000..4080));
    let mut eu = P.to_vec();
    eu.push(Set::European);
    runs.push((eu, 4100..4160));
    for (sets, seeds) in runs {
        for seed in seeds {
            let n = 2 + (seed % 4) as u8;
            let mut rng = SmallRng::seed_from_u64(seed);
            let mut s = engine::new_game(Config::with_sets(n, &sets));
            loop {
                invariants::validate(&s).unwrap_or_else(|e| panic!("{sets:?} seed {seed}: {e}"));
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
    }
}

/// What IS-MCTS does at every simulation, with every set: determinize a
/// real state for each seat and play the determinization to the end. Every
/// state on the way keeps the invariants and every decision has a legal
/// step (a decision with none panicked self-play's random playouts). Also
/// plays an MCTS game: its rollouts reach states random play rarely does.
#[test]
fn determinized_playouts_all_sets() {
    use wingspan::determinize::determinize;
    let sets: Vec<wingspan::data::Set> =
        wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).filter(|&s| s != wingspan::data::Set::Core).collect();
    let mut playouts = 0;
    for seed in 0..6u64 {
        let n = 2 + (seed % 4) as u8;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::with_sets(n, &sets));
        let mut k = 0u32;
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                Node::Decision(_) => {
                    k += 1;
                    if k % 40 == 0 {
                        for o in s.seats() {
                            let mut t = determinize(&s, o, &mut rng);
                            // For a non-mover the mover's pending decision may
                            // have no legal step in this world (it depends on
                            // cards `o` cannot see): such a world is skipped
                            // (fuzz.rs `foreign_dead`); search never makes one.
                            if matches!(engine::node(&t), Node::Decision(m) if m != o) && engine::legal_steps(&t).is_empty() {
                                continue;
                            }
                            loop {
                                invariants::validate(&t).unwrap_or_else(|e| panic!("seed {seed} decision {k} seat {}: {e}", o.0));
                                match engine::node(&t) {
                                    Node::Terminal => break,
                                    Node::Chance => {
                                        let x = engine::sample_chance(&t, &mut rng);
                                        engine::apply_chance(&mut t, x)
                                    }
                                    Node::Decision(_) => {
                                        let ls = engine::legal_steps(&t);
                                        assert!(!ls.is_empty(), "seed {seed} decision {k} seat {}: no legal step {:?}", o.0, t.stack);
                                        engine::apply_step(&mut t, ls[rng.gen_range(0..ls.len())]);
                                    }
                                }
                            }
                            playouts += 1;
                        }
                    }
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
    assert!(playouts > 50);
    // One searched game (4 simulations, rollouts) with every set.
    let spec = wingspan::agent::AgentSpec::parse("mcts:4:rollout", wingspan::mcts::Utility::default()).unwrap();
    let mut players: Vec<_> = (0..4).map(|q| spec.player(q)).collect();
    let mut rng = SmallRng::seed_from_u64(7);
    let s = wingspan::agent::play_game(&mut players, wingspan::agent::game_config(4, wingspan::agent::implemented_sets()), &mut rng);
    assert_eq!(engine::node(&s), Node::Terminal);
}

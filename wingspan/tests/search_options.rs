//! Search options behind agent-spec flags (IMPROVEMENT-PLAN.md I5, F6, I7):
//! qnorm=1, gumbel=M, f6=1, reuse=1. Each default is off.
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::agent::{self, AgentSpec, Player};
use wingspan::engine::{self, Node};
use wingspan::mcts::{self, Event, RolloutEval, Search, SearchConfig, Utility};
use wingspan::{Config, GameState};

fn midgame_cfg(cfg: Config, seed: u64, decisions: usize) -> GameState {
    let mut rng = SmallRng::seed_from_u64(seed);
    let mut s = engine::new_game(cfg);
    let mut k = 0;
    loop {
        match engine::node(&s) {
            Node::Terminal => return s,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, o);
            }
            Node::Decision(_) => {
                let ls = engine::legal_steps(&s);
                if k >= decisions && ls.len() > 1 {
                    return s;
                }
                k += 1;
                engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
            }
        }
    }
}

fn rollout() -> RolloutEval<SmallRng> {
    RolloutEval { rng: SmallRng::seed_from_u64(9), util: Utility::default(), policy: Default::default() }
}

#[test]
fn options_parse_and_default_off() {
    let d = AgentSpec::parse("mcts:32:rollout", Utility::default()).unwrap().cfg;
    assert!(!d.qnorm && d.gumbel_m == 0 && !d.f6 && !d.reuse);
    assert_eq!((d.c_visit, d.c_scale), (50.0, 1.0));
    let c = AgentSpec::parse("mcts:32:rollout,qnorm=1,gumbel=8,f6=1,reuse=1,cvisit=25,cscale=0.5", Utility::default())
        .unwrap()
        .cfg;
    assert!(c.qnorm && c.gumbel_m == 8 && c.f6 && c.reuse);
    assert_eq!((c.c_visit, c.c_scale), (25.0, 0.5));
    assert!(AgentSpec::parse("mcts:32:rollout,gumbel=2.5", Utility::default()).is_err());
}

/// Min-max normalisation of the visited children's means, the fpu value
/// mapped the same way and clamped; raw values when the range is degenerate.
#[test]
fn qnorm_math() {
    let close = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
    let q = mcts::normalise_q(&[Some(0.2), Some(0.6), None, Some(0.4)], 0.3);
    assert!(close(&q, &[0.0, 1.0, 0.25, 0.5]), "{q:?}");
    // fpu below the visited minimum clamps to 0, above the maximum to 1.
    assert!(close(&mcts::normalise_q(&[Some(0.2), Some(0.6), None], 0.1), &[0.0, 1.0, 0.0]));
    assert!(close(&mcts::normalise_q(&[Some(0.2), Some(0.6), None], 0.9), &[0.0, 1.0, 1.0]));
    // One visited child (or all equal): no normalisation (MuZero's MinMaxStats).
    assert!(close(&mcts::normalise_q(&[Some(0.7), None], 0.65), &[0.7, 0.65]));
    assert!(close(&mcts::normalise_q(&[Some(0.5), Some(0.5), None], 0.45), &[0.5, 0.5, 0.45]));
    // And a qnorm search still visits exactly the root's legal steps.
    let s = midgame_cfg(Config::core(3), 4, 60);
    let mut ev = rollout();
    let mut rng = SmallRng::seed_from_u64(1);
    let res = Search::new(SearchConfig { sims: 64, qnorm: true, ..SearchConfig::default() }, &mut ev, &mut rng).run(&s);
    assert_eq!(res.steps.iter().map(|x| x.1).sum::<u32>(), 63);
}

/// Sequential halving spends exactly the budget, halves the set each phase,
/// and a Gumbel search's root visits sum to sims - 1, only on considered
/// steps; `improved_policy` is a distribution and `best` the Gumbel choice.
#[test]
fn gumbel_halving_budget_and_improved_policy() {
    for m in 1..=20usize {
        for n in 0..=300u32 {
            let plan = mcts::halving_plan(m, n);
            assert_eq!(plan.iter().map(|p| p.1).sum::<u32>(), n, "m {m} n {n}: {plan:?}");
            assert_eq!(plan[0].0, m.max(1));
            for w in plan.windows(2) {
                assert_eq!(w[1].0, (w[0].0 + 1) / 2);
            }
            if m > 1 {
                assert_eq!(plan.last().unwrap().0, 2);
                // Every phase but the last gives each member the same count,
                // unless the budget ran out there (then nothing follows).
                for (i, p) in plan[..plan.len() - 1].iter().enumerate() {
                    assert!(p.1 % p.0 as u32 == 0 || plan[i + 1..].iter().all(|q| q.1 == 0), "{plan:?}");
                }
            }
        }
    }
    assert_eq!(mcts::halving_plan(16, 200), vec![(16, 48), (8, 48), (4, 48), (2, 56)]);
    let sets = agent::implemented_sets();
    for seed in 0..8u64 {
        let s = midgame_cfg(agent::game_config(2 + (seed % 4) as u8, sets), seed, 30 + 20 * seed as usize);
        if engine::node(&s) == Node::Terminal {
            continue;
        }
        let legal = engine::legal_steps(&s);
        for (m, sims) in [(4u32, 64u32), (16, 200), (2, 3)] {
            let mut ev = rollout();
            let mut rng = SmallRng::seed_from_u64(seed);
            let cfg = SearchConfig { sims, gumbel_m: m, root_noise: true, ..SearchConfig::default() };
            let res = Search::new(cfg, &mut ev, &mut rng).run(&s);
            assert_eq!(res.steps.iter().map(|x| x.0).collect::<Vec<_>>(), legal.to_vec());
            assert_eq!(res.steps.iter().map(|x| x.1).sum::<u32>(), sims - 1);
            let visited = res.steps.iter().filter(|x| x.1 > 0).count();
            assert!(visited <= (m as usize).min(legal.len()), "visited {visited} > m {m}");
            let g = res.gumbel.expect("gumbel choice");
            assert_eq!(res.best(), g);
            assert!(legal.contains(&g));
            if sims - 1 >= m.min(legal.len() as u32) * 2 {
                assert!(res.steps.iter().any(|x| x.0 == g && x.1 > 0), "chosen step unvisited");
            }
            let pi = res.improved_policy();
            assert_eq!(pi.len(), legal.len());
            assert!((pi.iter().sum::<f32>() - 1.0).abs() < 1e-4);
            assert!(pi.iter().all(|&p| (0.0..=1.0).contains(&p)));
        }
        // improved_policy is defined for a PUCT search too.
        let mut ev = rollout();
        let mut rng = SmallRng::seed_from_u64(seed);
        let res = Search::new(SearchConfig { sims: 32, ..SearchConfig::default() }, &mut ev, &mut rng).run(&s);
        assert!(res.gumbel.is_none());
        assert!((res.improved_policy().iter().sum::<f32>() - 1.0).abs() < 1e-4);
    }
}

/// With f6=1 no node's prior mass exceeds 1 (+ rounding); the default
/// appends 1/k per newly seen step on top of mass 1.
#[test]
fn f6_prior_mass_stays_at_most_one() {
    let sets = agent::implemented_sets();
    let (mut worst_f6, mut worst_old) = (0.0f32, 0.0f32);
    for seed in 0..10u64 {
        let s = midgame_cfg(agent::game_config(4, sets), seed, 40 + 15 * seed as usize);
        if engine::node(&s) == Node::Terminal {
            continue;
        }
        for f6 in [false, true] {
            let mut ev = rollout();
            let mut rng = SmallRng::seed_from_u64(seed);
            let mut search = Search::new(SearchConfig { sims: 150, f6, ..SearchConfig::default() }, &mut ev, &mut rng);
            search.run(&s);
            let w = search.max_prior_mass();
            if f6 {
                worst_f6 = worst_f6.max(w);
            } else {
                worst_old = worst_old.max(w);
            }
        }
    }
    eprintln!("max prior mass: default {worst_old}, f6 {worst_f6}");
    assert!(worst_f6 <= 1.0 + 1e-4, "{worst_f6}");
    assert!(worst_old > 1.0 + 1e-3, "the default should show the F6 excess here ({worst_old})");
}

/// Play one game: seat 0 searches with `spec` (`sims`, greedy choice) and is
/// told every event when `tell`; the others play uniformly at random. Returns
/// seat 0's steps and, per search, (carried root visits, root edge visits).
fn reuse_game(spec: &str, seed: u64, sims: u32, tell: bool) -> (Vec<wingspan::frame::Step>, Vec<(u32, u32)>, u32) {
    let spec = AgentSpec::parse(spec, Utility::default()).unwrap();
    let mut me: Player = spec.player(seed);
    let mut rng = SmallRng::seed_from_u64(seed ^ 77);
    let mut s = engine::new_game(Config::core(3));
    let (mut steps, mut stats) = (Vec::new(), Vec::new());
    loop {
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                if tell {
                    me.observe(Event::Chance { frame: *s.stack.top().unwrap(), outcome: o });
                }
                engine::apply_chance(&mut s, o);
            }
            Node::Decision(m) => {
                let ls = engine::legal_steps(&s);
                let st = if m.idx() == 0 && ls.len() > 1 {
                    let res = me.search(&s, sims, false).unwrap();
                    assert_eq!(res.steps.iter().map(|x| x.0).collect::<Vec<_>>(), ls.to_vec());
                    stats.push((res.reused, res.steps.iter().map(|x| x.1).sum::<u32>()));
                    res.best()
                } else {
                    ls[rng.gen_range(0..ls.len())]
                };
                if m.idx() == 0 {
                    steps.push(st);
                }
                if tell {
                    me.observe(Event::Decision { sig: mcts::state_signature(&s), step: st });
                }
                engine::apply_step(&mut s, st);
            }
        }
    }
    (steps, stats, me.reuse_hits)
}

/// reuse=1 that never matches (the player is told nothing) is exactly the
/// default; told the events, it carries statistics: a reused root's edges
/// hold its carried visits minus the expansion visit plus the new `sims`.
#[test]
fn reuse_resets_exactly_and_carries_statistics() {
    for seed in 0..2u64 {
        let base = reuse_game("mcts:24:rollout", seed, 24, false);
        let blind = reuse_game("mcts:24:rollout,reuse=1", seed, 24, false);
        assert_eq!(base.0, blind.0, "an unmatched reuse search must equal the default");
        assert_eq!(blind.2, 0);
        let told = reuse_game("mcts:24:rollout,reuse=1", seed, 24, true);
        assert!(told.2 > 0, "no reuse hit in a whole game");
        for &(carried, edge_n) in &told.1 {
            if carried > 0 {
                assert_eq!(edge_n, carried - 1 + 24);
            } else {
                assert_eq!(edge_n, 23);
            }
        }
        eprintln!("seed {seed}: {} of {} searches reused", told.2, told.1.len());
    }
    // play_game feeds every player; a reuse player finishes legal games.
    let spec = AgentSpec::parse("mcts:16:rollout,reuse=1", Utility::default()).unwrap();
    let mut players: Vec<Player> = (0..3).map(|q| spec.player(q)).collect();
    let mut rng = SmallRng::seed_from_u64(5);
    let s = agent::play_game(&mut players, Config::core(3), &mut rng);
    assert_eq!(engine::node(&s), Node::Terminal);
    assert!(players.iter().all(|p| p.reuse_hits > 0));
}

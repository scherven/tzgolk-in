//! Search and record plumbing (TRAINING.md §2-3).
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::encode::encode;
use wingspan::engine::{self, Node};
use wingspan::mcts::{RolloutEval, Search, SearchConfig, Utility};
use wingspan::record::{self, Pending, ShardWriter, RECORD_SIZE};
use wingspan::{score, Config};

fn midgame(seed: u64, n: u8, decisions: usize) -> wingspan::GameState {
    midgame_cfg(Config::core(n), seed, decisions)
}

fn midgame_cfg(cfg: Config, seed: u64, decisions: usize) -> wingspan::GameState {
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
                if k == decisions {
                    return s;
                }
                k += 1;
                let ls = engine::legal_steps(&s);
                engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
            }
        }
    }
}

/// The root's children are exactly the legal steps, every simulation lands
/// on one of them, and the true state is not modified by searching.
#[test]
fn search_visits_the_legal_steps() {
    for seed in 0..6u64 {
        let s = midgame(seed, 4, 40 + 10 * seed as usize);
        let before = s;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut ev = RolloutEval { rng: SmallRng::seed_from_u64(9), util: Utility::default(), policy: Default::default() };
        let cfg = SearchConfig { sims: 64, root_noise: true, ..SearchConfig::default() };
        let res = Search::new(cfg, &mut ev, &mut rng).run(&s);
        assert_eq!(s, before);
        let legal = engine::legal_steps(&s);
        let got: Vec<_> = res.steps.iter().map(|x| x.0).collect();
        assert_eq!(got.as_slice(), legal.as_slice());
        assert_eq!(res.steps.iter().map(|x| x.1).sum::<u32>(), 63);
        assert!(legal.contains(&res.best()));
        assert!((0.0..=1.0).contains(&res.root_value));
    }
}

/// The same with every implemented expansion: search reaches their chance
/// frames (held-aside and drawn cards, discard draws, dice counts) through
/// many positions without leaving the legal steps.
#[test]
fn search_with_every_implemented_set() {
    let sets = wingspan::agent::implemented_sets();
    for seed in 0..12u64 {
        let n = 2 + (seed % 4) as u8;
        let s = midgame_cfg(wingspan::agent::game_config(n, sets), seed, 20 + 25 * seed as usize);
        if engine::node(&s) == Node::Terminal {
            continue;
        }
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut ev = RolloutEval { rng: SmallRng::seed_from_u64(9), util: Utility::default(), policy: Default::default() };
        let cfg = SearchConfig { sims: 48, root_noise: true, ..SearchConfig::default() };
        let res = Search::new(cfg, &mut ev, &mut rng).run(&s);
        let legal = engine::legal_steps(&s);
        let got: Vec<_> = res.steps.iter().map(|x| x.0).collect();
        assert_eq!(got.as_slice(), legal.as_slice());
        assert_eq!(res.steps.iter().map(|x| x.1).sum::<u32>(), 47);
    }
}

/// Utilities are shares: in [0, 1] and summing to 1 over the seats.
#[test]
fn terminal_utility_is_a_share() {
    let mut rng = SmallRng::seed_from_u64(1);
    for n in 2..=5u8 {
        let mut s = engine::new_game(Config::core(n));
        wingspan::mcts::random_playout(&mut s, &mut rng);
        let u = Utility::default().terminal(&s);
        let sum: f32 = u[..n as usize].iter().sum();
        assert!((sum - 1.0).abs() < 1e-5, "{u:?}");
        assert!(u[n as usize..].iter().all(|&x| x == 0.0));
    }
}

/// A shard cut anywhere is repaired to its complete games.
#[test]
fn torn_shard_is_repaired() {
    let dir = std::env::temp_dir().join(format!("wsr-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.wsr");
    let _ = std::fs::remove_file(&path);
    let mut w = ShardWriter::create(&path).unwrap();
    let mut sizes = Vec::new();
    for g in 0..3u64 {
        let s = midgame(g, 3, 30);
        let m = match engine::node(&s) {
            Node::Decision(m) => m,
            _ => panic!(),
        };
        let k = 2 + g as usize;
        let recs: Vec<Pending> = (0..k)
            .map(|_| Pending { obs: encode(&s, m), n_players: 3, mover: m.0, sims: 10, root_value: 0.3, policy: vec![(1, 5), (2, 4)] })
            .collect();
        let bytes = record::encode_game(g + 100, &recs, &score::win_share(&s), &score::scores(&s));
        w.write_game(&bytes).unwrap();
        sizes.push(k);
    }
    drop(w);
    assert_eq!(record::repair(&path).unwrap(), (3, 9));
    // Tear the last game in the middle of a record.
    let f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.set_len((9 * RECORD_SIZE - RECORD_SIZE / 2) as u64).unwrap();
    drop(f);
    assert_eq!(record::repair(&path).unwrap(), (2, 5));
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 5 * RECORD_SIZE as u64);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The I4 heuristic (IMPROVEMENT-PLAN.md): with ε = 0 it plays the
/// highest-point playable bird when choosing an action, and greedy players
/// and greedy playouts finish games with every implemented set.
#[test]
fn greedy_heuristic_plays_whole_games() {
    use wingspan::agent::{play_game, AgentSpec};
    use wingspan::frame::{Frame, Step};
    use wingspan::mcts::{greedy_step, playout, Playout};
    let sets = wingspan::agent::implemented_sets();
    let mut checked = 0;
    for seed in 0..40u64 {
        let n = 2 + (seed % 4) as u8;
        let cfg = wingspan::agent::game_config(n, sets);
        let mut rng = SmallRng::seed_from_u64(seed);
        let spec = AgentSpec::parse(["greedy", "greedy:0.25", "greedy2", "greedy2:0.25", "greedy3", "greedy3:0.1"][seed as usize % 6], Utility::default()).unwrap();
        let mut players: Vec<_> = (0..n).map(|q| spec.player(seed * 10 + q as u64)).collect();
        let s = play_game(&mut players, cfg, &mut rng);
        assert_eq!(engine::node(&s), Node::Terminal);
        // Greedy playouts from a mid-game position reach the end.
        let mut t = midgame_cfg(cfg, seed, 30 + 7 * seed as usize);
        playout(&mut t, &mut rng, [Playout::Greedy(0.25), Playout::Greedy2(0.1), Playout::Greedy3(0.1)][seed as usize % 3]);
        assert_eq!(engine::node(&t), Node::Terminal);
        // ε = 0 at ChooseAction picks a bird with the most points.
        let m = midgame_cfg(cfg, seed, 40 + 11 * seed as usize);
        if matches!(m.stack.top(), Some(Frame::ChooseAction)) {
            let legal = engine::legal_steps(&m);
            let pts = |st: &Step| match st {
                Step::Card(c) => Some(wingspan::data::BIRDS[c.0 as usize].points),
                _ => None,
            };
            if let Some(top) = legal.iter().filter_map(pts).max() {
                assert_eq!(pts(&greedy_step(&m, &legal, 0.0, &mut rng)), Some(top));
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "no ChooseAction with a playable bird was sampled");
}

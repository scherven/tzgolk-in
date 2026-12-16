//! Differential digest of engine behaviour: plays N seeded games (2-5
//! players, many set mixes, both goal sides, auto_forced on and off, uniform
//! random and greedy/greedy2/greedy3 playouts) and folds every node kind,
//! legal-step list (in order), chosen step, chance outcome (and, at some
//! chance nodes, the full outcome distribution), the state after every event
//! and the final scores into one hash. Performance work on the engine must
//! leave the digest unchanged.
//!
//!     cargo run --release --example digest -- [--games N] [--start K]
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::hash::{Hash, Hasher};
use wingspan::data::Set;
use wingspan::engine::{self, Node};
use wingspan::mcts;
use wingspan::state::GoalSide;
use wingspan::Config;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str, d: u64| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).map(|v| v.parse().unwrap()).unwrap_or(d);
    let games = get("--games", 20000);
    let start = get("--start", 0);
    let all: Vec<Set> = wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).filter(|&s| s != Set::Core).collect();
    let mut total = std::collections::hash_map::DefaultHasher::new();
    let (mut decisions, mut chances) = (0u64, 0u64);
    let t0 = std::time::Instant::now();
    for g in start..start + games {
        let mut rng = SmallRng::seed_from_u64(0x5eed_0000 + g);
        let n = 2 + (g % 4) as u8;
        let sets: Vec<Set> = match (g / 4) % 4 {
            0 => all.clone(),
            1 => vec![],
            // Random subsets of the expansions.
            _ => all.iter().copied().filter(|_| rng.gen_bool(0.5)).collect(),
        };
        let mut cfg = Config::with_sets(n, &sets);
        if g % 7 == 3 {
            cfg.goal_side = GoalSide::Blue;
        }
        if g % 11 == 5 {
            cfg.auto_forced = false;
        }
        // 0: uniform, 1: greedy3, 2: greedy2, 3: greedy.
        let policy = match g % 8 {
            0 | 2 | 4 | 6 => 0,
            1 | 5 => 1,
            3 => 2,
            _ => 3,
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut s = engine::new_game(cfg);
        s.hash(&mut h);
        loop {
            match engine::node(&s) {
                Node::Terminal => {
                    0u8.hash(&mut h);
                    break;
                }
                Node::Chance => {
                    1u8.hash(&mut h);
                    chances += 1;
                    if rng.gen_bool(0.05) {
                        for (o, p) in engine::chance_outcomes(&s) {
                            o.hash(&mut h);
                            p.to_bits().hash(&mut h);
                        }
                    }
                    let o = engine::sample_chance(&s, &mut rng);
                    o.hash(&mut h);
                    engine::apply_chance(&mut s, o);
                }
                Node::Decision(m) => {
                    2u8.hash(&mut h);
                    m.hash(&mut h);
                    decisions += 1;
                    let ls = engine::legal_steps(&s);
                    ls.as_slice().hash(&mut h);
                    let st = match policy {
                        0 => ls[rng.gen_range(0..ls.len())],
                        1 => mcts::greedy3_step(&s, &ls, 0.1, &mut rng),
                        2 => mcts::greedy2_step(&s, &ls, 0.1, &mut rng),
                        _ => mcts::greedy_step(&s, &ls, 0.1, &mut rng),
                    };
                    st.hash(&mut h);
                    engine::apply_step(&mut s, st);
                }
            }
            s.hash(&mut h);
        }
        engine::final_scores(&s).hash(&mut h);
        h.finish().hash(&mut total);
        if (g + 1 - start) % 5000 == 0 {
            eprintln!("{} games, running digest {:016x}", g + 1 - start, total.clone().finish());
        }
    }
    println!(
        "digest {:016x} over {games} games from {start} ({decisions} decisions, {chances} chance events, {:.1}s)",
        total.finish(),
        t0.elapsed().as_secs_f64()
    );
}

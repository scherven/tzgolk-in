//! Why does a heuristic player play the way it does? Plays games with one
//! agent spec in every seat and tallies, at each turn's action choice, what it
//! chose and in what situation (IMPROVEMENT-PLAN.md I4 diagnostics).
//!
//!     heurdiag --agent greedy2 [--games 2000] [--sets all] [--players 4] [--seed 1]
//!
//! For "gain food" with no playable bird it says whether the target bird (the
//! highest-point unplayable bird in hand) still lacks food, or already has the
//! food and is blocked by something else (a full row, the egg cost, ...).

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::collections::BTreeMap;
use wingspan::agent::{self, AgentSpec};
use wingspan::engine::{self, Node};
use wingspan::frame::{ActionKind, Frame, Step};
use wingspan::ids::*;
use wingspan::mcts::{food_need, Utility};
use wingspan::score;

fn main() {
    let raw: Vec<String> = std::env::args().collect();
    let get = |k: &str| raw.iter().position(|x| x == k).and_then(|i| raw.get(i + 1)).cloned();
    let spec = AgentSpec::parse(&get("--agent").unwrap_or_else(|| "greedy2".into()), Utility::default()).unwrap();
    let games: u64 = get("--games").and_then(|v| v.parse().ok()).unwrap_or(2000);
    let n: u8 = get("--players").and_then(|v| v.parse().ok()).unwrap_or(4);
    let sets = agent::parse_sets(&get("--sets").unwrap_or_else(|| "all".into())).unwrap();
    let seed: u64 = get("--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let cfg = agent::game_config(n, sets);

    let mut tally: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut streaks: BTreeMap<u32, u64> = BTreeMap::new();
    let (mut birds, mut eggs, mut food_left, mut hand_left, mut points, mut seats) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    for g in 0..games {
        let mut rng = SmallRng::seed_from_u64(seed.wrapping_mul(7919) ^ g);
        let mut players: Vec<_> = (0..n).map(|q| spec.player(rng.gen::<u64>() ^ q as u64)).collect();
        let mut s = engine::new_game(cfg);
        let mut streak = [0u32; MAX_PLAYERS];
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o);
                }
                Node::Decision(m) => {
                    let st = players[m.idx()].act(&s);
                    if matches!(s.stack.top(), Some(Frame::ChooseAction)) {
                        let legal = engine::legal_steps(&s);
                        let can_play = legal.iter().any(|x| matches!(x, Step::Card(_)));
                        let pl = s.player(m);
                        let key: &'static str = match st {
                            Step::Card(_) => "play a bird",
                            Step::Action(a) if a == ActionKind::GainFood as u8 => {
                                if can_play {
                                    "gain food (a bird was playable)"
                                } else {
                                    let (need, wild) = food_need(&s, m);
                                    let lacking = need.iter().any(|&x| x > 0);
                                    let spare: u32 = pl.food.iter().map(|&x| x as u32).sum::<u32>();
                                    let need_total: u32 = (0..N_FOOD).map(|f| need[f] as u32).sum();
                                    if lacking || (wild as u32 + need_total) > spare {
                                        "gain food: target bird lacks food"
                                    } else {
                                        // Why is it blocked? The target is the highest-point bird in hand.
                                        let c = pl.hand.iter().max_by_key(|c| wingspan::data::BIRDS[c.0 as usize].points).unwrap();
                                        let b = &wingspan::data::BIRDS[c.0 as usize];
                                        let open: Vec<Habitat> = HABITATS.iter().copied()
                                            .filter(|&h| b.lives_in(h) && pl.spaces_in(h) < wingspan::state::ROW_LEN).collect();
                                        let eggs: u32 = pl.birds().map(|(_, _, sl)| sl.eggs as u32).sum();
                                        if open.is_empty() {
                                            "gain food: target has food, its habitat rows are full"
                                        } else if open.iter().all(|&h| wingspan::data::EGG_COST[pl.birds_in(h)] as u32 > eggs) {
                                            "gain food: target has food, too few eggs for the egg cost"
                                        } else {
                                            "gain food: target has food, blocked otherwise"
                                        }
                                    }
                                }
                            }
                            Step::Action(a) if a == ActionKind::LayEggs as u8 => "lay eggs",
                            Step::Action(a) if a == ActionKind::DrawCards as u8 => "draw cards",
                            _ => "other",
                        };
                        *tally.entry(key).or_default() += 1;
                        if key.starts_with("gain food") {
                            streak[m.idx()] += 1;
                        } else {
                            if streak[m.idx()] > 0 {
                                *streaks.entry(streak[m.idx()].min(12)).or_default() += 1;
                            }
                            streak[m.idx()] = 0;
                        }
                    }
                    engine::apply_step(&mut s, st);
                }
            }
        }
        let sc = score::scores(&s);
        for p in 0..n as usize {
            let pl = s.player(Seat(p as u8));
            birds += pl.birds().count() as u64;
            eggs += pl.birds().map(|(_, _, sl)| sl.eggs as u64).sum::<u64>();
            food_left += pl.food.iter().map(|&x| x as u64).sum::<u64>();
            hand_left += pl.hand.iter().count() as u64;
            points += sc[p] as u64;
            seats += 1;
        }
    }
    let total: u64 = tally.values().sum();
    println!("agent {}  games {games}  players {n}", spec.spec);
    println!("action choices ({total}):");
    for (k, v) in &tally {
        println!("  {:>6.1}%  {k}", 100.0 * *v as f64 / total as f64);
    }
    println!("runs of consecutive gain-food turns (length: count; 12 = 12+):");
    println!("  {}", streaks.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>().join("  "));
    let f = |x: u64| x as f64 / seats as f64;
    println!(
        "per player at game end: points {:.1}, birds {:.1}, eggs {:.1}, food left {:.1}, cards in hand {:.1}",
        f(points),
        f(birds),
        f(eggs),
        f(food_left),
        f(hand_left)
    );
}

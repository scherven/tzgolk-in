//! aky-time DECKS.jsonl games AGENT_A AGENT_B GAMES THREADS SEED   whole games, deck i against deck j drawn at random
//! aky-time DECKS.jsonl look GAMES SEED                            cost of a copy, a new deal and a look at every option
use antikythera_agents::{Agent, by_name};
use antikythera_core::card::{CardPool, CardRef};
use antikythera_core::decision::{Choice, DecisionKind, StepResult};
use antikythera_core::engine::{Engine, GameConfig};
use antikythera_core::state::GameResult;
use antikythera_sim::{Outcome, play};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn decks(pool: &CardPool, path: &str) -> Vec<Vec<CardRef>> {
    let mut missing = std::collections::BTreeMap::new();
    let mut out = Vec::new();
    for line in std::fs::read_to_string(path).expect("deck file").lines() {
        let v: serde_json::Value = serde_json::from_str(line).expect("json");
        let mut deck = Vec::new();
        let mut whole = true;
        for name in v["deck"].as_array().expect("deck").iter().filter_map(|n| n.as_str()) {
            match pool.lookup(name).or_else(|| pool.lookup(name.split(" // ").next().unwrap_or(name))) {
                Some(r) => deck.push(r),
                None => {
                    whole = false;
                    *missing.entry(name.to_string()).or_insert(0) += 1;
                }
            }
        }
        if whole {
            out.push(deck);
        }
    }
    println!("decks usable: {}; cards not found: {missing:?}", out.len());
    out
}

fn config(ds: &[Vec<CardRef>], seed: u64) -> GameConfig {
    let n = ds.len() as u64;
    let (a, b) = (mix(seed) % n, mix(seed ^ 0xABCD) % n);
    GameConfig { decks: vec![ds[a as usize].clone(), ds[b as usize].clone()], starting_life: 20, seed, logging: false, sideboards: Vec::new() }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    let pool = Arc::new(antikythera_dsl::builtin_pool());
    println!("card pool: {} cards in {:.2} s", pool.len(), t.elapsed().as_secs_f64());
    let ds = decks(&pool, &args[0]);
    match args[1].as_str() {
        "games" => games(&pool, &ds, &args[2], &args[3], args[4].parse().unwrap(), args[5].parse().unwrap(), args[6].parse().unwrap()),
        "look" => look(&pool, &ds, args[2].parse().unwrap(), args[3].parse().unwrap()),
        x => panic!("unknown command {x}"),
    }
}

fn games(pool: &Arc<CardPool>, ds: &[Vec<CardRef>], a: &str, b: &str, n: u64, threads: u64, seed: u64) {
    let next = AtomicU64::new(0);
    let wall = Instant::now();
    let rows: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|_| {
                std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= n {
                            return out;
                        }
                        let k = seed * 1_000_000 + i;
                        let mut agents: [Box<dyn Agent>; 2] = [by_name(a, mix(k ^ 1)).unwrap(), by_name(b, mix(k ^ 2)).unwrap()];
                        out.push(play(pool, &config(ds, k), &mut agents));
                    }
                }).unwrap()
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let wall = wall.elapsed().as_secs_f64();
    let cpu: f64 = rows.iter().map(|r| r.elapsed.as_secs_f64()).sum();
    let (turns, decisions): (u64, u64) = rows.iter().fold((0, 0), |x, r| (x.0 + u64::from(r.turns), x.1 + u64::from(r.decisions)));
    let mut wins = [0u32; 2];
    let (mut draws, mut endless) = (0, 0);
    let mut panics = std::collections::BTreeMap::new();
    for r in &rows {
        match &r.outcome {
            Outcome::Finished(GameResult::Win { winner }) => wins[winner.index()] += 1,
            Outcome::Finished(GameResult::Draw) => draws += 1,
            Outcome::Unfinished => endless += 1,
            Outcome::Panicked { message, .. } => *panics.entry(message.chars().take(160).collect::<String>()).or_insert(0) += 1,
        }
    }
    let mut ms: Vec<f64> = rows.iter().map(|r| r.elapsed.as_secs_f64() * 1e3).collect();
    ms.sort_by(f64::total_cmp);
    let g = n as f64;
    println!(
        "{a} vs {b}: {n} games, {threads} threads: {:.0} games/s; per thread-second {:.0}; {:.3} ms a game (median {:.3}, longest {:.1}); {:.1} turns, {:.0} decisions a game; {:.2} us a decision, {:.1} us a turn",
        g / wall, g / cpu, cpu * 1e3 / g, ms[ms.len() / 2], ms[ms.len() - 1], turns as f64 / g, decisions as f64 / g, cpu * 1e6 / decisions as f64, cpu * 1e6 / turns as f64
    );
    println!("wins {wins:?} draws {draws} endless {endless} panics {panics:?}");
}

/// At every priority decision of greedy games: copy, deal the hidden cards anew, and for every option play it until the
/// stack is empty again (both players passing, first options elsewhere), as the floor's look-ahead does.
fn look(pool: &Arc<CardPool>, ds: &[Vec<CardRef>], n: u64, seed: u64) {
    let mut agents = [by_name("greedy", 1).unwrap(), by_name("greedy", 2).unwrap()];
    let (mut copy, mut deal, mut view, mut run) = (Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let (mut points, mut options, mut steps, mut stuck) = (0u64, 0u64, 0u64, 0u64);
    let all = Instant::now();
    for i in 0..n {
        let mut e = Engine::new(pool.clone(), &config(ds, seed * 1_000_000 + i));
        for _ in 0..5000 {
            let d = match e.current() {
                StepResult::Over(_) => break,
                StepResult::Decision(d) => d.clone(),
            };
            if matches!(d.kind, DecisionKind::PriorityAction) && d.options.len() > 1 {
                points += 1;
                let t = Instant::now();
                let mut world = e.clone();
                copy += t.elapsed();
                let t = Instant::now();
                world.determinize(d.player, mix(seed ^ points));
                deal += t.elapsed();
                let t = Instant::now();
                std::hint::black_box(world.state().observe(d.player));
                view += t.elapsed();
                let StepResult::Decision(wd) = world.current().clone() else { continue };
                let t = Instant::now();
                for (o, c) in wd.options.iter().enumerate() {
                    if matches!(c, Choice::Pass) {
                        continue;
                    }
                    options += 1;
                    let mut sim = world.clone();
                    if sim.step(o as u32).is_err() {
                        continue;
                    }
                    let mut k = 0;
                    loop {
                        let choice = match sim.current() {
                            StepResult::Over(_) => break,
                            StepResult::Decision(x) => {
                                if matches!(x.kind, DecisionKind::PriorityAction) {
                                    if sim.state().stack.is_empty() {
                                        break;
                                    }
                                    x.options.iter().position(|c| matches!(c, Choice::Pass)).unwrap_or(0)
                                } else {
                                    0
                                }
                            }
                        };
                        k += 1;
                        if k > 60 {
                            stuck += 1;
                            break;
                        }
                        if sim.step(choice as u32).is_err() {
                            break;
                        }
                    }
                    steps += k + 1;
                    std::hint::black_box(sim.state().turn_number);
                }
                run += t.elapsed();
            }
            let c = agents[d.player.index()].choose_in(&e, &d);
            if e.step(c).is_err() {
                break;
            }
        }
    }
    let us = |d: Duration, k: u64| d.as_secs_f64() * 1e6 / k.max(1) as f64;
    println!("{n} greedy games with a look at every option: {:.2} ms a game in all", all.elapsed().as_secs_f64() * 1e3 / n as f64);
    println!("{:.0} decisions with something to do a game, {:.1} options each, {:.1} engine steps an option, {stuck} not finished after 60", points as f64 / n as f64, options as f64 / points as f64, steps as f64 / options as f64);
    println!("copy {:.2} us, new deal {:.2} us, seat's view {:.2} us, one option looked at {:.2} us (with its copy)", us(copy, points), us(deal, points), us(view, points), us(run, options));
}

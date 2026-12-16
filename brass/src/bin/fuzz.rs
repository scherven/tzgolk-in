//! Many random games with invariant checks, plus coverage of rare rules.
//!
//!     cargo run --release --bin fuzz -- [--games N] [--players N] [--uniform]
//!
//! Progress is written to fuzz-progress.txt every 1000 games, so a long run
//! stopped with Ctrl-C keeps its counts; the first failure is written to
//! fuzz-failure.txt with the seed to replay (`watch <seed> <players>`).
use brass::data::*;
use brass::engine::{self, Node, Step, MERCHANT_BEER};
use brass::state::Frame;
use brass::{busy_random, invariants, Config};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::collections::BTreeMap;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<u64>().ok());
    let games = get("--games").unwrap_or(2000);
    let only_n = get("--players").map(|x| x as u8);
    let uniform = args.iter().any(|a| a == "--uniform");

    let mut cov: BTreeMap<&str, u64> = BTreeMap::new();
    let mut steps_total = 0u64;
    let mut max_branch = 0usize;
    let mut vp_sum = [0i64; 3];
    let mut vp_n = [0i64; 3];
    let t0 = Instant::now();
    for g in 0..games {
        let n = only_n.unwrap_or(2 + (g % 3) as u8);
        let seed = g;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::new(n));
        loop {
            if let Err(e) = invariants::validate(&s) {
                let msg = format!("seed {seed} players {n}: {e}\n{}", brass::describe::render(&s));
                std::fs::write("fuzz-failure.txt", &msg).ok();
                eprintln!("{msg}");
                std::process::exit(1);
            }
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o);
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    max_branch = max_branch.max(ls.len());
                    let i = if uniform { rng.gen_range(0..ls.len()) } else { busy_random(&s, &ls, &mut rng) };
                    let st = ls[i];
                    let top = s.stack.top().unwrap();
                    let key = match (top, st) {
                        (Frame::Act, Step::Build { slot, .. }) if !s.slots[slot as usize].is_empty() => {
                            if s.slots[slot as usize].owner == s.current() { "build: overbuild own" } else { "build: overbuild other" }
                        }
                        (Frame::Act, Step::Build { card, .. }) if card == WILD_LOC || card == WILD_IND => "build: with wild",
                        (Frame::Act, Step::Build { slot, .. }) if slot_loc(slot) >= FARM_N => "build: farm brewery",
                        (Frame::Act, Step::Build { .. }) => "build",
                        (Frame::Act, Step::Network { .. }) => "network",
                        (Frame::NetworkMore, Step::Network { .. }) => "network: second rail link",
                        (Frame::Act, Step::Develop { .. }) => "develop",
                        (Frame::DevelopMore, Step::Develop { .. }) => "develop: second tile",
                        (Frame::Act, Step::Sell { .. }) => "sell",
                        (Frame::SellMore, Step::Sell { .. }) => "sell: further tile",
                        (Frame::Gloucester, Step::Develop { .. }) => "bonus: gloucester develop",
                        (_, Step::Loan) => "loan",
                        (_, Step::Scout) => "scout",
                        (_, Step::Pass) => "pass",
                        (_, Step::BeerFrom { src }) if src >= MERCHANT_BEER => "beer: merchant",
                        (_, Step::BeerFrom { .. }) => "beer: choice of brewery",
                        (_, Step::CoalFrom { .. }) => "coal: tie between mines",
                        (_, Step::IronFrom { .. }) => "iron: choice of works",
                        (_, Step::RemoveTile { .. }) => "shortfall: remove tile",
                        _ => "",
                    };
                    if !key.is_empty() {
                        *cov.entry(key).or_default() += 1;
                    }
                    let coal_before = s.coal;
                    let iron_before = s.iron;
                    engine::apply_step(&mut s, st);
                    if s.coal > coal_before {
                        *cov.entry("market: coal sold to market").or_default() += 1;
                    }
                    if s.iron > iron_before {
                        *cov.entry("market: iron sold to market").or_default() += 1;
                    }
                    if s.coal < coal_before && coal_before > 0 && s.coal == 0 {
                        *cov.entry("market: coal market emptied").or_default() += 1;
                    }
                    steps_total += 1;
                }
            }
        }
        for p in s.seats() {
            vp_sum[n as usize - 2] += s.players[p as usize].vp as i64;
            vp_n[n as usize - 2] += 1;
        }
        if (g + 1) % 1000 == 0 {
            let line = format!("{} games ok, {:.1}s\n", g + 1, t0.elapsed().as_secs_f64());
            std::fs::write("fuzz-progress.txt", &line).ok();
            eprint!("{line}");
        }
    }
    let secs = t0.elapsed().as_secs_f64();
    println!("{games} games, {steps_total} decisions, {:.0} games/s, max branching {max_branch}", games as f64 / secs);
    for k in 0..3 {
        if vp_n[k] > 0 {
            println!("  {}p: mean final VP {:.1}", k + 2, vp_sum[k] as f64 / vp_n[k] as f64);
        }
    }
    println!("rule coverage (times taken):");
    for (k, v) in &cov {
        println!("  {k:<32} {v}");
    }
}

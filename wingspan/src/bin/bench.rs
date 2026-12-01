//! Random-playout throughput (no invariant checks), plus state size.
//!
//!     cargo run --release --bin bench -- [--games N] [--players P] [--sets european]
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::engine::{self, Node};
use wingspan::Config;
use wingspan::data::Set;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // --sets european,oceania: expansions to add to core (RULES-EUROPEAN §EU-1.1).
    let sets: Vec<Set> = args
        .iter()
        .position(|a| a == "--sets")
        .and_then(|i| args.get(i + 1))
        .map(|v| {
            // Names as `--sets` elsewhere (`agent::SET_NAMES`); `all` is
            // every set, `promos` the six promo packs.
            v.split(',')
                .filter(|x| !x.is_empty() && *x != "core")
                .flat_map(|x| -> Vec<Set> {
                    match x {
                        "all" => wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).filter(|&s| s != Set::Core).collect(),
                        "promos" => wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).filter(|s| format!("{s:?}").starts_with("Promo")).collect(),
                        other => vec![wingspan::agent::SET_NAMES
                            .iter()
                            .find(|(n, _)| *n == other)
                            .unwrap_or_else(|| panic!("unknown set {other}"))
                            .1],
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let get = |k: &str, d: u64| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).map(|v| v.parse().unwrap()).unwrap_or(d);
    let games = get("--games", 20000);
    let n = get("--players", 4) as u8;
    let mut rng = SmallRng::seed_from_u64(1);
    let (mut decisions, mut chances) = (0u64, 0u64);
    let t0 = std::time::Instant::now();
    for _ in 0..games {
        let mut s = engine::new_game(Config::with_sets(n, &sets));
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    chances += 1;
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                Node::Decision(_) => {
                    decisions += 1;
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
    let dt = t0.elapsed().as_secs_f64();
    println!(
        "{n}p: {:.0} games/s, {:.2} M decisions/s, {:.0} decisions + {:.0} chance events per game; GameState {} bytes",
        games as f64 / dt,
        decisions as f64 / dt / 1e6,
        decisions as f64 / games as f64,
        chances as f64 / games as f64,
        std::mem::size_of::<wingspan::GameState>()
    );
}

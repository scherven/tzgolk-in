//! Random playouts with invariant checks after every step.
//!
//!     cargo run --release --bin fuzz -- [--games N] [--players P] [--seed S] [--sets european]
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::engine::{self, Node};
use wingspan::data::Set;
use wingspan::{invariants, score, Config};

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
    let get = |k: &str, d: u64| -> u64 {
        args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).map(|v| v.parse().unwrap()).unwrap_or(d)
    };
    let games = get("--games", 1000);
    let players = get("--players", 0) as u8; // 0 = cycle 2..5
    let seed0 = get("--seed", 1);
    let mut steps = 0u64;
    let mut decisions = 0u64;
    let mut max_width = 0usize;
    let mut total_score = 0u64;
    let coverage = args.iter().any(|a| a == "--coverage");
    let mut kinds: std::collections::BTreeMap<String, u64> = Default::default();
    let t0 = std::time::Instant::now();
    let bar = |done: u64| {
        let w = 40;
        let filled = (done * w / games.max(1)) as usize;
        eprint!("\r[{}{}] {done}/{games} games", "#".repeat(filled), "-".repeat(w as usize - filled));
    };
    for g in 0..games {
        if g % 100 == 0 {
            bar(g);
        }
        let seed = seed0 + g;
        let n = if players == 0 { 2 + (g % 4) as u8 } else { players };
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::with_sets(n, &sets));
        loop {
            if let Err(e) = invariants::validate(&s) {
                eprintln!("seed {seed} ({n}p) step {steps}: {e}\nstack: {:?}", s.stack);
                std::process::exit(1);
            }
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o);
                }
                Node::Decision(_) => {
                    if coverage {
                        let k = format!("{:?}", s.stack.top().unwrap());
                        let k = k.split(|c: char| c == ' ' || c == '{' || c == '(').take(if k.starts_with("Power(Promo") { 3 } else { 2 }).collect::<Vec<_>>().join(" ");
                        *kinds.entry(k).or_default() += 1;
                    }
                    let ls = engine::legal_steps(&s);
                    max_width = max_width.max(ls.len());
                    decisions += 1;
                    let st = ls[rng.gen_range(0..ls.len())];
                    engine::apply_step(&mut s, st);
                }
            }
            steps += 1;
        }
        total_score += score::scores(&s).iter().take(n as usize).map(|&x| x as u64).sum::<u64>() / n as u64;
    }
    bar(games);
    eprintln!();
    let label = if sets.is_empty() { String::new() } else { format!("[sets: core+{}] ", sets.iter().map(|s| format!("{s:?}").to_lowercase()).collect::<Vec<_>>().join("+")) };
    let line = format!(
        "{label}{games} games ok: {steps} steps, {decisions} decisions, max width {max_width}, mean score {:.1}, {:.2?}",
        total_score as f64 / games as f64,
        t0.elapsed()
    );
    println!("{line}");
    for (k, v) in &kinds {
        println!("  {v:>9}  {k}");
    }
    // Last result, read by tools/status.py for STATUS.md.
    let file = if sets.is_empty() { "fuzz-last.txt".to_string() } else { format!("fuzz-last-{}.txt", sets.iter().map(|s| format!("{s:?}").to_lowercase()).collect::<Vec<_>>().join("-")) };
    let _ = std::fs::write(file, format!("{line}\n"));
}

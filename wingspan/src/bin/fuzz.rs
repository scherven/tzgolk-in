//! Random playouts with invariant checks after every step.
//!
//!     cargo run --release --bin fuzz -- [--games N] [--players P] [--seed S] [--sets european]
//!                                       [--det K]
//!
//! `--det K`: also, at every K-th decision, determinize the state for every
//! seat and play each determinization to the end at random, checking the
//! invariants and that every decision has a legal step (what IS-MCTS does at
//! every simulation). A failure prints the seed and exits 1.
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
    let det_every = get("--det", 0);
    let mut det_playouts = 0u64;
    let mut det_foreign = 0u64;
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
                    if det_every > 0 && decisions % det_every == 0 {
                        for o in s.seats() {
                            let mut drng = SmallRng::seed_from_u64(seed.wrapping_mul(1_000_003) ^ decisions ^ (o.0 as u64) << 56);
                            let t = wingspan::determinize::determinize(&s, o, &mut drng);
                            if foreign_dead(&t, o) {
                                det_foreign += 1;
                                continue;
                            }
                            if let Err(e) = det_playout(t, &mut drng) {
                                eprintln!("\nseed {seed} ({n}p) decision {decisions}, determinized for seat {}: {e}\nstack: {:?}", o.0, s.stack);
                                std::process::exit(1);
                            }
                            det_playouts += 1;
                        }
                    }
                    let ls = engine::legal_steps(&s);
                    if ls.is_empty() {
                        eprintln!("seed {seed} ({n}p) step {steps}: no legal step\nstack: {:?}", s.stack);
                        std::process::exit(1);
                    }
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
    if det_every > 0 {
        println!("  {det_playouts} determinized playouts ok ({det_foreign} skipped: another seat's pending decision has no legal step in that world)");
    }
    for (k, v) in &kinds {
        println!("  {v:>9}  {k}");
    }
    // Last result, read by tools/status.py for STATUS.md.
    let file = if sets.is_empty() { "fuzz-last.txt".to_string() } else { format!("fuzz-last-{}.txt", sets.iter().map(|s| format!("{s:?}").to_lowercase()).collect::<Vec<_>>().join("-")) };
    if det_every == 0 {
        let _ = std::fs::write(file, format!("{line}\n"));
    }
}

/// Determinized for a seat `o` that is not the mover, the mover's pending
/// decision can depend on cards `o` cannot see (Grey Teal keeps a drawn card
/// living in a habitat; a [rodent] card payment continues with higher card
/// ids), and in that world have no legal step: the world contradicts what
/// the mover knows. Such determinizations are skipped. Search never makes
/// them: it determinizes only for the mover, whose legal steps depend only
/// on what it sees (tests/determinize.rs); for the mover this is an error.
fn foreign_dead(t: &wingspan::state::GameState, o: wingspan::ids::Seat) -> bool {
    matches!(engine::node(t), Node::Decision(m) if m != o) && engine::legal_steps(t).is_empty()
}

/// Play a determinized state to the end at random, checking the invariants
/// and that every decision has a legal step. Panics are caught and reported.
fn det_playout(mut t: wingspan::state::GameState, rng: &mut SmallRng) -> Result<(), String> {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), String> {
        let mut k = 0u32;
        loop {
            invariants::validate(&t).map_err(|e| format!("playout step {k}: {e}\nstack: {:?}", t.stack))?;
            match engine::node(&t) {
                Node::Terminal => return Ok(()),
                Node::Chance => {
                    let o = engine::sample_chance(&t, rng);
                    engine::apply_chance(&mut t, o);
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&t);
                    if ls.is_empty() {
                        return Err(format!("playout step {k}: no legal step\nstack: {:?}", t.stack));
                    }
                    engine::apply_step(&mut t, ls[rng.gen_range(0..ls.len())]);
                }
            }
            k += 1;
        }
    }));
    match r {
        Ok(x) => x,
        Err(p) => Err(format!("panic: {}", p.downcast_ref::<String>().cloned().or(p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())),
    }
}

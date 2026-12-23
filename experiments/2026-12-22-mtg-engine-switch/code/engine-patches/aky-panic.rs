//! aky-panic KEY...: plays the random-deck games of `aky-check random` with these keys; where one panics, says
//! what was decided last, on which board, and where in the engine.
use antikythera_core::decision::StepResult;
use antikythera_core::engine::{Engine, GameConfig};
use std::sync::{Arc, Mutex};
#[path = "aky-check.rs"]
#[allow(dead_code)]
mod check;
use check::mix;
static AT: Mutex<String> = Mutex::new(String::new());
fn main() {
    let pool = Arc::new(antikythera_dsl::builtin_pool());
    std::panic::set_hook(Box::new(|i| {
        let b = std::backtrace::Backtrace::force_capture().to_string();
        let mut s = format!("{i}\n");
        for l in b.lines() { if l.contains("antikythera_core::") { s += l.trim(); s.push('\n'); } }
        *AT.lock().unwrap() = s;
    }));
    for k in std::env::args().skip(1).map(|x| x.parse::<u64>().unwrap()) {
        let deck = |x: u64| antikythera_sim::decks::random_deck(&pool, mix(x));
        let config = GameConfig { decks: vec![deck(k), deck(k ^ 0xABCD)], starting_life: 20, seed: k, logging: false, sideboards: Vec::new() };
        let mut e = Engine::new(pool.clone(), &config);
        let mut steps = 0u64;
        let mut last: Vec<String> = Vec::new();
        while let StepResult::Decision(d) = e.current() {
            if steps >= 6000 { break; }
            let i = (mix(k.wrapping_mul(1_000_003) ^ steps) % d.options.len() as u64) as u32;
            let s = e.shown_state();
            last.push(format!("{:?} {:?}: {}", d.player, d.kind, d.options[i as usize].describe(s)).chars().take(300).collect());
            let board = s.describe(d.player);
            steps += 1;
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { e.step(i).unwrap(); })).is_ok();
            if !ok { println!("=== {k} step {steps}\n{board}\n{}\n{}", last[last.len().saturating_sub(6)..].join("\n"), AT.lock().unwrap()); break; }
        }
    }
}

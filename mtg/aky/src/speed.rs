//! `aky-play speed DECKS.jsonl GAMES THREADS SEED`: how fast the bare engine
//! plays random games as it is built here. The same file is compiled by the
//! stand-alone program of the experiment record (`code/architect/standalone`),
//! with link-time optimisation as Antikythera's own workspace has it, so the
//! two numbers differ by the build alone. The hash over all games must agree.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use antikythera_core::card::{CardPool, CardRef};
use antikythera_core::decision::StepResult;
use antikythera_core::engine::{Engine, GameConfig};

/// SplitMix64's output function: seeds from numbers.
pub fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Decks from a file of JSON lines (`{"deck": [names]}`), and how many of them
/// name a card the pool doesn't have (left out, and reported by the caller).
pub fn decks(pool: &CardPool, path: &str) -> (Vec<Vec<CardRef>>, usize) {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let (mut out, mut left_out) = (Vec::new(), 0);
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: serde_json::Value = serde_json::from_str(line).expect("a JSON line");
        let names = v["deck"].as_array().expect("a \"deck\" list");
        match names.iter().map(|n| pool.lookup(n.as_str().unwrap_or(""))).collect::<Option<Vec<_>>>() {
            Some(d) => out.push(d),
            None => left_out += 1,
        }
    }
    (out, left_out)
}

/// One game with every choice uniformly random: decisions and a hash of them.
fn game(pool: &Arc<CardPool>, ds: &[Vec<CardRef>], k: u64) -> (u64, u64) {
    let n = ds.len() as u64;
    let deck = |x: u64| ds[(mix(x) % n) as usize].clone();
    let config = GameConfig { decks: vec![deck(k), deck(k ^ 0xABCD)], starting_life: 20, seed: k, logging: false, sideboards: Vec::new() };
    let mut e = Engine::new(pool.clone(), &config);
    let (mut steps, mut hash) = (0u64, 0u64);
    while let StepResult::Decision(d) = e.current() {
        if steps == 20_000 {
            break;
        }
        let i = mix(k.wrapping_mul(1_000_003) ^ steps) % d.options.len() as u64;
        (steps, hash) = (steps + 1, mix(hash ^ i));
        e.step(i as u32).expect("an offered option");
    }
    (steps, mix(hash ^ u64::from(e.state().turn_number)))
}

pub fn run(path: &str, games: u64, threads: u64, seed: u64) {
    let t = Instant::now();
    let pool = Arc::new(antikythera_dsl::builtin_pool());
    let load = t.elapsed().as_secs_f64();
    let (ds, left_out) = decks(&pool, path);
    let next = AtomicU64::new(0);
    let wall = Instant::now();
    let work = || {
        let t = Instant::now();
        let (mut steps, mut hash) = (0u64, 0u64);
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= games {
                return (steps, hash, t.elapsed().as_secs_f64());
            }
            let (s, h) = game(&pool, &ds, seed * 1_000_000 + i);
            steps += s;
            hash = hash.wrapping_add(h);
        }
    };
    let rows: Vec<(u64, u64, f64)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads).map(|_| std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, work).expect("a thread")).collect();
        hs.into_iter().map(|h| h.join().expect("no panic")).collect()
    });
    let wall = wall.elapsed().as_secs_f64();
    let steps: u64 = rows.iter().map(|r| r.0).sum();
    let hash = rows.iter().fold(0u64, |h, r| h.wrapping_add(r.1));
    let busy: f64 = rows.iter().map(|r| r.2).sum();
    println!(
        "{} decks ({left_out} left out), pool in {load:.2} s; {games} games, {threads} threads: {:.0} games/s, {:.3} ms a game, {:.0} decisions a game, {:.3} us a decision; hash {hash:016x}",
        ds.len(), games as f64 / wall, busy * 1e3 / games as f64, steps as f64 / games as f64, busy * 1e6 / steps as f64
    );
}

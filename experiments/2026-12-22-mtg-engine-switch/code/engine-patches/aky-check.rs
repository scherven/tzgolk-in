//! aky-check DECKS.jsonl|random GAMES THREADS SEED [checks]
//! Plays random games; prints a hash over every decision (kind, player, options) and choice, and with the layer's
//! patches ("layer" feature) checks them at every question.
use antikythera_core::card::{CardPool, CardRef};
use antikythera_core::decision::StepResult;
use antikythera_core::engine::{Engine, GameConfig};
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
struct Fnv(u64);
impl Hasher for Fnv {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, b: &[u8]) { for x in b { self.0 = (self.0 ^ u64::from(*x)).wrapping_mul(0x100_0000_01b3); } }
}
fn decks(pool: &CardPool, path: &str) -> Vec<Vec<CardRef>> {
    std::fs::read_to_string(path).expect("deck file").lines().filter_map(|line| {
        let v: serde_json::Value = serde_json::from_str(line).expect("json");
        v["deck"].as_array()?.iter().map(|n| { let n = n.as_str()?; pool.lookup(n).or_else(|| pool.lookup(n.split(" // ").next()?)) }).collect()
    }).collect()
}
pub type Tally = BTreeMap<String, u64>;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let pool = Arc::new(antikythera_dsl::builtin_pool());
    let ds = if a[0] == "random" { Vec::new() } else { decks(&pool, &a[0]) };
    let (n, threads, seed): (u64, u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap());
    let checks: Vec<String> = a[4..].to_vec();
    let next = AtomicU64::new(0);
    let rows: Vec<(u64, u64, u64, Tally)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads).map(|_| std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, || {
            let (mut hash, mut steps, mut over, mut t) = (0u64, 0u64, 0u64, Tally::new());
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n { return (hash, steps, over, t); }
                let k = seed * 1_000_000 + i;
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut t = Tally::new();
                    let r = game(&pool, &ds, k, &checks, &mut t);
                    (r, t)
                }));
                match r {
                    Ok(((h, st, o), t2)) => { hash = hash.wrapping_add(h); steps += st; over += u64::from(o); for (k, v) in t2 { *t.entry(k).or_insert(0) += v; } }
                    Err(e) => { let m = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                        *t.entry(format!("PANIC game {k}: {}", m.chars().take(300).collect::<String>())).or_insert(0) += 1; }
                }
            }
        }).unwrap()).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut t = Tally::new();
    let (mut hash, mut steps, mut over) = (0u64, 0, 0);
    for (h, s, o, m) in rows { hash = hash.wrapping_add(h); steps += s; over += o; for (k, v) in m { *t.entry(k).or_insert(0) += v; } }
    println!("{n} games, {over} finished, {steps} decisions, hash {hash:016x}");
    for (k, v) in t { println!("  {v:>8}  {k}"); }
}
fn game(pool: &Arc<CardPool>, ds: &[Vec<CardRef>], k: u64, checks: &[String], t: &mut Tally) -> (u64, u64, bool) {
    let deck = |x: u64| if ds.is_empty() { antikythera_sim::decks::random_deck(pool, mix(x)) } else { ds[(mix(x) % ds.len() as u64) as usize].clone() };
    let config = GameConfig { decks: vec![deck(k), deck(k ^ 0xABCD)], starting_life: 20, seed: k, logging: false, sideboards: Vec::new() };
    let mut e = Engine::new(pool.clone(), &config);
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    let mut steps = 0u64;
    #[cfg(feature = "layer")]
    let mut st = layer::Watch::new(&e, k, checks);
    #[cfg(not(feature = "layer"))]
    let _ = (checks, &t);
    while let StepResult::Decision(d) = e.current() {
        if steps >= 6000 { break; }
        d.player.hash(&mut h); d.kind.hash(&mut h); d.options.hash(&mut h);
        let i = (mix(k.wrapping_mul(1_000_003) ^ steps) % d.options.len() as u64) as u32;
        i.hash(&mut h);
        #[cfg(feature = "layer")]
        st.check(&e, i, t);
        steps += 1;
        e.step(i).expect("an offered option");
    }
    (h.finish(), steps, e.is_over())
}
#[cfg(feature = "layer")]
#[path = "../layer.rs"]
mod layer;

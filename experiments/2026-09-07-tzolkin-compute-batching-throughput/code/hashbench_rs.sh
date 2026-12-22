# Recovered verbatim from session transcript c4bd7590-6b82-4185-8b9a-4915817d4c60,
# subagent agent-a9d30033fc1103274 ('Investigate free compute options'), Bash tool call at 2026-09-07T03:03:40.993Z.
# Ran in that session's scratchpad (since wiped); outputs fed rs/docs/COMPUTE.md §1-2.
S="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/scratchpad"; cat > "$S/repo/src/bin/hashbench.rs" <<'EOF'
//! Scratchpad-only: cost of the transposition index key.
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::time::Instant;
use tzolkin::game::Game;
use tzolkin::ids::*;
use tzolkin::phase::Phase;
use tzolkin::state::GameState;

// FxHash, the rustc hasher: one multiply-xor-rotate per 8 bytes.
#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, bytes: &[u8]) {
        let mut c = bytes.chunks_exact(8);
        for w in &mut c {
            let v = u64::from_le_bytes(w.try_into().unwrap());
            self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        }
        for &b in c.remainder() {
            self.0 = (self.0.rotate_left(5) ^ b as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        }
    }
}
#[derive(Default, Clone)]
struct FxB;
impl std::hash::BuildHasher for FxB { type Hasher = Fx; fn build_hasher(&self) -> Fx { Fx(0) } }

fn main() {
    let mut states = Vec::new();
    let mut seed = 0u64;
    while states.len() < 4096 {
        let mut g = Game::new(seed); seed += 1;
        for _ in 0..27 { g.play_round(); states.push(g.state); if states.len() >= 4096 { break } }
    }
    let keys: Vec<(GameState, Phase, PlayerId, u8)> =
        states.iter().map(|s| (*s, Phase::Mode, PlayerId::ALL[0], 0)).collect();
    let r = 2_000_000usize;

    let t = Instant::now();
    let mut acc = 0u64;
    for i in 0..r { let mut h = DefaultHasher::new(); keys[i & 4095].hash(&mut h); acc ^= h.finish(); }
    println!("SipHash (std default) over key: {:>7.3} us", t.elapsed().as_secs_f64()*1e6/r as f64);

    let t = Instant::now();
    for i in 0..r { let mut h = Fx::default(); keys[i & 4095].hash(&mut h); acc ^= h.finish(); }
    println!("FxHash                       : {:>7.3} us", t.elapsed().as_secs_f64()*1e6/r as f64);

    // Realistic: lookup in a populated map, which is what a descent does.
    let mut std_map: HashMap<(GameState, Phase, PlayerId, u8), u32> = HashMap::new();
    let mut fx_map: HashMap<(GameState, Phase, PlayerId, u8), u32, FxB> = HashMap::default();
    for (i, k) in keys.iter().enumerate() { std_map.insert(*k, i as u32); fx_map.insert(*k, i as u32); }
    let r2 = 500_000usize;
    let t = Instant::now();
    for i in 0..r2 { acc ^= *std_map.get(&keys[i & 4095]).unwrap() as u64; }
    println!("HashMap::get, SipHash        : {:>7.3} us", t.elapsed().as_secs_f64()*1e6/r2 as f64);
    let t = Instant::now();
    for i in 0..r2 { acc ^= *fx_map.get(&keys[i & 4095]).unwrap() as u64; }
    println!("HashMap::get, FxHash         : {:>7.3} us", t.elapsed().as_secs_f64()*1e6/r2 as f64);
    if acc == 12345 { println!("{acc}") }
    println!("\nkey size = {} B", std::mem::size_of::<(GameState, Phase, PlayerId, u8)>());
}
EOF
cd "$S/repo" && cargo build --release --offline 2>&1 | grep -E '^error' | head -10; ./target/release/hashbench

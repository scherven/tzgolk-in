# Recovered verbatim from session transcript c4bd7590-6b82-4185-8b9a-4915817d4c60,
# subagent agent-a9d30033fc1103274 ('Investigate free compute options'), Bash tool call at 2026-09-07T02:57:38.716Z.
# Ran in that session's scratchpad (since wiped); outputs fed rs/docs/COMPUTE.md §1-2.
S="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/scratchpad"; cat > "$S/repo/src/bin/encbench.rs" <<'EOF'
//! Scratchpad-only: costs of the per-evaluation CPU work.
use std::time::Instant;
use tzolkin::encode::{edges, encode, encode_choices, EdgeSpec, D_IN};
use tzolkin::game::Game;
use tzolkin::ids::*;
use tzolkin::moves::choices_for_worker;
use tzolkin::phase::Phase;
use tzolkin::state::GameState;

fn corpus(n: usize) -> Vec<GameState> {
    let mut v = Vec::with_capacity(n);
    let mut seed = 0u64;
    while v.len() < n {
        let mut g = Game::new(seed);
        seed += 1;
        for _ in 0..27 {
            g.play_round();
            if g.state.day > 8 { v.push(g.state); }
            if v.len() >= n { break; }
        }
    }
    v
}

fn main() {
    let states = corpus(2000);
    println!("{} mid/late-game states, GameState = {} B", states.len(), std::mem::size_of::<GameState>());

    let mut out = vec![0f32; D_IN];
    let phases = [Phase::Beg, Phase::Mode, Phase::Placing { n: 1 }, Phase::PickWorker];

    // 1. state encode
    for ph in phases {
        let r = 200_000;
        let t = Instant::now();
        for i in 0..r { encode(&states[i % states.len()], PlayerId::ALL[i & 3], ph, &mut out); }
        let us = t.elapsed().as_secs_f64() * 1e6 / r as f64;
        println!("encode({:?})  {:>7.3} us   -> {:>8.0}/s/core", ph, us, 1e6 / us);
    }

    // 2. edge reconstruction (what the search hands the net at each node)
    for ph in phases {
        let r = 100_000;
        let t = Instant::now();
        let mut nz = 0u64;
        for i in 0..r {
            let g = &states[i % states.len()];
            let p = PlayerId::ALL[i & 3];
            let n = match ph {
                Phase::Beg => 4, Phase::Mode => 2, Phase::Placing { .. } => 7, _ => 4,
            };
            if let EdgeSpec::Fixed { idx, .. } = edges(g, p, ph, n) { nz += idx.len() as u64; }
        }
        println!("edges({:?})   {:>7.3} us   (matched {} slots)", ph, t.elapsed().as_secs_f64()*1e6/r as f64, nz);
    }

    // 3. Take nodes: choices_for_worker + encode_choices, the wide case
    let mut samples: Vec<(GameState, PlayerId, Gear, Pos)> = Vec::new();
    for g in states.iter().take(400) {
        for &p in &PlayerId::ALL {
            for w in g.on_board(p) {
                if let Some((gear, pos)) = g.loc(w).on_board() { samples.push((*g, p, gear, pos)); }
            }
        }
    }
    println!("\n{} on-board workers sampled", samples.len());
    let mut widths: Vec<usize> = Vec::new();
    let t = Instant::now();
    for (g, p, gear, pos) in &samples { widths.push(choices_for_worker(g, *p, *gear, *pos).len()); }
    let gen_us = t.elapsed().as_secs_f64() * 1e6 / samples.len() as f64;
    widths.sort_unstable();
    let q = |f: f64| widths[((widths.len() - 1) as f64 * f) as usize];
    println!("choices_for_worker: {:>7.3} us   width p50 {} p90 {} p99 {} max {} mean {:.1}",
        gen_us, q(0.5), q(0.9), q(0.99), widths[widths.len()-1],
        widths.iter().sum::<usize>() as f64 / widths.len() as f64);

    let mut feats = Vec::new();
    let mut tot = 0usize;
    let t = Instant::now();
    for (g, p, gear, pos) in &samples {
        let cs = choices_for_worker(g, *p, *gear, *pos);
        tot += cs.len();
        encode_choices(g, *p, &cs, &mut feats);
    }
    let both = t.elapsed().as_secs_f64() * 1e6 / samples.len() as f64;
    println!("  + encode_choices: {:>7.3} us total ({:.3} us/candidate, {} candidates)",
        both, (both - gen_us) * samples.len() as f64 / tot as f64, tot);
}
EOF
cd "$S/repo" && cargo build --release --offline 2>&1 | grep -E '^(error|warning: unused)' | head -20; ./target/release/encbench

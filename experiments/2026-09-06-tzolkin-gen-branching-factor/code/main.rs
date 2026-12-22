// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/subagents/agent-a143972e5db09fc5b.jsonl
// line 138, 2026-09-07T02:22:14.747Z (UTC); written by heredoc to $SP/probe/src/main.rs; version 5 of 5
// (scratchpad file, never committed)
use tzolkin::game::Game;
use tzolkin::ids::*;
use tzolkin::moves::{count_legal_moves, legal_moves};
fn pct(v: &[usize], q: f64) -> usize { if v.is_empty() {0} else { v[((v.len() as f64 - 1.0)*q) as usize] } }
fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(60);
    for sampled in [false, true] {
        let mut c = Vec::new();
        for seed in 0..games {
            let mut g = Game::new(seed);
            while !g.state.over {
                g.state.current = g.state.first_player;
                for _ in 0..N_PLAYERS {
                    c.push(count_legal_moves(&g.state, g.state.current));
                    if sampled { g.take_turn_sampled(); } else {
                        // stats.rs driver: deterministic modulo pick over the full list
                        let p = g.state.current;
                        let ms = legal_moves(&g.state, p);
                        if !ms.is_empty() { let i = seed as usize % ms.len(); let m = ms[i].clone(); g.play(p, &m); }
                    }
                    g.state.current = g.state.current.next(1);
                }
                g.resolve_first_player();
                g.rotate_for_test();
            }
        }
        c.sort_unstable();
        println!("{:<22} turns={:<7} mean {:>9.0}  p50 {:>6}  p90 {:>7}  p99 {:>9}  max {:>10}",
            if sampled {"sampled driver"} else {"stats.rs driver"}, c.len(),
            c.iter().sum::<usize>() as f64 / c.len() as f64,
            pct(&c,0.5), pct(&c,0.9), pct(&c,0.99), c.last().unwrap());
    }
}

// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/subagents/agent-a143972e5db09fc5b.jsonl
// line 105, 2026-09-07T02:15:55.642Z (UTC); written by heredoc to $SP/probe/src/main.rs; version 2 of 5
// (scratchpad file, never committed)
//! Two-level factoring: split "which space to step down to" from "which choice
//! there", and measure the widest node that survives.

use std::time::Instant;
use tzolkin::game::Game;
use tzolkin::ids::*;
use tzolkin::moves::choices_for_worker;
use tzolkin::spaces::choices_at;

fn pct(v: &[usize], q: f64) -> usize {
    if v.is_empty() { return 0; }
    v[((v.len() as f64 - 1.0) * q) as usize]
}
fn line(name: &str, v: &mut Vec<usize>) {
    v.sort_unstable();
    let mean = v.iter().sum::<usize>() as f64 / v.len().max(1) as f64;
    println!("  {name:<30} n={:<7} mean {:>8.1}  p50 {:>6}  p90 {:>6}  p99 {:>7}  max {:>8}",
        v.len(), mean, pct(v, 0.5), pct(v, 0.9), pct(v, 0.99), v.last().copied().unwrap_or(0));
}

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(400);

    let mut lvl1 = Vec::new();     // |choices_for_worker| (one-level factoring)
    let mut paydown = Vec::new();  // width of the "which space" node
    let mut at_space = Vec::new(); // |choices_at(j)| with fee paid
    let mut lvl2_turn = Vec::new();// widest node per turn under two-level factoring
    let mut lvl1_turn = Vec::new();// widest node per turn under one-level factoring
    let mut subs1 = Vec::new();
    let mut subs2 = Vec::new();
    let mut t1 = 0u128; let mut t2 = 0u128;

    for seed in 0..games {
        let mut g = Game::new(seed);
        while !g.state.over {
            g.state.current = g.state.first_player;
            for _ in 0..N_PLAYERS {
                let p = g.state.current;
                let board: Vec<WorkerId> = g.state.on_board(p).collect();
                let corn = g.state.players[p.idx()].corn;

                let mut w1 = board.len() + 1;
                let mut w2 = board.len() + 1;
                let mut spots = 0usize;
                for gear in Gear::ALL {
                    if g.state.lowest_free(gear).is_some() { spots += 1; }
                }
                if g.state.first_player_space.is_none() { spots += 1; }
                w1 = w1.max(spots + 1); w2 = w2.max(spots + 1);
                let mut nsub2 = 0usize;

                for &w in &board {
                    if let Some((gear, pos)) = g.state.loc(w).on_board() {
                        let t = Instant::now();
                        let a = choices_for_worker(&g.state, p, gear, pos).len();
                        t1 += t.elapsed().as_nanos();
                        lvl1.push(a); w1 = w1.max(a);

                        let t = Instant::now();
                        let reach = (pos.0.min(corn) + 1) as usize; // affordable step-downs
                        paydown.push(reach);
                        w2 = w2.max(reach);
                        nsub2 += 1;
                        for j in 0..=pos.0 {
                            let fee = pos.0 - j;
                            if fee > corn { continue; }
                            let mut probe = g.state;
                            probe.players[p.idx()].corn -= fee;
                            let n = choices_at(&probe, p, gear, Pos(j)).len();
                            at_space.push(n);
                            w2 = w2.max(n);
                        }
                        t2 += t.elapsed().as_nanos();
                    }
                }
                lvl1_turn.push(w1); lvl2_turn.push(w2);
                let avail = g.state.available(p).count();
                subs1.push(2 + 2 * board.len().max(avail));
                subs2.push(2 + 2 * avail.max(0) + 3 * nsub2);

                g.take_turn_sampled();
                g.state.current = g.state.current.next(1);
            }
            g.resolve_first_player();
            g.rotate_for_test();
        }
    }

    println!("turns sampled: {}\n", lvl1_turn.len());
    println!("WIDEST NODE PER TURN");
    line("one-level factoring", &mut lvl1_turn);
    line("two-level factoring", &mut lvl2_turn);
    println!("\nNODE WIDTHS");
    line("|choices_for_worker| (lvl1)", &mut lvl1);
    line("which space to step to (lvl2)", &mut paydown);
    line("|choices_at(j)| (lvl2)", &mut at_space);
    println!("\nDEPTH (evaluate() calls per turn)");
    line("one-level", &mut subs1);
    line("two-level", &mut subs2);
    println!("\ncost per turn: lvl1 {:.4} ms   lvl2 {:.4} ms",
        t1 as f64 / lvl1_turn.len() as f64 / 1e6,
        t2 as f64 / lvl1_turn.len() as f64 / 1e6);
}

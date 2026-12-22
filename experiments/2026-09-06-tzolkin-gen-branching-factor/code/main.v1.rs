// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/subagents/agent-a143972e5db09fc5b.jsonl
// line 70, 2026-09-07T02:12:17.336Z (UTC); written by heredoc to $SP/probe/src/main.rs; version 1 of 5
// (scratchpad file, never committed)
//! Measures the width of each *sub-decision* a factored search tree would have,
//! against the flat per-turn branching factor.

use std::time::Instant;
use tzolkin::game::Game;
use tzolkin::ids::*;
use tzolkin::moves::{choices_for_worker, count_legal_moves};
use tzolkin::spaces::choices_at;

fn pct(v: &[usize], q: f64) -> usize {
    if v.is_empty() { return 0; }
    v[((v.len() as f64 - 1.0) * q) as usize]
}
fn line(name: &str, v: &mut Vec<usize>) {
    v.sort_unstable();
    let mean = v.iter().sum::<usize>() as f64 / v.len().max(1) as f64;
    println!(
        "  {name:<28} n={:<8} mean {:>9.1}  p50 {:>7}  p90 {:>7}  p99 {:>9}  max {:>9}",
        v.len(), mean, pct(v, 0.5), pct(v, 0.9), pct(v, 0.99), v.last().copied().unwrap_or(0)
    );
}

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(150);

    let mut flat = Vec::new();            // count_legal_moves per turn
    let mut per_worker = Vec::new();      // |choices_for_worker| : the retrieve-choice node
    let mut n_onboard = Vec::new();       // |on_board| : the retrieve-worker node
    let mut n_spots = Vec::new();         // |placement spots| : the place-target node
    let mut widest_sub = Vec::new();      // widest single sub-decision node in this turn
    let mut subdecisions = Vec::new();    // # of sub-decision nodes a max-depth turn walks
    let mut product = Vec::new();         // naive product over workers (capped)
    // per (gear,pos) raw space width
    let mut by_space: Vec<Vec<usize>> = vec![Vec::new(); 5 * 11];

    let mut t_flat = 0u128;
    let mut t_sub = 0u128;

    for seed in 0..games {
        let mut g = Game::new(seed);
        while !g.state.over {
            g.state.current = g.state.first_player;
            for _ in 0..N_PLAYERS {
                let p = g.state.current;

                let t = Instant::now();
                let n = count_legal_moves(&g.state, p);
                t_flat += t.elapsed().as_nanos();
                flat.push(n);

                // sub-decision widths at this same node
                let t = Instant::now();
                let board: Vec<WorkerId> = g.state.on_board(p).collect();
                n_onboard.push(board.len() + 1); // +1 for "stop"
                let mut widest = 0usize;
                let mut prod: u128 = 1;
                let mut count = 0usize;
                for &w in &board {
                    if let Some((gear, pos)) = g.state.loc(w).on_board() {
                        let c = choices_for_worker(&g.state, p, gear, pos).len();
                        per_worker.push(c);
                        widest = widest.max(c);
                        prod = prod.saturating_mul(c.max(1) as u128).min(u64::MAX as u128);
                        count += 1;
                    }
                }
                t_sub += t.elapsed().as_nanos();
                if count > 0 {
                    product.push(prod.min(usize::MAX as u128) as usize);
                }

                let mut spots = 0usize;
                for gear in Gear::ALL {
                    if g.state.lowest_free(gear).is_some() { spots += 1; }
                }
                if g.state.first_player_space.is_none() { spots += 1; }
                n_spots.push(spots + 1); // +1 for "stop"
                widest = widest.max(spots + 1).max(board.len() + 1);
                widest_sub.push(widest);
                // a max-depth turn: beg + mode + (worker,choice) per worker, or (spot) per avail
                let avail = g.state.available(p).count();
                subdecisions.push(2 + 2 * board.len().max(avail));

                g.take_turn_sampled();
                g.state.current = g.state.current.next(1);
            }
            g.resolve_first_player();
            g.rotate_for_test();
        }
    }

    // raw per-space widths on a handful of sampled mid-game positions
    for seed in 0..40u64 {
        let mut g = Game::new(1000 + seed);
        for _ in 0..(6 + seed % 12) { g.play_round(); }
        if g.state.over { continue; }
        for p in PlayerId::ALL {
            for gear in Gear::ALL {
                for pos in 0..gear.size() {
                    let n = choices_at(&g.state, p, gear, Pos(pos)).len();
                    by_space[gear.idx() * 11 + pos as usize].push(n);
                }
            }
        }
    }

    println!("turns sampled: {}\n", flat.len());
    println!("FLAT vs FACTORED node width");
    line("flat legal_moves/turn", &mut flat);
    line("widest sub-decision/turn", &mut widest_sub);
    line("product over workers", &mut product);
    println!();
    println!("SUB-DECISION NODE WIDTHS");
    line("retrieve: which worker(+stop)", &mut n_onboard);
    line("retrieve: which choice", &mut per_worker);
    line("place: which spot(+stop)", &mut n_spots);
    line("sub-decisions per turn", &mut subdecisions);
    println!();
    println!("time: flat {:.2}s  all choices_for_worker {:.2}s  ratio {:.1}x",
        t_flat as f64 / 1e9, t_sub as f64 / 1e9, t_flat as f64 / t_sub.max(1) as f64);
    println!("  per turn: flat {:.3} ms   sub {:.3} ms",
        t_flat as f64 / flat.len() as f64 / 1e6, t_sub as f64 / flat.len() as f64 / 1e6);

    println!("\nRAW |choices_at(gear,pos)| on mid-game positions");
    for gear in Gear::ALL {
        for pos in 0..gear.size() {
            let v = &mut by_space[gear.idx() * 11 + pos as usize];
            if v.is_empty() { continue; }
            v.sort_unstable();
            let mx = *v.last().unwrap();
            if mx <= 1 { continue; }
            println!("  {:<13} pos {:<2} p50 {:>5}  p99 {:>7}  max {:>8}",
                gear.name(), pos, pct(v, 0.5), pct(v, 0.99), mx);
        }
    }
}

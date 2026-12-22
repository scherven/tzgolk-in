// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/subagents/agent-a143972e5db09fc5b.jsonl
// line 110, 2026-09-07T02:16:26.290Z (UTC); written by heredoc to $SP/probe/src/main.rs; version 3 of 5
// (scratchpad file, never committed)
use tzolkin::game::Game;
use tzolkin::ids::*;
use tzolkin::spaces::choices_at;
use tzolkin::moves::choices_for_worker;

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(400);
    let mut cfw = Vec::new();
    let mut cat = Vec::new();
    for seed in 0..games {
        let mut g = Game::new(seed);
        while !g.state.over {
            g.state.current = g.state.first_player;
            for _ in 0..N_PLAYERS {
                let p = g.state.current;
                let corn = g.state.players[p.idx()].corn;
                for w in g.state.on_board(p).collect::<Vec<_>>() {
                    if let Some((gear, pos)) = g.state.loc(w).on_board() {
                        cfw.push(choices_for_worker(&g.state, p, gear, pos).len());
                        for j in 0..=pos.0 {
                            let fee = pos.0 - j;
                            if fee > corn { continue; }
                            let mut probe = g.state;
                            probe.players[p.idx()].corn -= fee;
                            cat.push(choices_at(&probe, p, gear, Pos(j)).len());
                        }
                    }
                }
                g.take_turn_sampled();
                g.state.current = g.state.current.next(1);
            }
            g.resolve_first_player();
            g.rotate_for_test();
        }
    }
    for (name, v) in [("|choices_for_worker|", &cfw), ("|choices_at(j)|", &cat)] {
        println!("{name}  n={}", v.len());
        for t in [8usize, 16, 32, 64, 128, 256, 1024] {
            let n = v.iter().filter(|&&x| x > t).count();
            println!("   > {t:<5} {:>8}  ({:.3}% of nodes)", n, n as f64 * 100.0 / v.len() as f64);
        }
    }
}

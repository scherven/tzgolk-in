//! Render the TUI to an offscreen buffer and print it.
//!
//! Lets the layout be checked (and diffed in review) without a terminal.
//!
//!     cargo run --release --bin uidump -- [seed] [rounds] [cols] [rows]

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use tzolkin::eval::{self, margin, Ranking};
use tzolkin::game::Game;
use tzolkin::moves::sample_legal_move;
use tzolkin::ui::{self, App, MoveSource};

fn main() {
    let arg = |n: usize, d: u64| -> u64 {
        std::env::args().nth(n).and_then(|v| v.parse().ok()).unwrap_or(d)
    };
    let (seed, rounds, cols, rows) = (arg(1, 7), arg(2, 9), arg(3, 132) as u16, arg(4, 44) as u16);

    let mut game = Game::new(seed);
    for _ in 0..rounds {
        game.play_round();
    }

    let full = std::env::args().any(|a| a == "--full" || a == "--ranked");
    let p = game.state.current;

    let ranking = if full {
        eval::rank_all(&game.state, p, 10)
    } else {
        let mut moves = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..200 {
            if moves.len() >= 10 {
                break;
            }
            if let Some(m) = sample_legal_move(&game.state, p, &mut game.rng) {
                if seen.insert(m.clone()) {
                    let succ = eval::successor(&game.state, p, &m);
                    moves.push((m, margin(&succ, p)));
                }
            }
        }
        moves.sort_by(|a, b| b.1.total_cmp(&a.1));
        let n = moves.len();
        Ranking {
            moves,
            total: n,
            distinct: n,
            exhaustive: false,
            note: format!("{n} draws from the rollout policy"),
        }
    };

    // `--agent SPEC` plays one turn with that agent first, so the render shows
    // the search panel rather than the heuristic move list.
    let spec = std::env::args()
        .position(|a| a == "--agent")
        .and_then(|i| std::env::args().nth(i + 1));
    let mut agent_name = String::new();
    let mut last_decisions = Vec::new();
    let mut agent_ranking = None;
    let mut last_move = None;
    let mut played_by = game.state.current;

    // `--explain` (with `--agent`) renders `tui --explain`'s screen: the next
    // turn played through `explain_play`, and the account of it beside the
    // board. The one way to review that panel against a real search without a
    // terminal — the numbers in it only exist once a search has run.
    let explain_flag = std::env::args().any(|a| a == "--explain");
    let mut explain_view: Option<tzolkin::explain::ExplainView> = None;
    if let (true, Some(sp)) = (explain_flag, &spec) {
        use rand::SeedableRng;
        let agent = tzolkin::record::parse_analysis_agent(sp).expect("bad --agent");
        agent_name = agent.name();
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        let p = game.state.current;
        let before = game.state;
        let t0 = std::time::Instant::now();
        let (out, why) = agent.explain_play(&before, p, &mut rng);
        let took = t0.elapsed();
        let played = out.as_ref().map(|o| o.mv.clone());
        let decisions = out
            .as_ref()
            .map(|o| ui::decisions_from(&o.nodes))
            .unwrap_or_default();
        if let Some(o) = &out {
            last_decisions = decisions.clone();
            last_move = Some(ui::row_text(&o.mv));
            played_by = p;
            game.play(p, &o.mv);
        }
        game.state.current = game.state.current.next(1);
        let mut view = tzolkin::explain::ExplainView::new(p, agent_name.clone());
        view.turns = 1;
        view.last = Some(tzolkin::explain::Explained {
            who: p,
            day: before.day,
            before,
            played,
            took,
            why,
            decisions,
        });
        explain_view = Some(view);
    }

    if let (false, Some(sp)) = (explain_flag, &spec) {
        use rand::SeedableRng;
        let agent = tzolkin::record::parse_analysis_agent(sp).expect("bad --agent");
        agent_name = agent.name();
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        // Every turn is at the full budget now that recording no longer drags
        // playout-cap randomisation along with it, so this loop is a guard
        // against a forced turn rather than against a 1-in-4 write rate.
        //
        // The ranking is asked for whatever came back. Requiring a populated
        // decision list first meant an agent that builds no tree — `minimax`,
        // `heuristic:full` — played twelve turns and then rendered the
        // *heuristic* fallback, so the one view that would have shown its score
        // scale was the one view unreachable for it. Those scales differ (see
        // `docs/FINDINGS-tui.md` T1), which is exactly what wanted checking.
        for _ in 0..12 {
            let p = game.state.current;
            match agent.play_turn(&game.state, p, 0.0, &mut rng) {
                Some(o) => {
                    last_decisions = ui::decisions_from(&o.nodes);
                    last_move = Some(ui::row_text(&o.mv));
                    played_by = p;
                    game.play(p, &o.mv);
                    game.state.current = game.state.current.next(1);
                    // The `agent` view: the agent's own ranking of whole
                    // turns, which is the thing the panel claims to show
                    // and used to substitute a one-ply heuristic for.
                    agent_ranking = agent.ranked_moves(&game.state, game.state.current, 10);
                    if agent_ranking.is_some() {
                        break;
                    }
                }
                None => break,
            }
        }
    }

    // `--thinking SECS` renders the mid-search screen. There is no other way to
    // review it: by the time a search returns, the thing being checked is gone.
    // `--stage2` renders it as the *second* of a turn's two searches, which is
    // the interesting one — it is the state that carries a settled result and a
    // prior to measure the clock against, and the two halves lay out
    // differently.
    let stage2 = std::env::args().any(|a| a == "--stage2");
    let thinking = std::env::args()
        .position(|a| a == "--thinking")
        .map(|i| {
            let secs: f64 = std::env::args().nth(i + 1).and_then(|v| v.parse().ok()).unwrap_or(2.4);
            let colour = game.state.players[game.state.current.idx()].color;
            let short = ui::short_agent(&agent_name);
            ui::Thinking {
                what: if stage2 {
                    format!("ranking what {colour} passed over")
                } else {
                    format!("searching {colour}'s turn")
                },
                detail: if stage2 {
                    format!("{short} · one search over whole turns, for the shortlist only")
                } else {
                    format!("{short} · one search per sub-decision, then one more to rank the alternatives")
                },
                elapsed: std::time::Duration::from_secs_f64(secs),
                stage: Some((if stage2 { 2 } else { 1 }, 2)),
                known: if stage2 {
                    vec![
                        "3.1s to choose the move".into(),
                        format!(
                            "chose {}",
                            last_move.as_deref().unwrap_or("(nothing yet)")
                        ),
                    ]
                } else {
                    Vec::new()
                },
                // Only the second stage has a comparable search behind it, so
                // only the second stage gets the bar. That is the whole point of
                // being able to dump both.
                prior: stage2.then(|| std::time::Duration::from_secs_f64(3.1)),
            }
        });

    let source = match (&agent_ranking, full) {
        (Some(_), _) => MoveSource::Agent,
        (None, true) => MoveSource::Full,
        (None, false) => MoveSource::Sampled,
    };
    let ranking = agent_ranking.unwrap_or(ranking);
    // The note is where a ranking says what its numbers mean -- for MCTS, that
    // the column is a visit share and the shortlist is not the move list -- and
    // the TUI puts it in the status line, so a dump that dropped it would be
    // reviewing a different screen.
    let status = format!("seed {seed}, {rounds} rounds in · {}", ranking.note);
    let last_played = last_move
        .as_ref()
        .map(|m| format!("{} played {m}", game.state.players[played_by.idx()].color));
    let app = App {
        game,
        // One agent in every seat, so the dump renders the screen the
        // single-`--agent` viewer draws. `Seats::named` because uidump plays
        // its one turn locally and has no reason to keep the agent alive.
        seats: ui::Seats::named([agent_name.as_str(); 4]),
        thinking,
        last_decisions,
        last_played,
        ranking,
        selected: std::env::args()
            .position(|a| a == "--select")
            .and_then(|i| std::env::args().nth(i + 1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        source,
        // `--focus tikal` pins the gear the Board panel describes; with none,
        // it follows the highlighted move, as the running viewer does.
        focus: std::env::args()
            .position(|a| a == "--focus")
            .and_then(|i| std::env::args().nth(i + 1))
            .and_then(|v| {
                tzolkin::ids::Gear::ALL
                    .into_iter()
                    .find(|g| g.name().to_lowercase().starts_with(&v.to_lowercase()))
            }),
        autoplay: false,
        status,
    };

    // `--spaces` prints the label the Board panel derives for every space, with
    // what it cost to derive. The labels come out of the live generator, so
    // they are the one part of that panel a dump of a single position cannot
    // review — a wrong one looks like a plausible sentence.
    if std::env::args().any(|a| a == "--spaces") {
        let p = app.game.state.current;
        for gear in tzolkin::ids::Gear::ALL {
            for pos in 0..gear.size() {
                let t = std::time::Instant::now();
                let s = ui::space_info(&app.game.state, p, gear, tzolkin::ids::Pos(pos));
                println!("{:<13} {pos:>2}  {:>7.2}ms  {}{}", gear.name(), t.elapsed().as_secs_f64() * 1e3, if s.live { "  " } else { "· " }, s.label);
                if std::env::args().any(|a| a == "-v") {
                    for sh in ui::space_shapes(&app.game.state, p, gear, tzolkin::ids::Pos(pos)) {
                        println!("{:>28}    {sh}", "");
                    }
                }
            }
        }
        return;
    }

    let mut term = Terminal::new(TestBackend::new(cols, rows)).unwrap();
    term.draw(|f| match &explain_view {
        Some(x) => ui::draw_panes(f, &app, Some(x), Some(x)),
        None => ui::draw(f, &app),
    })
    .unwrap();

    let buf = term.backend().buffer();
    for y in 0..rows {
        let mut line = String::new();
        for x in 0..cols {
            line.push_str(buf[(x, y)].symbol());
        }
        println!("{}", line.trim_end());
    }
}

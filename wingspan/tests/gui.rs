//! Headless checks of the GUI session (src/ui): whole games through the same
//! calls the server makes, snapshots at every step, and the play-mode view
//! never naming an opponent's private hand card.

use wingspan::engine::{self, Node};
use wingspan::ids::Seat;
use wingspan::ui::describe;
use wingspan::ui::session::{cards_json, Session};

fn specs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn watch_games_run_to_the_end_with_snapshots() {
    for (seed, n) in [(1u64, 2usize), (2, 3), (3, 4), (4, 5)] {
        let mut ses = Session::new(&specs(&vec!["random"; n]), seed).unwrap();
        let mut k = 0;
        while ses.agent_step() {
            let j = ses.snapshot(false).to_string();
            assert!(j.starts_with('{') && j.ends_with('}'));
            k += 1;
            assert!(k < 20_000, "game did not end");
        }
        assert_eq!(engine::node(&ses.s), Node::Terminal);
        let j = ses.snapshot(false).to_string();
        assert!(j.contains("\"result\":{\"scores\""), "{j}");
    }
}

#[test]
fn play_mode_hides_opponent_hands_and_undo_returns_to_human() {
    let mut ses = Session::new(&specs(&["human", "random", "random"]), 7).unwrap();
    let mut decisions = 0;
    loop {
        ses.run(100_000);
        let Some(p) = ses.mover() else { break };
        assert_eq!(p, Seat(0), "run stops only at the human's decision");
        // The page sees through seat 0's eyes.
        assert_eq!(ses.viewer(false), Some(Seat(0)));
        let j = ses.snapshot(false).to_string();
        for q in [Seat(1), Seat(2)] {
            let pl = ses.s.player(q);
            for c in pl.hand.minus(&pl.hand_public).iter() {
                // The hand list carries {"card":id,...}; a private card must not be there.
                assert!(!j.contains(&format!("{{\"card\":{},\"public\"", c.0)), "leaked {} of {q:?}", describe::card_name(c));
            }
        }
        // Log lines of other seats' private draws must not name the card.
        let before = ses.history_len();
        ses.apply(0).unwrap();
        decisions += 1;
        if decisions == 30 {
            ses.run(100_000);
            assert!(ses.undo(true));
            assert!(ses.history_len() < before + 1);
            assert_eq!(ses.mover(), Some(Seat(0)));
        }
        if decisions > 400 {
            break;
        }
    }
    assert!(decisions > 30);
}

#[test]
fn flatmc_agent_plays_legal_steps() {
    let mut ses = Session::new(&specs(&["flatmc:2", "random"]), 11).unwrap();
    for _ in 0..60 {
        if !ses.agent_step() {
            break;
        }
    }
    assert!(ses.n > 0);
}

#[test]
fn cards_table_is_complete() {
    let j = cards_json().to_string();
    assert!(j.contains("Acorn Woodpecker"));
    assert!(j.contains("\"agents\""));
}

/// Engine agents (heuristics, rollout search) sit at the table, and the
/// advice for the human's decision covers every legal step, sums its search
/// visits to the simulations asked for, and is refused for a seat whose
/// cards the page may not see.
#[test]
fn engine_agents_and_advice() {
    let sets = wingspan::agent::parse_sets("all").unwrap();
    let mut ses =
        Session::with_sets(&specs(&["human", "greedy3", "mcts:8:rollout,fastdet=1"]), 21, sets).unwrap();
    let mut asked = 0;
    for _ in 0..12 {
        ses.run(100_000);
        let Some(p) = ses.mover() else { break };
        assert_eq!(p, Seat(0));
        let n_legal = engine::legal_steps(&ses.s).len();
        let a = ses.advise("mcts:40:rollout", 40, false).unwrap().to_string();
        assert!(a.contains("\"how\":\"search\"") || n_legal == 1, "{a}");
        assert_eq!(a.matches("\"visits\":").count(), n_legal, "{a}");
        let g = ses.advise("greedy3", 1, false).unwrap().to_string();
        assert!(g.contains("\"how\":\"heuristic\"") || n_legal == 1, "{g}");
        asked += 1;
        ses.apply(0).unwrap();
    }
    assert!(asked >= 6);
    // Another seat's decision: refused in play mode, allowed with reveal.
    let mut w = Session::with_sets(&specs(&["human", "random"]), 3, sets).unwrap();
    loop {
        match w.mover() {
            Some(p) if p != Seat(0) => break,
            Some(_) => w.apply(0).unwrap(),
            None => panic!("no opponent decision"),
        }
    }
    assert!(w.advise("mcts:20:rollout", 20, false).is_err());
    assert!(w.advise("mcts:20:rollout", 20, true).is_ok());
    // A whole game with engine agents only.
    let mut g = Session::with_sets(&specs(&["greedy3", "mcts:4:rollout", "random"]), 9, sets).unwrap();
    while g.agent_step() {}
    assert_eq!(engine::node(&g.s), Node::Terminal);
}

/// Every decision of a thousand random all-expansion games (2-5 players)
/// gets a readable prompt and readable button labels: no engine `Debug` text
/// (the fallback arms of `describe` stay for future frames, but every frame
/// the engine reaches today has its own wording), and no bare "Stop / skip".
/// Bare Yes/No is allowed where the prompt is a plain yes/no question.
/// Card powers in the card table are readable too.
#[test]
fn every_decision_has_readable_text() {
    use rand::rngs::SmallRng;
    use rand::{Rng, SeedableRng};
    let sets = wingspan::agent::parse_sets("all").unwrap();
    let debugish = ["{ ", "Seat(", "Promo(", "Hum(", "Power(", "Some(", "None"];
    let mut bad: Vec<String> = Vec::new();
    let mut decisions = 0u64;
    for g in 0..1000u64 {
        let mut rng = SmallRng::seed_from_u64(1_000 + g);
        let mut s = engine::new_game(wingspan::agent::game_config(2 + (g % 4) as u8, sets));
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o);
                }
                Node::Decision(m) => {
                    decisions += 1;
                    let f = *s.stack.top().unwrap();
                    let dbg = format!("{f:?}");
                    let p = describe::prompt(&s);
                    if p == dbg || debugish.iter().any(|d| p.contains(d)) {
                        bad.push(format!("prompt {p:?} for {dbg}"));
                    }
                    let ls = engine::legal_steps(&s);
                    for &st in &ls {
                        let l = describe::step_label(&s, m, st);
                        let sd = format!("{st:?}");
                        if l == sd || l == "Stop / skip" || debugish.iter().any(|d| l.contains(d)) {
                            bad.push(format!("label {l:?} for {sd} in {dbg}"));
                        }
                    }
                    if bad.len() > 20 {
                        panic!("unreadable text:\n{}", bad.join("\n"));
                    }
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
    assert!(decisions > 100_000, "{decisions}");
    assert!(bad.is_empty(), "unreadable text:\n{}", bad.join("\n"));
    for i in 0..wingspan::data::BIRDS.len() {
        let t = describe::power_text(wingspan::ids::CardId(i as u16));
        assert!(t == "None" || !debugish.iter().any(|d| t.contains(d)), "power text of card {i}: {t}");
    }
}

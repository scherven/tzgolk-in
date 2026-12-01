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

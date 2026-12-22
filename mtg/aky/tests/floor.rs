//! W5's and W6's acceptance besides the puzzles: single positions with what the
//! floor must say, and the look-ahead's numbers. `aky-play check floors` compares
//! with phase's floor.
#![recursion_limit = "1024"]

use mtg_aky::act::Act;
use mtg_aky::floor::{lookahead, Trouble};
use mtg_aky::layer::Status;
use mtg_aky::support::Position;

fn position(json: &str) -> mtg_aky::layer::Layer {
    let p: Position = serde_json::from_str(json).expect("a position");
    let mut l = p.to_aky().expect("a position");
    assert!(matches!(l.settle(1000), Status::Ask(0)));
    l
}

/// A burn spell at the last points of life wins, whatever the hidden cards.
#[test]
#[ignore = "W5"]
fn a_winning_spell_is_seen() {
    let l = position(r#"{"name": "shock", "sides": [{"hand": ["Shock"], "battlefield": ["Mountain"]}, {"life": 2, "battlefield": ["Forest"]}]}"#);
    let world = l.deal(0, 1).expect("a world");
    let o = world.options().into_iter().find(|o| matches!(o.act, Act::Cast(_))).expect("castable");
    let mut trouble = Trouble::default();
    let out = lookahead::explore(&world, 0, &o.mv, o.act.subject(), &mut trouble).expect("an outcome");
    assert!(out.wins && out.complete && !out.nothing);
    assert_eq!(trouble, Trouble::default());
}

/// `value`: 2+2 for the Bear, 1 a land, half a point a life point.
#[test]
#[ignore = "W5"]
fn the_board_is_counted_as_on_phase() {
    let l = position(r#"{"name": "count", "sides": [{"battlefield": ["Forest", "Runeclaw Bear"]}, {"life": 10, "battlefield": ["Forest", "Forest"]}]}"#);
    assert_eq!(lookahead::value(&l, 0), 4.0 + 1.0 - 2.0 + 10.0 - 5.0);
}

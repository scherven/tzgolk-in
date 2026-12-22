//! W3's acceptance: which questions come, and with which options. Positions are
//! made with `eng::start_from` through `support::Position`; no phase needed.
#![recursion_limit = "1024"]

use mtg_aky::act::Act;
use mtg_aky::layer::{Layer, Status};
use mtg_aky::support::{Do, Position};
use mtg_aky::waiting::Waiting;
use mtg_room::puzzle::{Card, Side};

fn side(hand: &[&str], battlefield: &[&str]) -> Side {
    let own = |c: &[&str]| c.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    Side { hand: own(hand), battlefield: own(battlefield).into_iter().map(Card::Name).collect(), ..Side::default() }
}

fn at(me: Side, opp: Side, moves: Vec<Do>) -> Layer {
    let p = Position { name: "test".into(), sides: [me, opp], turn: 5, theirs: false, moves };
    let mut l = p.to_aky().expect("a position");
    assert!(matches!(l.settle(1000), Status::Ask(_)));
    l
}

/// Shock can't be taken back, and every target is there: both creatures by
/// number, then the players.
#[test]
#[ignore = "W3"]
fn targets_are_sorted_and_there_is_no_way_back() {
    let l = at(side(&["Shock"], &["Mountain", "Llanowar Elves"]), side(&[], &["Runeclaw Bear"]), vec![Do::Cast("Shock".into())]);
    assert_eq!(l.waiting(), Waiting::TargetSelection);
    let acts: Vec<Act> = l.options().into_iter().map(|o| o.act).collect();
    assert_eq!(acts.len(), 4);
    assert!(acts.windows(2).all(|w| w[0] < w[1]) && !acts.contains(&Act::Cancel));
}

/// No question between an empty attack and the second main phase.
#[test]
#[ignore = "W3"]
fn an_empty_attack_asks_nothing_more() {
    let mut l = at(side(&["Shock"], &["Mountain", "Llanowar Elves"]), side(&[], &["Forest"]), vec![Do::PassTo("DeclareAttackers".into())]);
    assert_eq!(l.waiting(), Waiting::DeclareAttackers);
    assert!(l.options().is_empty());
    l.declare(&[], &[]).expect("nobody attacks");
    l.settle(1000);
    assert_ne!(mtg_aky::eng::shown(&l.engine).step, antikythera_core::turn::Step::DeclareAttackers);
}

// W3 adds: one option per ability however many cards could pay, then PayCost;
// discard two one at a time; surveil 2 with four options, the cards kept; two and
// three triggers; a search with "decline" and without; ward; kicker; X; a modal
// spell choosing two; a creature that must attack left at home; two blockers for a
// menace attacker; the draw step of turn 1; and that every question kind of
// 1,000 random games is known (`Counts::unknown` empty).

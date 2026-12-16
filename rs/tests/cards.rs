//! What the cards say they do, against what they do.
//!
//! A building's description is *derived* — `ui::building_text` reads the same
//! `Payoff` value that `options::expand_payoff` turns into the choices you are
//! offered — so there is nothing here for it to drift from, and the tests below
//! only check that every card has something to say.
//!
//! A monument's is not. Its scoring is a closure and its description is prose
//! beside it, which is a second statement of a rule and exactly the kind of
//! thing that rots: the game never shows a monument's effect in play, so a
//! wrong line here would be believed for the whole game and contradicted only
//! by the final score. Every rate quoted in a `MonumentDef::what` is therefore
//! a rate this file moves the state by and checks.

use tzolkin::data::buildings::{self, def as bdef};
use tzolkin::data::monuments::{self, def as mdef};
use tzolkin::data::temples::TEMPLES;
use tzolkin::game::Game;
use tzolkin::ids::*;
use tzolkin::state::GameState;

const P: PlayerId = PlayerId(0);

fn base() -> GameState {
    Game::new(1).state
}

fn score(m: u8, g: &GameState) -> i32 {
    (mdef(MonumentId(m)).score)(g, P)
}

/// A building of a given colour, for the monuments that count them.
fn a_building(c: Color) -> BuildingId {
    (1..=buildings::N_BUILDINGS as u8)
        .map(BuildingId)
        .find(|&id| bdef(id).color == c)
        .unwrap_or_else(|| panic!("no {c:?} building"))
}

// ---- every card has something to say -----------------------------------

#[test]
fn every_building_describes_its_payoff() {
    for i in 1..=buildings::N_BUILDINGS as u8 {
        let text = tzolkin::ui::building_text(BuildingId(i));
        assert!(!text.trim().is_empty(), "building #{i} describes nothing");
        // The log's shorthand must not leak into a card: `B+1` is right in a
        // move list forty rows long and wrong on a card being read once.
        assert!(
            !text.contains("+1pt") && !text.contains("+1W"),
            "building #{i} is printing the move-list shorthand: {text:?}"
        );
    }
}

#[test]
fn every_monument_describes_its_scoring() {
    for i in 1..=monuments::N_MONUMENTS as u8 {
        let text = tzolkin::ui::monument_text(MonumentId(i));
        assert!(!text.trim().is_empty(), "monument #{i} describes nothing");
    }
}

#[test]
fn every_cost_prints_as_the_letters_on_the_card() {
    assert_eq!(tzolkin::ui::cost_letters(bundle(2, 1, 0, 0)), "WWS");
    assert_eq!(tzolkin::ui::cost_letters(bundle(0, 0, 4, 1)), "GGGG!");
    assert_eq!(tzolkin::ui::cost_letters(EMPTY), "free");
}

// ---- the numbers the monument text quotes ------------------------------

#[test]
fn m1_pays_three_a_step_on_the_best_temple() {
    let mut g = base();
    assert_eq!(score(1, &g), 0, "nobody has left the starting space");
    g.temple_step(P, Temple::Brown, 1);
    assert_eq!(score(1, &g), 3);
    g.temple_step(P, Temple::Brown, 1);
    assert_eq!(score(1, &g), 6);
    // "on your best temple" — a second, lower track adds nothing.
    g.temple_step(P, Temple::Yellow, 1);
    assert_eq!(score(1, &g), 6);
}

#[test]
fn m2_m4_m5_pay_four_a_card_of_their_colour_and_count_themselves() {
    for (m, c) in [(2u8, Color::Green), (4, Color::Red), (5, Color::Blue)] {
        assert_eq!(mdef(MonumentId(m)).color, c, "monument #{m} is not {c:?}");
        let mut g = base();
        assert_eq!(score(m, &g), 0);
        g.players[P.idx()].push_building(a_building(c));
        assert_eq!(score(m, &g), 4, "monument #{m}: one {c:?} building");
        // The card counts itself, which is the clause the text spells out.
        g.players[P.idx()].push_monument(MonumentId(m));
        assert_eq!(score(m, &g), 8, "monument #{m} did not count itself");
        // A card of another colour is worth nothing to it.
        let other = Color::ALL.into_iter().find(|&x| x != c).unwrap();
        g.players[P.idx()].push_building(a_building(other));
        assert_eq!(score(m, &g), 8, "monument #{m} counted a {other:?} card");
    }
}

#[test]
fn m3_pays_the_points_printed_on_all_three_steps() {
    let mut g = base();
    g.temple_step(P, Temple::Brown, 1);
    g.temple_step(P, Temple::Green, 2);
    let expect: i32 = Temple::ALL
        .iter()
        .map(|&t| TEMPLES[t.idx()].points[g.temple_pos(P, t) as usize] as i32)
        .sum();
    assert_eq!(score(3, &g), expect);
}

#[test]
fn m6_pays_six_twelve_eighteen_for_four_five_six_workers() {
    let mut g = base();
    assert_eq!(g.n_unlocked(P), 3, "a game starts with three workers");
    assert_eq!(score(6, &g), 0, "nothing below four");
    for expect in [6, 12, 18] {
        g.unlock_worker(P);
        assert_eq!(score(6, &g), expect, "at {} workers", g.n_unlocked(P));
    }
}

#[test]
fn m7_and_m8_pay_four_a_palenque_tile() {
    let mut g = base();
    g.players[P.idx()].corn_tiles = 3;
    g.players[P.idx()].wood_tiles = 2;
    assert_eq!(score(7, &g), 12, "corn tiles");
    assert_eq!(score(8, &g), 8, "wood tiles");
}

#[test]
fn m9_pays_two_a_card_of_any_kind() {
    let mut g = base();
    g.players[P.idx()].push_building(a_building(Color::Red));
    g.players[P.idx()].push_building(a_building(Color::Blue));
    assert_eq!(score(9, &g), 4);
    g.players[P.idx()].push_monument(MonumentId(9));
    assert_eq!(score(9, &g), 6, "it counts itself");
}

#[test]
fn m10_pays_four_a_monument_whoever_owns_it() {
    let mut g = base();
    g.players[P.idx()].push_monument(MonumentId(10));
    assert_eq!(score(10, &g), 4);
    // Somebody else's, which is the clause worth checking.
    g.players[2].push_monument(MonumentId(1));
    assert_eq!(score(10, &g), 8);
}

#[test]
fn m11_pays_nine_twenty_thirtythree_for_maxed_tracks() {
    let mut g = base();
    for (n, expect) in [(0usize, 0), (1, 9), (2, 20), (3, 33), (4, 33)] {
        for s in Science::ALL.iter().take(n) {
            g.research[P.idx()][s.idx()] = 3;
        }
        assert_eq!(score(11, &g), expect, "{n} tracks at level 3");
    }
}

#[test]
fn m12_pays_three_a_research_level() {
    let mut g = base();
    g.research[P.idx()] = [0; 4];
    assert_eq!(score(12, &g), 0);
    g.research[P.idx()][Science::Agriculture.idx()] = 2;
    g.research[P.idx()][Science::Theology.idx()] = 1;
    assert_eq!(score(12, &g), 9);
}

#[test]
fn m13_pays_three_a_filled_chichen_space_by_anyone() {
    let mut g = base();
    g.chichen_filled = 0;
    assert_eq!(score(13, &g), 0);
    g.chichen_filled = 0b101;
    assert_eq!(score(13, &g), 6);
}

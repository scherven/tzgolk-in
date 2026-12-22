//! Which cards the engine lacks among those the tests and puzzles use.

use std::collections::BTreeSet;

use mtg_room::puzzle::{deck, load_puzzles, Side};

fn missing(sides: &[&Side]) -> BTreeSet<String> {
    static POOL: std::sync::OnceLock<antikythera_core::card::CardPool> = std::sync::OnceLock::new();
    let pool = POOL.get_or_init(antikythera_dsl::builtin_pool);
    sides.iter().flat_map(|s| deck(s)).filter(|n| pool.lookup(n).is_none()).collect()
}

#[test]
fn the_engine_has_every_card_of_the_positions() {
    for p in mtg_aky::support::positions() {
        assert_eq!(missing(&[&p.sides[0], &p.sides[1]]), BTreeSet::new(), "{}", p.name);
    }
}

/// Puzzles that can't be played for want of a card. Take a line out when the
/// engine gets the card (rules team), and the puzzle out of `NOT_HERE` in `puzzles.rs`.
const CANT_PLAY: [&str; 2] = ["floor F20-tutor-to-top: {\"Cruel Tutor\"}", "floor F23-skip-combat: {\"Empty City Ruse\"}"];

#[test]
fn the_engine_has_the_cards_of_the_puzzles_but_two() {
    let mut gone = Vec::new();
    for file in ["floor", "flash", "easy", "medium", "hard", "open"] {
        let path = format!("{}/../puzzles/{file}.json", env!("CARGO_MANIFEST_DIR"));
        for p in load_puzzles(&path).expect("puzzles") {
            let m = missing(&[&p.me, &p.opp]);
            if !m.is_empty() {
                gone.push(format!("{file} {}: {m:?}", p.name));
            }
        }
    }
    assert_eq!(gone, CANT_PLAY);
}

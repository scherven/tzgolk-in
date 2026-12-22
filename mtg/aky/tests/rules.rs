//! W6's acceptance for `floor/rules.rs`: on phase's own games our rules, reading a
//! view and asking phase's look-aheads, give phase's verdict, reason by reason. The
//! large run is `aky-play check rules --games N`.
#![recursion_limit = "1024"]

use mtg_aky::check::EXPECTED;
use mtg_aky::floor::against::many;

/// Needs MTG_FORMAT=set:FDN, MTG_HUMAN_DECKS, MTG_DECK_MODEL and the card data. With
/// MTG_RULES_GAMES=N another number of games.
#[test]
#[ignore = "needs the card data; some minutes"]
fn the_rules_say_what_phases_floor_says() {
    let games = std::env::var("MTG_RULES_GAMES").map_or(30, |n| n.parse().expect("a number"));
    let t = many(games, 1, 3);
    println!("{}", serde_json::to_string_pretty(&t).expect("JSON"));
    assert_eq!(t.differ, 0, "{}", t.differences.join("\n"));
    assert!(t.no_view.keys().all(|k| EXPECTED.iter().any(|e| e.0 == k)), "{:?}", t.no_view);
    // It has looked at what matters.
    for kind in ["Priority", "step", "TargetSelection", "TriggerTargetSelection", "MulliganDecision"] {
        assert!(t.judged.get(kind).is_some_and(|k| k.1 > 0), "the floor never spoke at {kind}: {:?}", t.judged);
    }
}

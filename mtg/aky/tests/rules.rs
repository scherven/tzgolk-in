//! W6's acceptance for `floor/rules.rs`: on phase's own games our rules, reading a
//! view and asking phase's look-aheads, give phase's verdict, reason by reason. The
//! large run is `aky-play check rules --games N`.
#![recursion_limit = "1024"]

use mtg_aky::check::EXPECTED;
use mtg_aky::floor::against::{many, rules_damaged};
use mtg_aky::view::{Step, Types, View, Zone};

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

/// The comparison notices a view that is a little wrong: each of these is seen within a
/// few games.
#[test]
#[ignore = "needs the card data"]
fn a_view_that_is_wrong_is_noticed() {
    let damages: [(&str, fn(&mut View)); 8] = [
        ("no lands in hand", |v| v.objs.iter_mut().filter(|o| o.zone == Zone::Hand).for_each(|o| o.types.0 &= !Types::LAND)),
        ("bigger creatures", |v| v.objs.iter_mut().filter(|o| o.is_creature() && o.on_battlefield() && o.owner == 0).for_each(|o| o.power += 1)),
        ("no damage", |v| v.objs.iter_mut().for_each(|o| o.damage = 0)),
        ("the opponent has no hand", |v| v.players[1 - v.me as usize].hand = 0),
        ("no abilities", |v| v.objs.iter_mut().for_each(|o| o.activates = false)),
        ("no rules on permanents", |v| v.objs.iter_mut().for_each(|o| o.rule = false)),
        ("no upkeep", |v| if v.step == Step::Upkeep { v.step = Step::PreCombatMain }),
        ("an empty stack", |v| v.stack.clear()),
    ];
    std::thread::Builder::new().stack_size(256 << 20).spawn(move || {
        for (what, damage) in damages {
            let seen = (1..=12).any(|deal| rules_damaged(deal, ["floor", "floor_random"], damage).differ > 0);
            assert!(seen, "{what}: not noticed in 12 games");
        }
    }).expect("a thread").join().expect("all noticed");
}

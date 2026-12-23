//! W6's acceptance for `floor/rules.rs`: on phase's own games our rules, reading a
//! view and asking phase's look-aheads, give phase's verdict, reason by reason. The
//! large run is `aky-play check rules --games N`.
#![recursion_limit = "1024"]

use mtg_aky::check::EXPECTED;
use mtg_aky::floor::against::{many, many_pressed, pressed, rules_damaged};
use mtg_aky::view::{Keys, Step, Types, View, Zone};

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

/// The same on crowded boards with little life left, where the rare rules speak: a
/// win or a loss at once, a sure loss, a planeswalker attacked.
#[test]
#[ignore = "needs the card data; some minutes"]
fn the_rules_say_what_phases_floor_says_when_little_is_left() {
    let t = many_pressed(100, 100_001, 3);
    println!("{}", serde_json::to_string_pretty(&t).expect("JSON"));
    assert_eq!(t.differ, 0, "{}", t.differences.join("\n"));
    assert!(t.no_view.keys().all(|k| EXPECTED.iter().any(|e| e.0 == k)), "{:?}", t.no_view);
    for reason in ["leans wins_now", "leans lethal_attack", "leans survive", "leans swing_back", "struck survive", "struck does_nothing", "struck loses_now"] {
        assert!(t.reasons.contains_key(reason), "the floor never said {reason}: {:?}", t.reasons);
    }
    assert!(t.ends.keys().all(|k| ["enough", "game_over", "nothing_to_choose"].contains(&k.as_str())), "{:?}", t.ends);
}

/// The comparison notices a view that is a little wrong: each of these is seen on a few
/// hundred boards, or within a few games.
#[test]
#[ignore = "needs the card data"]
fn a_view_that_is_wrong_is_noticed() {
    let damages: [(&str, fn(&mut View)); 17] = [
        ("no lands in hand", |v| v.objs.iter_mut().filter(|o| o.zone == Zone::Hand).for_each(|o| o.types.0 &= !Types::LAND)),
        ("bigger creatures", |v| v.objs.iter_mut().filter(|o| o.is_creature() && o.on_battlefield() && o.owner == 0).for_each(|o| o.power += 1)),
        ("no damage", |v| v.objs.iter_mut().for_each(|o| o.damage = 0)),
        ("the opponent has no hand", |v| v.players[1 - v.me as usize].hand = 0),
        ("no abilities", |v| v.objs.iter_mut().for_each(|o| o.activates = false)),
        ("no rules on permanents", |v| v.objs.iter_mut().for_each(|o| o.rule = false)),
        ("no upkeep", |v| if v.step == Step::Upkeep { v.step = Step::PreCombatMain }),
        ("an empty stack", |v| v.stack.clear()),
        ("one life more", |v| v.players[v.me as usize].life += 1),
        ("one life more for the opponent", |v| v.players[1 - v.me as usize].life += 1),
        ("nothing tapped", |v| v.objs.iter_mut().for_each(|o| o.tapped = false)),
        ("no vigilance", |v| v.objs.iter_mut().for_each(|o| o.keys.0 &= !Keys::VIGILANCE)),
        ("no menace", |v| v.objs.iter_mut().for_each(|o| o.keys.0 &= !Keys::MENACE)),
        ("no lifelink", |v| v.objs.iter_mut().for_each(|o| o.keys.0 &= !Keys::LIFELINK)),
        ("no trample", |v| v.objs.iter_mut().for_each(|o| o.keys.0 &= !Keys::TRAMPLE)),
        ("no trigger in a fight", |v| v.objs.iter_mut().for_each(|o| o.fight_trigger = false)),
        ("nobody attacks", |v| v.combat = None),
    ];
    std::thread::Builder::new().stack_size(256 << 20).spawn(move || {
        let seen = |damage| (1..=300).find(|&seed| pressed(seed, damage).differ > 0).or_else(|| (1..=12).find(|&deal| rules_damaged(deal, ["floor", "floor_random"], damage).differ > 0));
        let mut missed = Vec::new();
        for (what, damage) in damages {
            let at = seen(damage);
            println!("{what}: noticed at {at:?}");
            missed.extend(at.is_none().then_some(what));
        }
        assert!(missed.is_empty(), "not noticed: {missed:?}");
    }).expect("a thread").join().expect("all noticed");
}

//! A ban or a forced play is right whatever happens (the user's rule); everything else
//! is advice. Here the positions in which it wasn't, then games and boards on which every
//! one is played out (`floor/truth.rs`; many more: `aky-play check truth`).
#![recursion_limit = "1024"]

use mtg_ai::floor::{Verdict, Why};
use mtg_aky::floor::spent;
use mtg_aky::floor::truth::{boards, examine, game, Tally};
use mtg_aky::floor::Trouble;
use mtg_aky::game::AkyGame;
use mtg_aky::support::Position;
use mtg_aky::words;
use rand08::rngs::SmallRng;
use rand08::SeedableRng as _;
use selfplay::game::Game as _;

/// The verdict of the seat asked at a position, by the options' names: (forced, struck,
/// advised against). What is certain in it is played out.
#[allow(clippy::type_complexity)]
fn said(json: &str) -> (Option<(String, Why)>, Vec<(String, Why)>, Vec<(String, Why)>) {
    let p: Position = serde_json::from_str(json).unwrap_or_else(|e| panic!("{e}: {json}"));
    let mut g = AkyGame::from_layer(p.to_aky(None).expect("a position"), [&p.names(0), &p.names(1)], 1);
    (0..2).for_each(|s| g.set_mode(s, mtg_ai::combat::STEPS));
    assert!(g.to_move().is_some());
    let mut trouble = Trouble::default();
    let v: Verdict = g.verdict_noting(&mut trouble);
    assert_eq!(trouble, Trouble::default());
    let mut tally = Tally::default();
    examine(&g, &v, json, &mut SmallRng::seed_from_u64(1), &mut tally);
    assert_eq!(tally.false_ones(), 0, "{:?}", tally.words);
    let name = |x: &(usize, Why)| (words::option(g.decision(), x.0), x.1);
    (v.forced.as_ref().map(name), v.struck.iter().map(name).collect(), v.leans.iter().map(name).collect())
}

fn attack(mine: &str, theirs: &str, life: u32) -> Option<Why> {
    said(&format!(r#"{{"name": "attack", "sides": [{{"battlefield": [{mine}]}}, {{"life": {life}, "battlefield": ["Forest", {theirs}]}}], "moves": [{{"pass_to": "DeclareAttackers"}}]}}"#)).0.map(|f| f.1)
}

/// Two blockers take more of a creature with trample than one, and one that strikes
/// first may kill it before it deals damage at all.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn an_attack_is_forced_only_if_no_block_stops_it() {
    // Craw Wurm 6/4; Garruk's Companion 3/2 trample; Runeclaw Bear 2/2.
    assert_eq!(attack(r#""Craw Wurm""#, r#""Forest""#, 6), Some(Why::Lethal));
    assert_eq!(attack(r#""Craw Wurm""#, r#""Runeclaw Bear""#, 6), None);
    // One Bear leaves 1 of the Companion's 3, two leave nothing.
    assert_eq!(attack(r#""Garruk's Companion""#, r#""Runeclaw Bear""#, 1), Some(Why::Lethal));
    assert_eq!(attack(r#""Garruk's Companion""#, r#""Runeclaw Bear", "Runeclaw Bear""#, 1), None);
    // Tapped they block nothing.
    assert_eq!(attack(r#""Garruk's Companion""#, r#"{"name": "Runeclaw Bear", "tapped": true}, {"name": "Runeclaw Bear", "tapped": true}"#, 3), Some(Why::Lethal));
    // Elvish Archers 2/1 strike first and kill it.
    assert_eq!(attack(r#""Garruk's Companion""#, r#""Elvish Archers""#, 1), None);
    // Stampeding Rhino 4/4 trample: two Archers kill it together before it strikes, two Mystics
    // take 2.
    assert_eq!(attack(r#""Stampeding Rhino""#, r#""Elvish Mystic", "Elvish Mystic""#, 2), Some(Why::Lethal));
    assert_eq!(attack(r#""Stampeding Rhino""#, r#""Elvish Archers", "Elvish Archers""#, 2), None);
    // The Rebel has to attack, so nobody is asked about it: a Skirge that blocks it gains the 1
    // life that is missing.
    assert_eq!(attack(r#""Talas Warrior", "Frontline Rebel""#, r#""Runeclaw Bear""#, 2), Some(Why::Lethal));
    assert_eq!(attack(r#""Talas Warrior", "Frontline Rebel""#, r#""Vault Skirge""#, 2), None);
    // The Bear that is asked about later may attack as well, and give the Skirge its life point.
    assert_eq!(attack(r#""Talas Warrior", "Runeclaw Bear""#, r#""Runeclaw Bear""#, 2), Some(Why::Lethal));
    assert_eq!(attack(r#""Talas Warrior", "Runeclaw Bear""#, r#""Vault Skirge""#, 2), None);
    // A second attacker nobody is left to block.
    assert_eq!(attack(r#""Garruk's Companion", "Craw Wurm", "Craw Wurm""#, r#""Runeclaw Bear""#, 6), Some(Why::Lethal));
}

/// A Fog that has resolved lies on no battlefield, and no view shows it.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn an_attack_into_a_fog_is_no_sure_win() {
    let with = |hand: &str, moves: &str| {
        said(&format!(r#"{{"name": "fog", "sides": [{{"battlefield": ["Craw Wurm"]}}, {{"life": 6, "battlefield": ["Forest", "Plains"], "hand": [{hand}]}}], "moves": [{moves}{{"pass_to": "DeclareAttackers"}}]}}"#))
    };
    assert_eq!(with("", "").0.map(|f| f.1), Some(Why::Lethal));
    // "You can't lose the game this turn" is a rule for a player, no replacement.
    for card in ["Fog", "Angel's Grace"] {
        let (forced, _, advised) = with(&format!("\"{card}\""), &format!(r#"{{"pass_to": "BeginCombat"}}, {{"cast": "{card}"}}, "resolve", "#));
        assert_eq!((forced, advised.iter().map(|a| a.1).collect::<Vec<_>>()), (None, vec![Why::Lethal]), "{card}");
    }
}

/// The numbers say that nothing helps against 6 damage of double strike and trample; but one
/// that strikes first kills it after the first 0.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn a_block_that_saves_me_is_not_banned() {
    let block = |mine: &str, theirs: &str, life: u32| {
        let (forced, struck, _) = said(&format!(r#"{{"name": "block", "theirs": true, "sides": [{{"life": {life}, "battlefield": ["Forest", "{mine}"]}}, {{"battlefield": ["{theirs}"]}}], "moves": [{{"pass_to": "DeclareAttackers"}}, {{"attack": ["{theirs}"]}}]}}"#));
        assert_eq!(forced, None);
        struck.iter().map(|s| (s.0.contains(" blocks "), s.1)).collect::<Vec<_>>()
    };
    // The Basher is 3/2, the Spider 2/5 with first strike.
    assert_eq!(block("Ancient Spider", "Bolrac-Clan Basher", 3), [(false, Why::Survive)]);
    // The ban that is true stays: 6 of the Wurm without a block.
    assert_eq!(block("Runeclaw Bear", "Craw Wurm", 6), [(false, Why::Survive)]);
}

/// Whether to leave an Equipment where it is or to give it to a creature that is tapped is
/// for the seat to say.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn a_choice_that_does_nothing_is_advised_against() {
    let p = r#"{"name": "equip", "sides": [{"battlefield": ["Forest", "Runeclaw Bear", "Short Bow", {"name": "Craw Wurm", "tapped": true}]}, {"battlefield": ["Forest"]}],
        "more": [{"attached": [["Short Bow", "Runeclaw Bear"]]}, {}], "moves": [{"activate": "Short Bow"}]}"#;
    let (forced, struck, advised) = said(p);
    assert_eq!((forced, struck, advised), (None, vec![], vec![("ChooseTarget: Runeclaw Bear".to_string(), Why::Nothing)]));
}

/// What does nothing but give up a permanent is of use where a card asks whether one has
/// left; and a land or a mana creature of theirs that is tapped is out of the game for a turn.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn what_happens_on_the_way_may_be_of_use() {
    let amulet = |hand: &str| said(&format!(r#"{{"name": "amulet", "sides": [{{"battlefield": ["Forest", "Forest", "Forest", "Forest", "Ravenous Amulet"], "hand": [{hand}]}}, {{"battlefield": ["Forest"]}}]}}"#));
    let of = |l: &[(String, Why)]| l.iter().filter(|x| x.0.contains("Ravenous Amulet")).map(|x| x.1).collect::<Vec<_>>();
    let (_, struck, advised) = amulet("");
    assert_eq!((of(&struck), of(&advised)), (vec![Why::Nothing], vec![]));
    // "If a permanent you controlled left the battlefield this turn, ..."
    let (_, struck, advised) = amulet(r#""Airdrop Aeronauts""#);
    assert_eq!((of(&struck), of(&advised)), (vec![], vec![Why::Nothing]));
    // Untapping a land of mine is mana, and so is what a ritual makes.
    for (on, hand, banned) in [
        (r#"{"name": "Forest", "tapped": true}, "Voyaging Satyr""#, "", false),
        (r#""Forest", "Voyaging Satyr""#, "", true),
        (r#""Swamp""#, r#""Dark Ritual""#, false),
        // "Flip a coin. If you win the flip, create a Wirefly": it may.
        (r#""Forest", "Forest", "Forest", "Wirefly Hive""#, "", false),
    ] {
        let (_, struck, _) = said(&format!(r#"{{"name": "mana", "sides": [{{"battlefield": [{on}], "hand": [{hand}]}}, {{"battlefield": ["Runeclaw Bear"]}}]}}"#));
        assert_eq!(struck.iter().any(|s| s.1 == Why::Nothing), banned, "{on} {hand}: {struck:?}");
    }
    for theirs in ["Forest", "Llanowar Elves"] {
        let (_, struck, _) = said(&format!(r#"{{"name": "icy", "sides": [{{"battlefield": [{{"name": "Forest", "tapped": true}}, "Forest", "Icy Manipulator"]}}, {{"battlefield": ["{theirs}"]}}]}}"#));
        assert_eq!(struck, vec![], "{theirs}");
    }
}

/// Games and boards, every ban and forced play played out. Enough of each, or nothing is shown.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn what_is_certain_is_so() {
    let mut all = Tally::default();
    (0..12).for_each(|k| all.add(game(k)));
    for (kind, n) in [("bare", 300), ("crowded", 60)] {
        (0..n).filter_map(|k| boards(kind, k).ok()).for_each(|t| all.add(t));
    }
    assert_eq!((all.false_ones(), &all.trouble), (0, &Default::default()), "{:#?}", all.words);
    for (what, least) in [("forced lethal_attack", 50), ("struck survive", 20), ("struck does_nothing", 5)] {
        assert!(all.tried.get(what).is_some_and(|x| x.0 >= least), "{what}: {:?}", all.tried);
    }
}

/// Which cards ask what happened this turn, read off the compiled rules, conditions and all.
#[test]
#[ignore = "needs the card data"]
fn cards_that_ask_for_the_turn_are_known() {
    let c = mtg_aky::cards::cards();
    let (mut asking, mut unread) = (0, Vec::new());
    for r in (0..c.cards.len()).map(|k| antikythera_core::card::CardRef(k as u32)) {
        let d = c.pool.get(r);
        let words = spent::asks_of_the_past(&d.oracle_text);
        asking += usize::from(words > 0);
        if words > spent::compiled(r).count_ones() as usize {
            assert_eq!(spent::asks_for(r) & spent::EVENTS, spent::EVENTS, "{}", d.name);
            unread.push(format!("{} {:x}: {}", d.name, spent::compiled(r), d.oracle_text.replace('\n', " / ")));
        }
    }
    // Those count as asking for everything (`asks_for`), so most should be read: no surprise
    // when the engine writes a condition in another place.
    println!("{asking} of {} cards ask of the past, {} not found in the compiled rules\n{}", c.cards.len(), unread.len(), unread.join("\n"));
    assert!(unread.len() < asking * 9 / 20, "{} of {asking}", unread.len());
    let asks = |n: &str| spent::asks_for(c.named(n).expect(n));
    assert_eq!((asks("Airdrop Aeronauts") & spent::EVENTS).count_ones(), 1);
    assert_eq!(asks("Runeclaw Bear"), 0);
}

/// A win or an attack that nobody can answer is forced only where nobody can: not by a card
/// on top of the library that may be cast from there, nor by one that lies face down.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn whoever_can_answer_isnt_beaten_for_certain() {
    let shock = |theirs: &str, library: &str| {
        said(&format!(r#"{{"name": "shock", "sides": [{{"battlefield": ["Mountain"], "hand": ["Shock"]}}, {{"life": 2, "battlefield": ["Island", "Island", "Island", {theirs}], "library": [{library}]}}]}}"#)).0.map(|f| f.1)
    };
    assert_eq!(shock(r#""Runeclaw Bear""#, r#""Island""#), Some(Why::Wins));
    for theirs in ["Precognition Field", "Future Sight"] {
        assert_eq!(shock(&format!("\"{theirs}\""), r#""Counterspell", "Counterspell""#), None, "{theirs}");
    }
}

/// "Target player loses 3 life unless they sacrifice a nonland permanent or discard a card":
/// who has one may give it.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn what_they_may_pay_for_is_no_sure_win() {
    let lantern = |theirs: &str| {
        said(&format!(r#"{{"name": "lantern", "sides": [{{"battlefield": ["Tergrid's Lantern"]}}, {{"life": 2, "battlefield": ["Forest"{theirs}]}}]}}"#)).0.map(|f| f.1)
    };
    assert_eq!(lantern(""), Some(Why::Wins));
    assert_eq!(lantern(r#", "Runeclaw Bear""#), None);
    assert_eq!(lantern(r#", "Runeclaw Bear", "Craw Wurm""#), None);
}

/// The Lantern on myself "wins" as long as it can be untapped in response and used on them:
/// played by force, that would go on until there is no mana left. The one that ends it is played.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn of_two_wins_the_shorter_is_played() {
    let swamps = vec!["\"Swamp\""; 8].join(", ");
    let (forced, ..) = said(&format!(r#"{{"name": "lantern", "sides": [{{"life": 3, "battlefield": ["Tergrid's Lantern", {swamps}]}}, {{"life": 2, "battlefield": ["Forest"]}}], "moves": [{{"activate": "Tergrid's Lantern"}}]}}"#));
    assert_eq!(forced, Some(("ChooseTarget: Player=1".to_string(), Why::Wins)));
}

/// What the look-ahead takes for a cost, one by one: mana, lands turned, a coin, events; and
/// whom each is of use to, whether the card that asks is in play, in hand or still in the deck.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn what_is_left_behind_is_told() {
    use antikythera_core::state::GameState;
    use rand_chacha::rand_core::SeedableRng as _;
    let read = |hand: &str, library: &str| {
        let p: Position = serde_json::from_str(&format!(r#"{{"name": "left", "sides": [{{"battlefield": [{{"name": "Forest", "tapped": true}}, "Swamp"], "hand": [{hand}], "library": [{library}]}}, {{"battlefield": [{{"name": "Island", "tapped": true}}, "Plains"]}}]}}"#)).expect("JSON");
        p
    };
    let l = read("", "").to_aky(None).expect("a position");
    let was = l.engine.state();
    let after = |change: &dyn Fn(&mut GameState)| {
        let mut now = was.clone();
        change(&mut now);
        spent::traces(was, &now, 0)
    };
    let turn = |k: usize| after(&|s| { let id = s.battlefield[k]; let o = s.objects.get_mut(id).expect("a land"); o.tapped = !o.tapped });
    assert_eq!(after(&|_| ()), 0);
    // My tapped Forest is untapped, my Swamp tapped (a cost); theirs either way.
    assert_eq!([0, 1, 2, 3].map(turn), [spent::MANA_MOVED, 0, spent::MANA_MOVED, spent::MANA_MOVED]);
    assert_eq!(after(&|s| s.players[0].mana_pool.colorless += 1), spent::MANA_MOVED);
    assert_eq!(after(&|s| s.players[1].mana_pool.colorless += 1), 0);
    assert_eq!(after(&|s| s.mana_spent_this_turn[0] += 1), spent::MANA);
    assert_eq!(after(&|s| s.rng = rand_chacha::ChaCha8Rng::seed_from_u64(97)), spent::CHANCE);

    let of_use = |hand: &str, library: &str, spends: bool, left: spent::Traces| {
        let p = read(&format!("{hand}, \"Swamp\""), library);
        let mut g = AkyGame::from_layer(p.to_aky(None).expect("a position"), [&p.names(0), &p.names(1)], 1);
        assert_eq!(g.to_move(), Some(0));
        spent::of_use(&g.decision().view, spends, left)
    };
    let bear = r#""Runeclaw Bear""#;
    assert!(of_use(bear, bear, false, spent::MANA_MOVED) && of_use(bear, bear, false, spent::CHANCE));
    assert!(!of_use(bear, bear, true, spent::EVENTS | spent::MANA));
    // "Whenever you expend 4", "if a permanent you controlled left the battlefield this turn",
    // "return target creature card from your graveyard to your hand".
    for (card, spends, left) in [(r#""Teapot Slinger""#, false, spent::MANA), (r#""Airdrop Aeronauts""#, false, spent::EVENTS), (r#""Raise Dead""#, true, 0)] {
        assert_eq!([of_use(card, bear, spends, left), of_use(bear, card, spends, left), of_use(card, bear, false, 0)], [true, true, false], "{card}");
    }
}

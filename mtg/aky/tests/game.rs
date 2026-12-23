//! W4's acceptance: decks, whole games, what they report. The large runs are
//! `aky-play check leaks`, `replay` and `sound`, which use the same functions of
//! `check.rs`.
#![recursion_limit = "1024"]

use std::collections::BTreeSet;

use mtg_ai::combat;
use mtg_ai::play::PlayGame;
use mtg_aky::check;
use mtg_aky::game::{copy_decks, decks, AkyGame, Sieve};
use mtg_aky::support::{Inputs, Position};
use rand08::rngs::SmallRng;
use rand08::{Rng, SeedableRng};
use selfplay::cli::Agent;
use selfplay::game::Game;

const NOBODY: &str = "No Such Card";

fn names(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| s.to_string()).collect()
}

/// Forty cards of one colour.
fn plain() -> Vec<String> {
    names(&["Mountain", "Mountain", "Shock", "Dragon Trainer"]).into_iter().cycle().take(40).collect()
}

/// Plays on at random to the end or for `most` decisions; how many it made.
fn play(g: &mut AkyGame, seed: u64, most: usize) -> usize {
    let (mut rng, mut legal, mut n) = (SmallRng::seed_from_u64(seed), Vec::new(), 0);
    while n < most && g.to_move().is_some() {
        legal.clear();
        g.legal(&mut legal);
        g.apply(legal[rng.gen_range(0..legal.len())]);
        n += 1;
    }
    n
}

#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn decks_with_unknown_cards_are_left_out_and_named() {
    let mut s = Sieve::default();
    assert!(s.keeps(&plain()));
    assert_eq!(s.report(), None);
    assert!(!s.keeps(&names(&["Mountain", NOBODY, NOBODY, "Another One"])) && !s.keeps(&names(&[NOBODY])));
    assert_eq!((s.decks, s.left_out), (3, 2));
    assert_eq!(s.report().expect("two left out"), format!("2 of 3 decks left out: this engine doesn't have Another One (in 1), {NOBODY} (in 2)"));
    let wrong = AkyGame::with_decks([&plain(), &names(&["Mountain", NOBODY])], 1).err();
    assert_eq!(wrong, Some(names(&[NOBODY])));
}

/// The lines that stay are the lines as they were; an old file is never written over.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn a_deck_file_is_copied_line_by_line() {
    let dir = std::env::temp_dir().join(format!("aky-decks-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let path = |n: &str| dir.join(n).to_str().expect("a path").to_string();
    let good = ["{\"deck\": [\"Shock\",  \"Mountain\"], \"rank\": 3}", "{\"deck\":[\"Forest\"]}"];
    std::fs::write(path("in"), format!("{}\n{{\"deck\":[\"{NOBODY}\"]}}\n\n{}\n", good[0], good[1])).expect("written");
    let said = copy_decks(&path("in"), &path("out")).expect("copied");
    assert!(said.contains("2 decks") && said.contains(NOBODY), "{said}");
    assert_eq!(std::fs::read_to_string(path("out")).expect("the copy"), format!("{}\n{}\n", good[0], good[1]));
    assert!(copy_decks(&path("in"), &path("out")).is_err());
    std::fs::write(path("bad"), "{\"pool\":[]}\n").expect("written");
    assert!(copy_decks(&path("bad"), &path("out2")).expect_err("no deck").contains("line 1"));
    assert!(!std::path::Path::new(&path("out2")).exists());
    std::fs::remove_dir_all(&dir).expect("my own folder");
}

/// The deck of each seat, as its first decision knows it.
fn seats<G: Game>(deal: u64, deck: impl Fn(&G) -> Vec<String>) -> [Option<Vec<String>>; 2] {
    let (mut g, mut out, mut legal) = (G::new(2, deal), [None, None], Vec::new());
    (0..2).for_each(|s| g.set_mode(s, combat::STEPS));
    while let (Some(seat), true) = (g.to_move(), out.contains(&None)) {
        let mut d = deck(&g);
        d.sort();
        out[usize::from(seat)] = Some(d);
        legal.clear();
        g.legal(&mut legal);
        g.apply(legal[0]);
    }
    out
}

/// A deal is the same pair of decks as in `mtg-play`, in the same seats.
#[test]
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS, a file made by `aky-play decks`; and the layer"]
fn a_deal_is_the_same_pair_as_on_phase() {
    let n = decks().len() as u64;
    assert_eq!(n as usize, mtg_ai::ctx::ctx().decks.len(), "decks are left out of this file, so its deals differ: make one with `aky-play decks`");
    for deal in [0, 1, 7, n, 3 * n + 5] {
        let here = seats::<AkyGame>(deal, |g| g.decision().view.deck.iter().flat_map(|(c, k)| vec![c.text.to_string(); *k as usize]).collect());
        let there = seats::<PlayGame>(deal, |g| g.decision().deck.to_vec());
        assert!(here.iter().all(Option::is_some));
        assert_eq!(here, there, "deal {deal}");
    }
}

/// The starter is drawn from the seed: about half the time each.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn either_seat_may_start() {
    let d = plain();
    let firsts: Vec<u64> = (0..400).map(|s| AkyGame::with_decks([&d, &d], s).expect("known cards").stats().expect("statistics")["first"].as_u64().expect("a seat")).collect();
    let ones: u64 = firsts.iter().sum();
    assert!((160..=240).contains(&ones), "seat 1 starts {ones} of 400");
}

/// What the scripts read of `mtg-play`'s statistics is there under the same names.
#[test]
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS"]
fn statistics_have_phases_fields() {
    let keys = |v: &serde_json::Value| v.as_object().expect("an object").keys().cloned().collect::<BTreeSet<_>>();
    let mut g = AkyGame::new(2, 3);
    play(&mut g, 3, usize::MAX);
    let (here, there) = (g.stats().expect("statistics"), PlayGame::new(2, 3).stats().expect("statistics"));
    let missing: Vec<String> = keys(&there).difference(&keys(&here)).cloned().collect();
    assert!(missing.is_empty(), "{missing:?}");
    assert_eq!(keys(&here["floor"][0]), keys(&there["floor"][0]));
    assert_eq!(here["end"], "game_over");
    assert!(here["decisions"].as_u64() > Some(20) && here["turns"].as_u64() > Some(3), "{here}");
}

/// The same deal and actions give the same decisions, inputs and end, also from a
/// copy, and also from the actions alone.
#[test]
#[ignore = "W4: needs everything, MTG_FORMAT and MTG_HUMAN_DECKS"]
fn games_replay_exactly() {
    for bot in ["random", "floor_random"] {
        for deal in 0..20 {
            check::replay(deal, bot).unwrap_or_else(|e| panic!("{bot} deal {deal}: {e}"));
        }
    }
}

/// Worlds with other hidden cards, read anew from the engine, look the same to the
/// seat that decides, floor and all, and so do the decisions that follow
/// (`check::leaks`); and the test can fail: hidden cards did change.
#[test]
#[ignore = "W4: needs everything, MTG_FORMAT and MTG_HUMAN_DECKS"]
fn nothing_hidden_shows() {
    let mut seen = check::Leaks::default();
    for bot in ["random", "floor_random"] {
        for deal in 0..20 {
            check::leaks(deal, bot, &mut seen).unwrap_or_else(|e| panic!("{bot} deal {deal}: {e}"));
        }
    }
    seen.proves_something().unwrap_or_else(|e| panic!("{e}"));
}

/// Every pair of players: no fault, and played again the same to the last byte.
#[test]
#[ignore = "W4: needs everything, MTG_FORMAT and MTG_HUMAN_DECKS"]
fn games_are_sound_and_the_same_again() {
    let agent = |s: &str| Agent::<AkyGame>::parse(s, &AkyGame::spec());
    let players = ["random", "bot:heuristic", "bot:floor", "bot:floor_random"].map(agent);
    let (mut hashes, mut longest) = (BTreeSet::new(), 0);
    for deal in 0..32 {
        let pair = [&players[deal % 4], &players[deal / 4 % 4]];
        let (s, r) = check::sound(deal as u64, pair);
        r.unwrap_or_else(|e| panic!("deal {deal}: {e}"));
        assert_eq!(s.hash, check::sound(deal as u64, pair).0.hash, "deal {deal}");
        assert!(s.cut_off.is_empty(), "deal {deal}: {:?}", s.cut_off);
        longest = longest.max(s.engine_steps);
        hashes.insert(s.hash);
    }
    // The limit is there for games without an end. One near what games take would cut
    // off the longest, too few for `check sound` to call it a fault.
    let limit = mtg_aky::game::caps::STEPS as usize;
    println!("the longest took {longest} steps of {limit}");
    assert!(longest > 0 && longest as usize * 20 < limit, "{longest} steps, the limit is {limit}");
    assert_eq!(hashes.len(), 32, "different games have different numbers");
}

/// The clock of `check speed` changes nothing.
#[test]
#[ignore = "W4: needs everything, MTG_FORMAT and MTG_HUMAN_DECKS"]
fn a_timed_game_is_the_same_game() {
    for deal in 0..10 {
        let (mut a, mut b) = (AkyGame::new(2, deal), AkyGame::new(2, deal));
        b.timed();
        assert_eq!(play(&mut a, deal, usize::MAX), play(&mut b, deal, usize::MAX));
        assert_eq!(a.stats(), b.stats());
        let c = b.clock().expect("timed");
        assert!(a.clock().is_none() && c.views > 0 && c.settle > 0 && c.view > 0 && c.take > 0 && c.judged == 0, "{c:?}");
    }
}

/// Whoever deals the last damage has won, from either seat, and it is told so.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn the_winner_is_the_one_who_won() {
    let side = |v: serde_json::Value| serde_json::from_value(v).expect("a side");
    let shock = || side(serde_json::json!({"life": 1, "battlefield": ["Mountain"], "hand": ["Shock"]}));
    let bare = || side(serde_json::json!({"life": 1, "battlefield": ["Forest"], "hand": []}));
    for seat in [0, 1] {
        let sides = if seat == 0 { [shock(), bare()] } else { [bare(), shock()] };
        let [me, opp] = sides;
        let p = Position { theirs: seat == 1, ..Position::new(me, opp, Vec::new()) };
        let decks = [p.names(0), p.names(1)];
        let mut g = AkyGame::from_layer(p.to_aky(None).expect("a question"), [&decks[0], &decks[1]], 1);
        for word in ["CastSpell", if seat == 0 { "Player=1" } else { "Player=0" }] {
            assert_eq!(g.to_move(), Some(seat));
            let mut legal = Vec::new();
            g.legal(&mut legal);
            let a = *legal.iter().find(|a| g.action_name(**a).contains(word)).unwrap_or_else(|| panic!("no {word}"));
            g.apply(a);
        }
        assert_eq!(g.to_move(), None);
        assert_eq!(g.scores(), if seat == 0 { [1.0, -1.0] } else { [-1.0, 1.0] });
        let s = g.stats().expect("statistics");
        assert_eq!((&s["winner"], &s["first"], &s["life"][1 - usize::from(seat)], &s["end"]), (&seat.into(), &seat.into(), &(-1).into(), &"game_over".into()), "{s}");
        assert_eq!(s["instant_own"][usize::from(seat)], 1);
        assert!(g.take_notes().is_empty());
    }
}

/// In a world the net sees the copied decision, the critic the other hand; the world's
/// own game goes on by itself and leaves the real one alone.
#[test]
#[ignore = "W4: needs everything, MTG_FORMAT and MTG_HUMAN_DECKS"]
fn a_world_is_another_game_with_the_same_question() {
    let mut rng = SmallRng::seed_from_u64(5);
    for deal in 0..10 {
        let mut g = AkyGame::new(2, deal);
        play(&mut g, deal, 25);
        let Some(seat) = g.to_move() else { continue };
        let before = Inputs::of(g.decision());
        let mut w = g.determinize(seat, &mut rng);
        (0..2).for_each(|s| w.set_mode(s, combat::STEPS));
        assert_eq!(w.to_move(), Some(seat), "a world stands at the same decision");
        assert_eq!(before.diff(&Inputs::of(w.decision()), false), Vec::<String>::new());
        play(&mut w, deal, usize::MAX);
        assert_eq!(before.diff(&Inputs::of(g.decision()), true), Vec::<String>::new(), "deal {deal}: the world's moves show in the game");
        assert!(w.take_notes().is_empty());
    }
}

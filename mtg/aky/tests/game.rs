//! W4's acceptance: decks, whole games, what they report. The large runs are
//! `aky-play check leaks`, `replay` and `sound`, which use the same functions of
//! `check.rs`.
#![recursion_limit = "1024"]

use std::collections::BTreeSet;

use mtg_ai::combat;
use mtg_ai::play::PlayGame;
use mtg_aky::act::Act;
use mtg_aky::check;
use mtg_aky::game::{copy_decks, decks, AkyGame, Sieve};
use mtg_aky::support::{Inputs, Position};
use mtg_aky::view::{Keys, Types};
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
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS, a file made by `aky-play decks`"]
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
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS"]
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
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS"]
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
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS"]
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
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS"]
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
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS"]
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

/// The statistics, counted once more by someone who only sees the decisions and what is
/// chosen: who starts, mulligans, quick spells, attackers and blockers, blocks with a choice.
#[test]
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS"]
fn statistics_are_what_happened() {
    let (mut all, mut compared, mut won, mut forced) = ([0u64; 10], 0, [0; 2], 0);
    for deal in 0..60 {
        let (mut g, mut rng, mut legal) = (AkyGame::new(2, deal), SmallRng::seed_from_u64(deal), Vec::new());
        // Mulligans, own, answers, theirs, flash own, flash theirs, attackers, blockers, block choices, no blocks.
        let mut n = [[0u64; 2]; 10];
        let (mut first, mut herald, mut inside, mut made) = (None, false, false, 0);
        while let Some(seat) = g.to_move() {
            legal.clear();
            g.legal(&mut legal);
            let action = legal[rng.gen_range(0..legal.len())];
            let me = usize::from(seat);
            {
                let d = g.decision();
                let v = &d.view;
                if v.turn == 1 {
                    first = Some(v.active);
                }
                herald |= v.objs.iter().any(|o| o.name.text.contains("Herald of Eternal Dawn"));
                let i = d.index_of(action).expect("legal");
                match v.options.get(i) {
                    _ if d.step.is_some() => {
                        let mut s = d.step.clone().expect("a declaration");
                        n[8][me] += u64::from(s.is_block() && !inside);
                        let block = s.is_block();
                        inside = s.choose(i);
                        if !inside {
                            let (attacks, blocks) = mtg_aky::steps::finished(&s);
                            n[6][me] += attacks.len() as u64;
                            n[7][me] += blocks.len() as u64;
                            n[9][me] += u64::from(block && blocks.is_empty());
                        }
                    }
                    Some(Act::Mulligan { again: true }) => n[0][me] += 1,
                    Some(Act::Cast(id)) => {
                        let o = v.obj(*id).expect("the card cast");
                        let own = usize::from(v.active != seat);
                        // Flash is told of creatures only, as on phase.
                        if o.types.has(Types::CREATURE) {
                            n[[4, 5][own]][me] += u64::from(o.keys.has(Keys::FLASH));
                        } else if o.types.has(Types::INSTANT) {
                            n[if v.stack.is_empty() { [1, 3][own] } else { 2 }][me] += 1;
                        }
                    }
                    _ => {}
                }
            }
            made += u64::from(!inside);
            g.apply(action);
        }
        let s = g.stats().expect("statistics");
        // The forced ones count too.
        let decisions = s["decisions"].as_u64().expect("a number");
        assert!((made..=s["engine_steps"].as_u64().expect("a number")).contains(&decisions), "deal {deal}: {made} made, {s}");
        forced += decisions - made;
        assert_eq!(s["block_choices"], serde_json::json!(n[8]), "deal {deal}: {s}");
        assert!(s["repaired"] != 0 || s["no_blocks"] == serde_json::json!(n[9]), "deal {deal}: {s}, seen {n:?}");
        let names = ["mulligans", "instant_own", "instant_response", "instant_opp", "flash_own", "flash_opp"];
        for (k, name) in names.iter().enumerate() {
            assert_eq!(s[*name], serde_json::json!(n[k]), "deal {deal} {name}: {s}");
        }
        assert_eq!(s["first"], serde_json::json!(first), "deal {deal}");
        // (Declarations the rules changed or that were made unasked are not to be seen here.)
        for (k, name) in [(6, "attackers"), (7, "blockers")] {
            for seat in 0..2 {
                let there = s[name][seat].as_u64().expect("a number");
                assert!(there >= n[k][seat] || s["repaired"] != 0, "deal {deal} {name}: {s}, seen {n:?}");
                compared += u64::from(there == n[k][seat] && there > 0);
            }
        }
        let score = g.scores();
        if let Some(w) = s["winner"].as_u64() {
            won[w as usize] += 1;
            assert_eq!((score[w as usize], score[1 - w as usize]), (1.0, -1.0));
            // Who has won still lives, or can't lose with the Herald.
            assert!(herald || s["life"][w as usize].as_i64() > Some(0), "deal {deal}: {s}");
        } else {
            assert_eq!(score, [0.0, 0.0]);
        }
        (0..10).for_each(|k| all[k] += n[k][0] + n[k][1]);
    }
    assert!(all.iter().all(|n| *n > 0) && won.iter().all(|n| *n > 5) && compared > 60 && forced > 1000, "too little happened: {all:?} {won:?} {compared} {forced}");
}

/// One seat with the floor, the other without: each is asked in its own way, whichever it is.
#[test]
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS"]
fn each_seat_is_asked_in_its_own_way() {
    for deal in 0..6 {
        let with = (deal % 2) as usize;
        let mut g = AkyGame::new(2, deal);
        g.set_mode(with as u8, combat::FLOOR);
        g.set_mode(1 - with as u8, combat::STEPS);
        play(&mut g, deal, usize::MAX);
        let judged = |seat: usize| g.stats().expect("statistics")["floor"][seat]["judged"].as_u64();
        assert!(judged(with) > Some(5) && judged(1 - with) == Some(0), "deal {deal}: {:?} {:?}", judged(0), judged(1));
    }
}

/// More objects than the limit: a draw that leaves one note. As many as the limit: the game goes on.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn too_many_objects_end_the_game() {
    let limit = mtg_aky::game::caps::objects();
    let game = |lands: usize| {
        let side = |v: serde_json::Value| serde_json::from_value(v).expect("a side");
        let me = side(serde_json::json!({"battlefield": vec!["Plains"; lands], "hand": ["Moment of Triumph"]}));
        let p = Position::new(me, side(serde_json::json!({"battlefield": ["Forest"], "hand": []})), Vec::new());
        let decks = [p.names(0), p.names(1)];
        let g = AkyGame::from_layer(p.to_aky(None).expect("a question"), [&decks[0], &decks[1]], 1);
        let objects = g.with_layer(|l| l.engine.state().objects.len());
        (g, objects)
    };
    let others = game(10).1 - 10;
    let (mut g, objects) = game(limit - others);
    assert!(objects == limit && g.to_move().is_some());
    let (mut g, objects) = game(limit - others + 1);
    assert_eq!((objects, g.to_move(), g.scores()), (limit + 1, None, vec![0.0, 0.0]));
    let notes: Vec<serde_json::Value> = g.take_notes().iter().map(|n| serde_json::from_str(n).expect("JSON")).collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!((&notes[0]["kind"], &notes[0]["objects"], &notes[0]["limit"]), (&"object_cap".into(), &objects.into(), &limit.into()));
    assert_eq!(g.stats().expect("statistics")["end"], "object_cap");
}

/// A world is made of what its seat knows and of the seed alone: worlds dealt with one seed
/// from the game and from two other worlds of it, whose hidden cards differ, are one and the
/// same, and go on alike with the same choices. Also in the middle of a declaration.
#[test]
#[ignore = "needs MTG_FORMAT and MTG_HUMAN_DECKS"]
fn a_world_tells_nothing_of_the_truth() {
    let hand = |g: &AkyGame| g.decision().view.opp_hand.iter().map(|n| n.text.to_string()).collect::<Vec<_>>();
    let (mut dealt, mut other, mut middle) = (0, 0, 0);
    for deal in 0..24 {
        let mut g = AkyGame::new(2, deal);
        let (mut rng, mut legal, mut k, mut inside) = (SmallRng::seed_from_u64(deal), Vec::new(), 0, false);
        (0..2).for_each(|s| g.set_mode(s, if deal % 2 == 0 { combat::STEPS } else { combat::FLOOR }));
        while let Some(seat) = g.to_move() {
            k += 1;
            if k % 9 == 0 || inside && k % 2 == 0 {
                let world = |g: &AkyGame, seed: u64| g.determinize(seat, &mut SmallRng::seed_from_u64(seed));
                let (a, b) = (world(&g, k), world(&g, k + 1000));
                let mut same = [&g, &a, &b].map(|from| world(from, k + 2000));
                other += usize::from(hand(&a) != hand(&b));
                middle += usize::from(inside);
                for step in 0..25 {
                    let seats = same.each_mut().map(AkyGame::to_move);
                    assert!(seats.iter().all(|s| *s == seats[0]), "deal {deal} decision {k}+{step}: {seats:?}");
                    if seats[0].is_none() {
                        break;
                    }
                    let (one, rest) = same.split_first_mut().expect("three");
                    let here = Inputs::of(one.decision());
                    for w in rest.iter() {
                        assert_eq!(here.diff(&Inputs::of(w.decision()), true), Vec::<String>::new(), "deal {deal} decision {k}+{step}");
                    }
                    legal.clear();
                    one.legal(&mut legal);
                    let action = legal[rng.gen_range(0..legal.len())];
                    one.apply(action);
                    rest.iter_mut().for_each(|w| w.apply(action));
                }
                dealt += 1;
            }
            legal.clear();
            g.legal(&mut legal);
            let action = legal[rng.gen_range(0..legal.len())];
            let i = g.decision().index_of(action).expect("legal");
            inside = g.decision().step.clone().is_some_and(|mut d| d.choose(i));
            g.apply(action);
        }
        assert_eq!(g.take_notes(), Vec::<String>::new(), "deal {deal}");
    }
    println!("{dealt} positions, {other} with other hands, {middle} inside a declaration");
    assert!(dealt > 100 && other * 2 > dealt && middle > 20, "{dealt} {other} {middle}");
}

//! W5's and W6's acceptance besides the puzzles: single positions with what the
//! floor must say, and the look-ahead's numbers. `aky-play check floors` compares
//! with phase's floor.
//!
//! `random_boards_come_out_alike`: crowded boards of random cards played on in both
//! engines, both look-aheads for every option on the way. BOARDS: how many (100), FROM: the
//! first, BOARD: this one alone, with every step in words.
#![recursion_limit = "1024"]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use mtg_ai::floor::Outcome;
use mtg_aky::act::Act;
use mtg_aky::floor::against::crowded;
use mtg_aky::floor::{lookahead, Scene, Trouble};
use mtg_aky::layer::{Layer, Status};
use mtg_aky::support::Position;
use mtg_aky::view::{Step, View};
use mtg_aky::waiting::Waiting;
use mtg_aky::words::describe;
use mtg_aky::{eng, from_aky};
use mtg_room::puzzle::Card;
use rand::seq::IndexedRandom as _;
use rand::{Rng as _, SeedableRng as _};
use rand_chacha::ChaCha8Rng;

mod pair;

use pair::{Count, Pair};

fn position(json: &str) -> mtg_aky::layer::Layer {
    let p: Position = serde_json::from_str(json).expect("a position");
    let mut l = p.to_aky(None).expect("a position");
    assert!(matches!(l.settle(1000), Status::Ask(0)));
    l
}

/// A burn spell at the last points of life wins, whatever the hidden cards.
#[test]
fn a_winning_spell_is_seen() {
    let l = position(r#"{"name": "shock", "sides": [{"hand": ["Shock"], "battlefield": ["Mountain"]}, {"life": 2, "battlefield": ["Forest"]}]}"#);
    let world = l.deal(0, 1).expect("a world");
    let o = world.options().iter().find(|o| matches!(o.act, Act::Cast(_))).expect("castable");
    let mut trouble = Trouble::default();
    let out = lookahead::explore(&world, 0, &o.mv, o.act.subject(), &mut trouble).expect("an outcome");
    assert!(out.wins && out.complete && !out.nothing);
    assert_eq!(trouble, Trouble::default());
}

/// `value`: 2+2 for the Bear, 1 a land, half a point a life point.
#[test]
fn the_board_is_counted_as_on_phase() {
    let l = position(r#"{"name": "count", "sides": [{"battlefield": ["Forest", "Runeclaw Bear"]}, {"life": 10, "battlefield": ["Forest", "Forest"]}]}"#);
    assert_eq!(lookahead::value(&l, 0), 4.0 + 1.0 - 2.0 + 10.0 - 5.0);
}

/// A position, one of its options, and what both look-aheads must say of it.
#[derive(serde::Deserialize)]
struct Case {
    about: String,
    option: String,
    /// The outcome in words ([`say`]).
    says: String,
    /// The score at the end less the board's value now.
    change: f32,
    position: Position,
}

fn cases() -> Vec<Case> {
    serde_json::from_str(&std::fs::read_to_string("tests/floor.json").expect("tests/floor.json")).expect("tests/floor.json")
}

fn say(o: &Outcome) -> String {
    let words = [("wins", o.wins), ("nothing", o.nothing), ("gains", o.gains), ("paid", o.paid), ("in part", !o.complete)];
    [format!("{:?}", o.effect)].into_iter().chain(words.into_iter().filter(|w| w.1).map(|w| w.0.to_string())).collect::<Vec<_>>().join(", ")
}

/// Each effect of floor.md 3.3 and 3.4 and each trap of its section 0: phase says what
/// `floor.json` says, and so do we. SAY=1: what both say instead of a test.
#[test]
#[ignore = "needs the card data of phase"]
fn each_effect_is_seen_as_on_phase() {
    let show = std::env::var("SAY").is_ok();
    let mut wrong = Vec::new();
    for c in cases() {
        let end = (|| -> Result<(), String> {
            let mut b = Pair::new(c.position.clone())?;
            let q = b.question()?.ok_or("the game is over")?;
            let o = q.options.iter().find(|o| o.words == c.option).ok_or_else(|| format!("no such option in {:?}, {:?}", q.options.iter().map(|o| &o.words).collect::<Vec<_>>(), q.single))?;
            let seen = b.look(&q, o);
            let (Some(there), Some(here)) = (seen.there, seen.here) else { return Err(format!("phase {:?}, here {:?}", seen.there, seen.here)) };
            let now = lookahead::value(&b.here, q.me);
            if now != mtg_ai::floor::value(&b.there, engine::types::player::PlayerId(q.me)) {
                return Err("the board now".into());
            }
            if show {
                println!("{:<70} {:<34} {}", c.about, say(&there), there.best - now);
            } else if (say(&there), there.best - now) != (c.says.clone(), c.change) {
                return Err(format!("phase says {}, {}", say(&there), there.best - now));
            }
            if !seen.differs().is_empty() || seen.trouble != Trouble::default() {
                return Err(format!("{:?}: phase {there:?}, here {here:?}, {:?}", seen.differs(), seen.trouble));
            }
            Ok(())
        })();
        if let Err(e) = end {
            wrong.push(format!("{}: {e}", c.about));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn at(p: &str) -> (Position, Layer) {
    let p: Position = serde_json::from_str(p).unwrap_or_else(|e| panic!("{e}: {p}"));
    let mut l = p.to_aky(None).expect("a position");
    assert!(matches!(l.settle(1000), Status::Ask(_)));
    (p, l)
}

fn option(l: &Layer, view: &View, words: &str) -> usize {
    let all: Vec<String> = l.options().iter().map(|o| describe(view, &o.act)).collect();
    all.iter().position(|o| o == words).unwrap_or_else(|| panic!("no {words} in {all:?}"))
}

/// Only what is certain is banned (ENGINE_SWITCH.md, "Does nothing"): a card spent for
/// nothing is a sure mistake while no card of mine could still gain by it, else it is
/// advised against. An ability that spends no card stays banned whatever my cards are.
#[test]
#[ignore = "needs the vocabulary (MTG_FORMAT)"]
fn a_card_spent_for_nothing_is_banned_only_if_no_card_of_mine_cares() {
    use mtg_ai::floor::Why;
    use mtg_aky::floor::judge;
    let said = |mine: &str, theirs: &str, more: &str, words: &str| {
        let (p, l) = at(&format!(r#"{{"name": "spent", "sides": [{{{mine}}}, {{"battlefield": ["Forest"{theirs}]}}]{more}}}"#));
        let view = from_aky::view(&l, &p.deck(0));
        let i = option(&l, &view, words);
        let mut trouble = Trouble::default();
        let v = judge(&Scene { view: &view, step: None, layer: &l, seed: 1 }, &mut trouble);
        assert_eq!(trouble, Trouble::default());
        let of = |l: &[(usize, Why)]| l.iter().filter(|x| x.0 == i).map(|x| x.1).collect::<Vec<_>>();
        (of(&v.struck), of(&v.leans))
    };
    let (banned, advised) = ((vec![Why::Nothing], vec![]), (vec![], vec![Why::Nothing]));
    let sweeper = |mine: &str, theirs: &str| {
        let mine = format!(r#""battlefield": ["Plains", "Plains", "Plains", "Plains"], "hand": ["Day of Judgment"{mine}]"#);
        said(&mine, theirs, "", "CastSpell: Day of Judgment, type=Auto")
    };
    // Nobody cares; what the opponent holds or has lost isn't mine to gain by.
    assert_eq!(sweeper("", ""), banned);
    assert_eq!(sweeper(r#", "Counterspell", "Shock""#, r#"], "hand": ["Zombify"], "graveyard": ["Think Twice""#), banned);
    // In hand, in the library (my deck list tells), in the graveyard, in play on either side.
    for (mine, theirs) in [
        (r#", "Zombify""#, ""),
        (r#"], "library": ["Tolarian Terror""#, ""),
        (r#"], "graveyard": ["Think Twice""#, ""),
        ("", r#", "Thousand-Year Storm""#),
    ] {
        assert_eq!(sweeper(mine, theirs), advised, "{mine} {theirs}");
    }
    // Equipping what has it already spends no card.
    let equip = |hand: &str| {
        let mine = format!(r#""battlefield": ["Forest", "Runeclaw Bear", "Short Bow"], "hand": [{hand}]"#);
        said(&mine, "", r#", "more": [{"attached": [["Short Bow", "Runeclaw Bear"]]}, {}]"#, "ActivateAbility: ability_index=0, Short Bow")
    };
    assert_eq!((equip(""), equip(r#""Zombify""#)), (banned.clone(), banned.clone()));
    // An ability whose cost is its own source spends that card.
    let bomb = |hand: &str| {
        let mine = format!(r#""battlefield": ["Forest", "Ratchet Bomb"], "hand": [{hand}]"#);
        said(&mine, "", "", "ActivateAbility: ability_index=1, Ratchet Bomb")
    };
    assert_eq!((bomb(""), bomb(r#""Zombify""#)), (banned, advised));
}

/// Trap 8: a spell with a land on its back is played as a land, and that isn't a cast. And the
/// land that comes in tapped leaves less to cast (puzzle F03).
#[test]
#[ignore = "needs the vocabulary (MTG_FORMAT)"]
fn a_land_counts_what_can_be_cast_after_it() {
    let (_, l) = at(r#"{"name": "lands", "sides": [{"hand": ["Bloodfell Caves", "Swamp", "Hungry Ghoul", "Boggart Trawler // Boggart Bog", "Shock"], "battlefield": ["Swamp"]}, {"battlefield": ["Forest"]}]}"#);
    let after = |card: &str| {
        let mut trouble = Trouble::default();
        let n = l.options().iter().filter(|o| matches!(o.act, Act::PlayLand(id) if eng::shown(&l.engine).name_of(l.object(eng::shown(&l.engine), id).expect("a card")).starts_with(card)))
            .map(|o| lookahead::castable_after(&l, 0, &o.mv, &mut trouble)).collect::<Vec<_>>();
        assert_eq!(trouble, Trouble::default());
        n
    };
    // The trigger resolved, the Caves lie tapped: one Swamp casts nothing. The Bog may come
    // untapped for 3 life: that is a choice, so no number.
    assert_eq!((after("Swamp"), after("Bloodfell"), after("Boggart")), (vec![Some(1)], vec![Some(0)], vec![None]));
}

/// A win that hangs on the next card of the library is none: only the plain one is sure.
#[test]
#[ignore = "needs the vocabulary (MTG_FORMAT)"]
fn a_lucky_win_is_no_win() {
    let library: Vec<&str> = std::iter::repeat_n("Forest", 19).chain(["Shock"]).collect();
    let (p, l) = at(&format!(r#"{{"name": "luck", "sides": [{{"hand": ["Think Twice"], "battlefield": ["Island", "Island", "Mountain"], "library": {library:?}}}, {{"life": 2, "battlefield": ["Forest"]}}]}}"#));
    let view = from_aky::view(&l, &p.deck(0));
    let k = option(&l, &view, "CastSpell: Think Twice, type=Auto");
    let mut trouble = Trouble::default();
    // The card drawn wins only once the stack is empty again: not in this line.
    let out = lookahead::explore(&l, 0, &l.options()[k].mv, view.options[k].subject(), &mut trouble).expect("an outcome");
    assert!(!out.wins && out.gains && out.complete);
    // What the look-ahead says, what three more worlds say, and whether it is certain.
    let sure = |p: &str, words: &str| {
        let (p, l) = at(p);
        let view = from_aky::view(&l, &p.deck(0));
        let k = option(&l, &view, words);
        let mut t = Trouble::default();
        let here = lookahead::explore(&l, 0, &l.options()[k].mv, view.options[k].subject(), &mut t).expect("an outcome").wins;
        let certain = lookahead::wins_surely(&l, 0, &l.options()[k].mv, view.options[k].subject(), &mut t).is_some();
        let sure = lookahead::wins_anyway(&Scene { view: &view, step: None, layer: &l, seed: 5 }, k, &mut t);
        assert_eq!(t, Trouble::default());
        (here, sure, certain)
    };
    let burn = |hand: &str| format!(r#"{{"name": "burn", "sides": [{{"hand": ["Shock"], "battlefield": ["Mountain"]}}, {{"life": 2, "hand": [{hand}], "battlefield": ["Forest"]}}]}}"#);
    assert_eq!(sure(&burn(""), "CastSpell: Shock, type=Auto"), (true, true, true));
    // The next card that is no land decides: 6 damage of the true one, 1 of any other.
    let library: Vec<&str> = std::iter::repeat_n("Shock", 19).chain(["Craw Wurm"]).collect();
    let p = format!(r#"{{"name": "top", "sides": [{{"hand": ["Erratic Explosion"], "battlefield": ["Mountain", "Mountain", "Mountain"], "library": {library:?}}}, {{"life": 6, "battlefield": ["Forest"]}}]}}"#);
    assert_eq!(sure(&p, "CastSpell: Erratic Explosion, type=Auto"), (true, false, false));
    // All worlds dealt here agree, for no card in it is another: still it hangs on the library.
    let p = p.replace("Shock", "Craw Wurm");
    assert_eq!(sure(&p, "CastSpell: Erratic Explosion, type=Auto"), (true, true, false));
}

/// So is one by the toss of a coin, though no card has moved.
#[test]
#[ignore = "needs the vocabulary (MTG_FORMAT)"]
fn a_win_by_a_coin_is_not_certain() {
    let (p, l) = at(r#"{"name": "coins", "sides": [{"hand": ["Mana Clash"], "battlefield": ["Mountain"]}, {"life": 1, "battlefield": ["Forest"]}]}"#);
    let view = from_aky::view(&l, &p.deck(0));
    let k = option(&l, &view, "CastSpell: Mana Clash, type=Auto");
    let mut t = Trouble::default();
    let wins = (0..16).map(|seed| l.deal(0, seed).expect("a world")).filter(|w| {
        let (mv, subject) = (&w.options()[k].mv, view.options[k].subject());
        assert!(lookahead::wins_surely(w, 0, mv, subject, &mut t).is_none());
        lookahead::explore(w, 0, mv, subject, &mut t).expect("an outcome").wins
    });
    assert!((1..16).contains(&wins.count()));
    assert_eq!(t, Trouble::default());
}

/// The opponent loses 3 of 3 life, or gives up a permanent or one of two cards: no win,
/// however little of it is looked at, and what is left out is told. With nothing to give up
/// it is one.
#[test]
#[ignore = "needs the vocabulary (MTG_FORMAT)"]
fn what_the_opponent_can_avoid_is_no_win() {
    // Without the Fog I wouldn't be asked with the trigger on the stack.
    let raid = |theirs: &str, hand: &str| {
        let moves = r#"[{"pass_to": "DeclareAttackers"}, {"attack": ["Craw Wurm"]}, {"pass_to": "End"}]"#;
        at(&format!(r#"{{"name": "raid", "sides": [{{"battlefield": ["Perforating Artist", "Craw Wurm", "Forest"], "hand": ["Fog"]}}, {{"life": 9, "battlefield": ["Forest"{theirs}], "hand": [{hand}]}}], "moves": {moves}}}"#))
    };
    let look = |(p, l): &(Position, Layer), limits| {
        let view = from_aky::view(l, &p.deck(0));
        assert_eq!((view.step, view.stack.len(), view.players[1].life), (Step::End, 1, 3));
        let k = option(l, &view, "PassPriority");
        let mut t = Trouble::default();
        let out = lookahead::explore_within(l, 0, &l.options()[k].mv, None, limits, &mut t);
        assert_eq!(t, Trouble::default());
        out
    };
    let full = (lookahead::BUDGET, lookahead::RESPONSES);
    assert!(look(&raid("", ""), full).expect("an outcome").wins);
    let mut cut = 0;
    for (theirs, hand) in [(r#", "Short Bow""#, ""), ("", r#""Craw Wurm", "Shock""#), (r#", "Short Bow", "Craw Wurm""#, r#""Craw Wurm", "Shock""#)] {
        let there = raid(theirs, hand);
        let whole = look(&there, full).expect("an outcome");
        assert!(!whole.wins && whole.complete, "{theirs} {hand}");
        for budget in 0..8 {
            let Some(out) = look(&there, (budget, 0)) else { continue };
            assert!(!out.wins, "{theirs} {hand}, budget {budget}");
            assert!(!out.complete || say(&out) == say(&whole) && out.best == whole.best, "{theirs} {hand}, budget {budget}: {out:?}, all of it {whole:?}");
            cut += u32::from(!out.complete);
        }
    }
    assert!(cut > 0);
    // Their first answer loses them the game, the second saves them, or leads to a question of
    // its own: a win only once that is read to its end.
    for (saves, second) in [(true, "Onulet"), (false, "Footlight Fiend")] {
        let (p, l) = at(&format!(r#"{{"name": "edict", "sides": [{{"battlefield": ["Poison-Tip Archer", "Swamp", "Swamp"], "hand": ["Cruel Edict"]}}, {{"life": 1, "battlefield": ["Runeclaw Bear", "{second}"]}}]}}"#));
        let view = from_aky::view(&l, &p.deck(0));
        let k = option(&l, &view, "CastSpell: Cruel Edict, type=Auto");
        let mut t = Trouble::default();
        let mut look = |budget| lookahead::explore_within(&l, 0, &l.options()[k].mv, view.options[k].subject(), (budget, 0), &mut t);
        let whole = look(lookahead::BUDGET).expect("an outcome");
        assert_eq!((whole.wins, whole.complete), (!saves, true), "{second}");
        let cut: Vec<_> = (1..8).filter_map(&mut look).filter(|o| !o.complete).collect();
        assert!(!cut.is_empty() && cut.iter().all(|o| !o.wins), "{second}: {cut:?}");
        assert_eq!(t, Trouble::default());
    }
}

/// Many deaths on both sides: each player puts triggers in order, then there are six
/// questions. The orders cost no depth, or no line comes to its end and Day of Judgment is
/// not judged at all.
#[test]
#[ignore = "needs the vocabulary (MTG_FORMAT)"]
fn many_deaths_are_judged() {
    let three = r#""Solemn Simulacrum", "Solemn Simulacrum", "Solemn Simulacrum""#;
    let (p, l) = at(&format!(r#"{{"name": "deaths", "sides": [{{"battlefield": ["Plains", "Plains", "Plains", "Plains", {three}], "hand": ["Day of Judgment"]}}, {{"battlefield": ["Forest", {three}]}}]}}"#));
    let view = from_aky::view(&l, &p.deck(0));
    let k = option(&l, &view, "CastSpell: Day of Judgment, type=Auto");
    let mut t = Trouble::default();
    let out = lookahead::explore(&l, 0, &l.options()[k].mv, view.options[k].subject(), &mut t).expect("an outcome");
    assert_eq!((say(&out).as_str(), t), ("Seen, gains, paid, in part", Trouble::default()));
}

/// Trap 2: at a question in the middle of a resolution a dealt world asks the same, and what
/// comes out of an answer is what comes out in the game: nothing here hangs on hidden cards.
#[test]
#[ignore = "needs the vocabulary (MTG_FORMAT)"]
fn dealt_worlds_come_out_the_same_in_the_middle_of_a_resolution() {
    for p in cases().into_iter().filter(|c| c.about.starts_with("trap 1")).map(|c| c.position) {
        let mut l = p.to_aky(None).expect("a position");
        assert!(matches!(l.settle(1000), Status::Ask(0)));
        assert!(eng::resolving(&l.engine).is_some(), "{}", p.name);
        let mut t = Trouble::default();
        for k in 0..l.options().len() {
            let mut outs = vec![say(&lookahead::explore(&l, 0, &l.options()[k].mv, None, &mut t).expect("an outcome"))];
            for seed in 0..5 {
                let w = l.deal(0, seed).expect("a world");
                assert_eq!((w.options()[k].act.clone(), lookahead::value(&w, 0)), (l.options()[k].act.clone(), lookahead::value(&l, 0)));
                outs.push(say(&lookahead::explore(&w, 0, &w.options()[k].mv, None, &mut t).expect("an outcome")));
            }
            outs.dedup();
            assert_eq!(outs.len(), 1, "{}, option {k}: {outs:?}", p.name);
        }
        assert_eq!(t, Trouble::default());
    }
}

/// A crowded board; every second one with lands for everything and any cards in the
/// libraries.
fn board(seed: u64) -> Position {
    let mut p = crowded(seed);
    if seed % 2 == 1 {
        let r = &mut ChaCha8Rng::seed_from_u64(seed ^ 0x11B);
        let names = &mtg_ai::ctx::ctx().vocab.names;
        let known = |n: &&String| mtg_aky::cards::cards().pool.lookup(n).is_some();
        let all: Vec<&String> = names.iter().filter(known).collect();
        for side in &mut p.sides {
            side.battlefield.extend(["Plains", "Island", "Swamp", "Mountain", "Forest"].iter().flat_map(|n| [n, n, n]).map(|n| Card::Name(n.to_string())));
            side.library = (0..14).map(|_| all.choose(r).expect("cards").to_string()).collect();
        }
    }
    p
}

/// Plays board `seed` on, comparing at each question: every option's look-ahead, or the
/// whole verdict (`verdicts`). `Err`: where the engines part.
fn play_on(seed: u64, verdicts: bool, tell: bool, count: &mut Count, differ: &mut Vec<String>, short: &mut Vec<String>) -> Result<(), String> {
    let r = &mut ChaCha8Rng::seed_from_u64(seed ^ 0x5EED);
    let mut b = Pair::new(board(seed)).map_err(|e| format!("not set up: {}", if std::env::var("BOARD").is_ok() { &e } else { e.split(':').next().unwrap_or("") }))?;
    let mut log: Vec<String> = Vec::new();
    for _ in 0..40 {
        let Some(q) = b.question()? else { return Ok(()) };
        b.shuffled();
        let w = q.ours.ask.waiting;
        if tell {
            println!("{:?} {w:?}, seat {}: {:?} {:?}", q.ours.step, q.me, q.options.iter().map(|o| &o.words).collect::<Vec<_>>(), q.single);
        }
        for s in &q.single {
            *count.entry(format!("only {}", s.split([':', '(']).take(2).collect::<Vec<_>>().join(":"))).or_default() += 1;
        }
        if verdicts {
            pair::whole(&b, &q, &format!("board {seed}"), &log.join("; "), count, differ);
        }
        if q.ours.declare.is_some() {
            b.declare(&q, r)?;
            log.push(w.name().into());
            continue;
        }
        for o in q.options.iter().filter(|_| !verdicts) {
            // What the floor asks of a land, and nothing of passing with an empty stack.
            if let Act::PlayLand(_) = o.act {
                let known = b.order_asked_here(o);
                if tell && std::env::var("CHANGES").is_ok() {
                    println!("   {}:\n      {}", o.words, pair::apart(&b, o).join("\n      "));
                }
                let (a, b) = b.lands(&q, o);
                *count.entry(format!("lands, castable after {}", a.is_some())).or_default() += 1;
                if a != b && known {
                    *count.entry("lands, the order of triggers is asked only here".into()).or_default() += 1;
                } else if a != b {
                    *count.entry("DIFFERENT castable after".into()).or_default() += 1;
                    differ.push(format!("board {seed}, {}: castable after it {a:?} on phase, {b:?} here", o.words));
                }
                continue;
            }
            if w == Waiting::Priority && o.act.subject().is_none() && (o.act != Act::Pass || q.ours.stack.is_empty()) {
                continue;
            }
            let seen = b.look(&q, o);
            *count.entry(format!("options at {}", w.name())).or_default() += 1;
            for (who, t) in ["phase", "here"].into_iter().zip(seen.took) {
                *count.entry(format!("microseconds in all, {who}")).or_default() += t.as_micros() as u64;
            }
            let fields = seen.differs();
            match seen.here.map(|out| b.facts(&q, o, &out)) {
                Some(Ok(facts)) => facts.into_iter().for_each(|f| *count.entry(format!("fact: {f}")).or_default() += 1),
                Some(Err(e)) => differ.push(format!("board {seed}, {}: NO FACT, {e} after {}", o.words, log.last().cloned().unwrap_or_default())),
                None => {}
            }
            if let Some(out) = seen.there {
                *count.entry(format!("effect {:?}", out.effect)).or_default() += 1;
                for (what, is) in [("wins", out.wins), ("nothing", out.nothing), ("gains", out.gains), ("paid", out.paid), ("complete", out.complete)] {
                    *count.entry(format!("{what} {is}")).or_default() += 1;
                }
            }
            for (t, n) in &seen.trouble.seen {
                *count.entry(format!("TROUBLE {t}")).or_default() += u64::from(*n);
            }
            if tell {
                println!("   {}: {}", o.words, if fields.is_empty() { "alike".into() } else { format!("{fields:?}\n      phase {:?}\n      here  {:?}", seen.there, seen.here) });
                if !fields.is_empty() && std::env::var("CHANGES").is_ok() {
                    println!("      in play: {}", q.theirs.objs.iter().filter(|o| o.zone == mtg_aky::view::Zone::Battlefield).map(|o| format!("{} {}", o.controller, o.name.text)).collect::<Vec<_>>().join(", "));
                    println!("      phase asks {}, on the stack {}", mtg_room::game::short_debug(&b.there.waiting_for), b.there.stack.iter().map(|e| format!("{}: {}", e.controller.0, mtg_room::game::short_debug(&e.kind))).collect::<Vec<_>>().join("; "));
                    println!("      {}", pair::apart(&b, o).join("\n      "));
                    println!("      {}", pair::changes(&b, &q, o).join("\n      "));
                }
            }
            if tell && !fields.is_empty() {
                println!("      {:?}", pair::explained(&b, &q, o, &seen, &o.words));
            }
            if let (false, Some(why)) = (fields.is_empty(), pair::explained(&b, &q, o, &seen, &format!("{}; {}", log.iter().rev().take(2).chain(log.iter().rev().skip(2).take_while(|l| l.starts_with("ChooseTarget") || log.last().is_some_and(|l| l.starts_with("ChooseTarget"))).take(8)).cloned().collect::<Vec<_>>().join("; "), o.words))) {
                *count.entry(format!("explained, {why} | {}", fields.join(" "))).or_default() += 1;
            } else if !fields.is_empty() {
                // Where the budget runs out both see only a part, and not the same one.
                let cut = [seen.there, seen.here].iter().flatten().any(|o| !o.complete);
                *count.entry(format!("{} {}", if cut { "cut short:" } else { "DIFFERENT" }, fields.join(" "))).or_default() += 1;
                let list = if cut { &mut *short } else { &mut *differ };
                list.push(format!("board {seed}, {:?} {}, {}: {fields:?} after {}\n    phase {:?}\n    here  {:?}", q.ours.step, w.name(), o.words, log.iter().rev().take(4).rev().cloned().collect::<Vec<_>>().join("; "), seen.there, seen.here));
            }
        }
        let main = q.ours.stack.is_empty() && q.ours.active == q.me && matches!(q.ours.step, Step::PreCombatMain | Step::PostCombatMain);
        let pass = if w != Waiting::Priority { 0.0 } else if main { 0.1 } else { 0.5 };
        let (idle, acts): (Vec<_>, Vec<_>) = q.options.iter().partition(|o| o.act == Act::Pass);
        let from = if acts.is_empty() || (!idle.is_empty() && r.random_bool(pass)) { &idle } else { &acts };
        let Some(o) = from.choose(r) else { return Err(format!("no common option at {}", w.name())) };
        log.push(o.words.clone());
        if tell {
            println!("-> {}", o.words);
        }
        b.play(o)?;
    }
    Ok(())
}

#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn random_boards_come_out_alike() {
    many(false);
}

/// The whole verdicts of both floors on boards of random cards played on: what differs has to
/// come from a look-ahead that differs for a known reason (`pair::explained`).
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn both_floors_say_the_same_on_random_boards() {
    many(true);
}

fn many(verdicts: bool) {
    let number = |n: &str| std::env::var(n).ok().map(|v| v.parse::<u64>().expect("a number"));
    let first = number("FROM").unwrap_or(0);
    let (from, to) = number("BOARD").map_or((first, first + number("BOARDS").unwrap_or(100)), |b| (b, b + 1));
    let tell = number("BOARD").is_some();
    let next = AtomicU64::new(from);
    let (counts, stops, differ, short) = (Mutex::new(Count::new()), Mutex::new(BTreeMap::<String, Vec<u64>>::new()), Mutex::new(Vec::new()), Mutex::new(Vec::new()));
    let work = || loop {
        let seed = next.fetch_add(1, Ordering::Relaxed);
        if seed >= to {
            return;
        }
        let (mut c, mut d, mut e) = (Count::new(), Vec::new(), Vec::new());
        let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| play_on(seed, verdicts, tell, &mut c, &mut d, &mut e)));
        let end = match end {
            Ok(Ok(())) => "the end, or 40 questions".into(),
            Ok(Err(e)) => e,
            Err(e) => format!("PANIC on board {seed}: {}", mtg_aky::floor::panic_text(&*e)),
        };
        stops.lock().unwrap().entry(end).or_default().push(seed);
        c.into_iter().for_each(|(k, n)| *counts.lock().unwrap().entry(k).or_default() += n);
        differ.lock().unwrap().extend(d);
        short.lock().unwrap().extend(e);
    };
    // As much stack as in games: phase's look-ahead overflows the 2 MB a thread gets by itself.
    std::thread::scope(|s| (0..2).for_each(|_| drop(std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, work).expect("a thread"))));
    let (counts, stops, differ) = (counts.into_inner().unwrap(), stops.into_inner().unwrap(), differ.into_inner().unwrap());
    println!("{}", differ.join("\n"));
    println!("cut short:\n{}", short.into_inner().unwrap().join("\n"));
    counts.iter().for_each(|(k, n)| println!("{n:>7} {k}"));
    stops.iter().for_each(|(k, n)| println!("{:>7} stopped: {k}, boards {:?}", n.len(), &n[..n.len().min(5)]));
    assert!(differ.is_empty() && !counts.keys().any(|k| k.starts_with("TROUBLE")) && !stops.keys().any(|k| k.starts_with("PANIC")), "{} options come out differently", differ.len());
}

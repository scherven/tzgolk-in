//! W5's and W6's acceptance besides the puzzles: single positions with what the
//! floor must say, and the look-ahead's numbers. `aky-play check floors` compares
//! with phase's floor.
//!
//! `random_boards_come_out_alike`: crowded boards of random cards played on in both
//! engines, both look-aheads for every option on the way. BOARDS: how many (100), FROM: the
//! first, BOARD: this one alone, with every step in words.
#![recursion_limit = "1024"]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use mtg_aky::act::Act;
use mtg_aky::floor::against::crowded;
use mtg_aky::floor::{lookahead, Trouble};
use mtg_aky::layer::Status;
use mtg_aky::support::Position;
use mtg_aky::view::Step;
use mtg_aky::waiting::Waiting;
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

/// Plays board `seed` on, comparing at each question. `Err`: where the engines part.
fn play_on(seed: u64, tell: bool, count: &mut Count, differ: &mut Vec<String>, short: &mut Vec<String>) -> Result<(), String> {
    let r = &mut ChaCha8Rng::seed_from_u64(seed ^ 0x5EED);
    let mut b = Pair::new(board(seed)).map_err(|e| format!("not set up: {}", e.split(':').next().unwrap_or("")))?;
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
        if q.ours.declare.is_some() {
            b.declare(&q, r)?;
            log.push(w.name().into());
            continue;
        }
        for o in &q.options {
            // What the floor asks of a land, and nothing of passing with an empty stack.
            if let Act::PlayLand(_) = o.act {
                let (a, b) = b.lands(&q, o);
                *count.entry(format!("lands, castable after {}", a.is_some())).or_default() += 1;
                if a != b {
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
            let fields = seen.differs();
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
                    println!("      {}", pair::changes(&b.there, &o.action).join("\n      "));
                }
            }
            if !fields.is_empty() {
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
    let number = |n: &str| std::env::var(n).ok().map(|v| v.parse::<u64>().expect("a number"));
    let first = number("FROM").unwrap_or(0);
    let (from, to) = number("BOARD").map_or((first, first + number("BOARDS").unwrap_or(100)), |b| (b, b + 1));
    let tell = number("BOARD").is_some();
    let next = AtomicU64::new(from);
    let (counts, stops, differ, short) = (Mutex::new(Count::new()), Mutex::new(Count::new()), Mutex::new(Vec::new()), Mutex::new(Vec::new()));
    let work = || loop {
        let seed = next.fetch_add(1, Ordering::Relaxed);
        if seed >= to {
            return;
        }
        let (mut c, mut d, mut e) = (Count::new(), Vec::new(), Vec::new());
        let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| play_on(seed, tell, &mut c, &mut d, &mut e)));
        let end = match end {
            Ok(Ok(())) => "the end, or 40 questions".into(),
            Ok(Err(e)) => e,
            Err(e) => format!("PANIC on board {seed}: {}", mtg_aky::floor::panic_text(&*e)),
        };
        *stops.lock().unwrap().entry(end).or_default() += 1;
        c.into_iter().for_each(|(k, n)| *counts.lock().unwrap().entry(k).or_default() += n);
        differ.lock().unwrap().extend(d);
        short.lock().unwrap().extend(e);
    };
    std::thread::scope(|s| (0..2).for_each(|_| drop(s.spawn(work))));
    let (counts, stops, differ) = (counts.into_inner().unwrap(), stops.into_inner().unwrap(), differ.into_inner().unwrap());
    println!("{}", differ.join("\n"));
    println!("cut short:\n{}", short.into_inner().unwrap().join("\n"));
    counts.iter().for_each(|(k, n)| println!("{n:>7} {k}"));
    stops.iter().for_each(|(k, n)| println!("{n:>7} stopped: {k}"));
    let bad = |c: &Count| c.keys().any(|k| k.starts_with("TROUBLE") || k.starts_with("PANIC"));
    assert!(differ.is_empty() && !bad(&counts) && !bad(&stops), "{} options come out differently", differ.len());
}

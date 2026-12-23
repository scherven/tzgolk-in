//! Crowded boards of cards drawn at random from the format, set up in both engines
//! and read by both readers: at the main phase, at the attack, at the block and
//! after it. `positions.json` has a position for each kind of question; here cards act
//! on each other (what anthems, Auras, Equipment, counters and "can't block" make of
//! a creature, and whom it may attack or block).
//!
//! `spells_read_the_same` goes on from such boards: seat 0 casts its hand, the same answers
//! go to both engines, and the views are compared at every question both ask. There the
//! engine also deals the hidden cards anew, and the view must stay as it is. Where the
//! engines part (another question, other mana left to answer with, a rule), the board ends:
//! each reason is counted and printed.
//!
//! Needs MTG_FORMAT and the card data (README). BOARDS: how many (300), FROM: the first, BOARD (SPELL): this
//! one alone, in words; LIST: which boards stopped with this text.
//! `cargo test --release -p mtg-aky -j 4 --test boards -- --include-ignored --nocapture`.
#![recursion_limit = "1024"]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use antikythera_core::decision::DecisionKind;
use mtg_aky::act::{Act, Tgt};
use mtg_aky::layer::Layer;
use mtg_aky::support::{diff, Do, Position};
use mtg_aky::view::{Id, Step};
use mtg_aky::waiting::Waiting;
use mtg_aky::{eng, from_aky};
use mtg_room::puzzle::Card;
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[path = "walk/both.rs"]
mod both;
mod walk;

use both::{board, format, Both, Cards, Stop};

/// Plays a board to its end; `at` says how far it came.
fn run(cards: &Cards, seed: u64, at: &mut &'static str) -> Result<(), Stop> {
    let r = &mut ChaCha8Rng::seed_from_u64(seed ^ 0xF1);
    let mut b = Both::new(board(cards, seed)).map_err(|e| Stop::Wrong(vec![e]))?;
    b.compare(Some(Waiting::Priority))?;
    *at = "the attack";
    b.play(&Do::PassTo("DeclareAttackers".into()))?;
    b.asks(Waiting::DeclareAttackers, DecisionKind::DeclareAttackers)?;
    let v = b.compare(None)?;
    let mut attacks = Vec::new();
    // "Must attack" is no matter of the reader: then all do.
    let all = !eng::must_attack(eng::shown(&b.here.engine)).is_empty();
    for (id, to) in &v.declare.as_ref().expect("an attack").asks {
        if all || r.random_bool(0.7) {
            attacks.push((b.name(*id), to.choose(r).expect("someone").map_or("player".to_string(), |t| b.name(t))));
        }
    }
    *at = "the block";
    b.play(&Do::AttackAt(attacks))?;
    b.play(&Do::PassTo("DeclareBlockers".into()))?;
    b.asks(Waiting::DeclareBlockers, DecisionKind::DeclareBlockers)?;
    let v = b.compare(None)?;
    let d = v.declare.as_ref().expect("a block");
    let mut blocks: Vec<(Id, Id)> = Vec::new();
    for (id, to) in &d.asks {
        if r.random_bool(0.7) {
            blocks.push((*id, to.choose(r).expect("someone").expect("an attacker")));
        }
    }
    blocks.retain({
        let all = blocks.clone();
        move |b| d.needs.iter().all(|n| n.0 != b.1 || all.iter().filter(|x| x.1 == b.1).count() as u32 >= n.1)
    });
    let blocks = blocks.into_iter().map(|(x, y)| (b.name(x), b.name(y))).collect();
    *at = "after the block";
    b.play(&Do::Block(blocks))?;
    b.asks(Waiting::Priority, DecisionKind::PriorityAction)?;
    b.compare(None)?;
    *at = "the end";
    Ok(())
}

/// An option in words; None for what has none.
fn words(b: &Both, a: &Act) -> Option<Do> {
    // The two engines number triggers to be ordered in different ways: no words for it.
    Some(match a {
        Act::Target(None) => Do::Target("none".into()),
        Act::Target(Some(Tgt::Player(p))) => Do::Target(["me", "opp"][usize::from(*p)].into()),
        Act::Target(Some(Tgt::Card(id))) => Do::Target(b.name(*id)),
        Act::Select(c) if c.is_empty() => Do::Select("none".into()),
        Act::Select(c) if c.len() == 1 => Do::Select(b.name(c[0])),
        Act::Legend(id) => Do::Select(b.name(*id)),
        Act::Optional(y) | Act::PayUnless(y) | Act::TopOrBottom(y) => if *y { Do::Yes } else { Do::No },
        Act::OptionalCost(k) => if *k == 0 { Do::Yes } else { Do::No },
        Act::X(k) => Do::Number(*k),
        Act::Modes(m) if m.len() == 1 => Do::Number(m[0]),
        Act::Named(n) => Do::Named(n.0.to_string()),
        _ => return None,
    })
}

/// Seat 0, with all the lands it wants, casts what it has in hand; both engines get the
/// same answers, by name, and the views are compared at every question both ask.
/// `met`: at which.
fn cast(cards: &Cards, seed: u64, met: &mut BTreeMap<String, u32>) -> Result<(), Stop> {
    let r = &mut ChaCha8Rng::seed_from_u64(seed ^ 0xF3);
    let mut p = board(cards, seed);
    for side in &mut p.sides {
        side.battlefield.extend(["Plains", "Island", "Swamp", "Mountain", "Forest"].iter().flat_map(|n| [n, n, n]).map(|n| Card::Name(n.to_string())));
        side.library = (0..12).map(|_| cards.all.choose(r).expect("cards").clone()).collect();
    }
    p.sides[0].hand = (0..4).map(|_| cards.all.choose(r).expect("cards").clone()).collect();
    let mut b = Both::new(p).map_err(|e| Stop::Wrong(vec![e]))?;
    Position::phase_settle(&mut b.there).map_err(Stop::Other)?;
    walk::settle(&mut b.here.engine).map_err(Stop::Other)?;
    let mut left = 4;
    let mut last = "the beginning".to_string();
    let tell = std::env::var("SPELL").is_ok();
    if tell {
        println!("{}", serde_json::to_string(&b.p).expect("JSON"));
    }
    for _ in 0..60 {
        if tell {
            let s = eng::shown(&b.here.engine);
            let there = Position::phase_options(&b.there).unwrap_or_default();
            println!("after {last}\n  phase: {:?} {there:?}", b.asked());
            println!("  here: {:?}", walk::open(&b.here.engine).map(|d| (walk::kind(d), d.player.0, d.options.iter().map(|o| o.describe(s)).collect::<Vec<_>>())));
        }
        if !b.together() {
            let here = walk::open(&b.here.engine).map_or("the end".into(), walk::kind);
            return Err(Stop::Other(format!("{:?} on phase, {here} here", b.asked())));
        }
        if b.shuffled() {
            *met.entry("(a library put in the same order)".into()).or_default() += 1;
        }
        if b.asked() == Some(Waiting::Priority) && b.there.stack.len() != eng::shown(&b.here.engine).stack.len() {
            // Other lands untapped, so another player can respond: one of them is asked
            // while the other engine has gone on.
            return Err(Stop::Other("one has resolved more than the other".into()));
        }
        let v = b.compare(None).map_err(|e| if let (Stop::Wrong(_), Some(why)) = (&e, b.rules(&last)) { Stop::Other(why.into()) } else if let Stop::Wrong(mut d) = e { d.insert(0, format!("after {last}")); Stop::Wrong(d) } else { e })?;
        *met.entry(format!("{:?}", v.ask.waiting)).or_default() += 1;
        if b.hides(&v, seed).map_err(|d| Stop::Wrong(vec![format!("after {last}, another deal shows: {d}")]))? {
            *met.entry("(dealt again, with another hand)".into()).or_default() += 1;
        }
        if std::mem::take(&mut b.lands) > 0 {
            *met.entry("(other lands tapped)".into()).or_default() += 1;
        }
        let m = if v.ask.waiting == Waiting::Priority {
            let casts: Vec<String> = v.options.iter().filter_map(|a| if let Act::Cast(id) = a { Some(b.name(*id)) } else { None }).collect();
            if !v.stack.is_empty() {
                Do::Resolve
            } else if casts.iter().any(|n| casts.iter().filter(|m| m == &n).count() > 1) {
                return Err(Stop::Other("two of one name to cast".into()));
            } else if v.me != 0 || v.active != 0 || v.step != Step::PreCombatMain || left == 0 || casts.is_empty() {
                return Ok(());
            } else {
                left -= 1;
                Do::Cast(casts.choose(r).expect("one").clone())
            }
        } else {
            let mut list: Vec<Do> = v.options.iter().filter_map(|a| words(&b, a)).collect();
            // A card with another name now (Witness Protection) goes by its own when a move is made.
            let g = eng::shown(&b.here.engine);
            list.retain(|m| if let Do::Target(n) | Do::Select(n) = m { g.battlefield.iter().filter(|&&o| g.name_of_or_lki(o) == n).count() < 2 } else { true });
            // Of two with one name each engine might take another.
            let clear: Vec<&Do> = list.iter().filter(|m| list.iter().filter(|n| n == m).count() == 1).collect();
            let Some(m) = clear.choose(r) else { return Err(Stop::Other(format!("no clear answer at {:?}", v.ask.waiting))) };
            (*m).clone()
        };
        last = format!("{last}, {m:?}");
        b.play_on(&m)?;
    }
    Err(Stop::Other("60 questions".into()))
}

#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn spells_read_the_same() {
    let number = |n: &str| std::env::var(n).ok().map(|v| v.parse::<u64>().expect("a number"));
    let cards = format();
    let first = number("FROM").unwrap_or(0);
    let (from, to) = number("SPELL").map_or((first, first + number("BOARDS").unwrap_or(300)), |b| (b, b + 1));
    let next = AtomicU64::new(from);
    let (stops, wrong, met) = (Mutex::new(BTreeMap::<String, u32>::new()), Mutex::new(Vec::new()), Mutex::new(BTreeMap::<String, u32>::new()));
    std::thread::scope(|s| {
        for _ in 0..walk::threads() {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, Ordering::Relaxed);
                if seed >= to {
                    return;
                }
                let mut here = BTreeMap::new();
                let key = match cast(&cards, seed, &mut here) {
                    Ok(()) => "the end".to_string(),
                    Err(Stop::Other(e)) => e,
                    Err(Stop::Wrong(d)) => {
                        wrong.lock().unwrap().push(format!("board {seed} (phase | here):\n  {}", d.join("\n  ")));
                        "DIFFERENT".to_string()
                    }
                };
                *stops.lock().unwrap().entry(key).or_default() += 1;
                here.into_iter().for_each(|(k, n)| *met.lock().unwrap().entry(k).or_default() += n);
            });
        }
    });
    let (stops, wrong, met) = (stops.into_inner().unwrap(), wrong.into_inner().unwrap(), met.into_inner().unwrap());
    stops.iter().for_each(|(k, n)| println!("{n:6}  {k}"));
    println!("{} views compared: {met:?}", met.iter().filter(|(k, _)| !k.starts_with('(')).map(|(_, n)| n).sum::<u32>());
    assert!(wrong.is_empty(), "{} of {} boards differ\n{}", wrong.len(), to - from, wrong.join("\n"));
}

#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn crowded_boards_read_the_same() {
    let number = |n: &str| std::env::var(n).ok().map(|v| v.parse::<u64>().expect("a number"));
    let cards = format();
    if let Some(seed) = number("BOARD") {
        println!("{}", serde_json::to_string_pretty(&board(&cards, seed)).expect("JSON"));
    }
    let first = number("FROM").unwrap_or(0);
    let (from, to) = number("BOARD").map_or((first, first + number("BOARDS").unwrap_or(300)), |b| (b, b + 1));
    let (next, stops, wrong) = (AtomicU64::new(from), Mutex::new(BTreeMap::<String, u32>::new()), Mutex::new(Vec::new()));
    let listed = Mutex::new(Vec::<(u64, String)>::new());
    std::thread::scope(|s| {
        for _ in 0..walk::threads() {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, Ordering::Relaxed);
                if seed >= to {
                    return;
                }
                let mut at = "the main phase";
                let key = match run(&cards, seed, &mut at) {
                    Ok(()) => at.to_string(),
                    Err(Stop::Other(e)) => format!("{at}: {e}"),
                    Err(Stop::Wrong(d)) => {
                        wrong.lock().unwrap().push(format!("board {seed}, {at} (phase | here):\n  {}", d.join("\n  ")));
                        format!("{at}: DIFFERENT")
                    }
                };
                listed.lock().unwrap().push((seed, key.clone()));
                *stops.lock().unwrap().entry(key).or_default() += 1;
            });
        }
    });
    let (stops, wrong) = (stops.into_inner().unwrap(), wrong.into_inner().unwrap());
    stops.iter().for_each(|(k, n)| println!("{n:6}  {k}"));
    if let Ok(n) = std::env::var("LIST") {
        // The boards that stopped there.
        listed.into_inner().unwrap().iter().filter(|(_, k)| k.contains(&n)).for_each(|(b, k)| println!("{b}: {k}"));
    }
    assert!(wrong.is_empty(), "{} of {} boards differ\n{}", wrong.len(), to - from, wrong.join("\n"));
    assert!(from + 1 == to || stops.get("the end").is_some_and(|n| *n > 0), "no board came to its end");
}

/// The same boards with other cards in the opponent's hand and in both libraries: the
/// view stays the same but for `opp_hand`, which changes. (`tests/reader.rs` does this
/// at every question with dealt worlds, once the engine deals them.)
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn a_board_tells_nothing_hidden() {
    let cards = format();
    let mut changed = 0;
    for seed in 0..300 {
        let mut p = board(&cards, seed);
        let r = &mut ChaCha8Rng::seed_from_u64(seed ^ 0xF2);
        let mut any = |n: usize| (0..n).map(|_| cards.all.choose(r).expect("cards").clone()).collect::<Vec<_>>();
        (p.sides[0].library, p.sides[1].library) = (any(12), any(12));
        let see = |p: &Position| {
            let layer = Layer::new(p.engine(&mtg_aky::cards::cards().pool).expect("a board"));
            from_aky::read(&layer, Waiting::Priority, Vec::new(), &p.deck(0))
        };
        let seen = see(&p);
        let hand = p.sides[1].hand.len();
        (p.sides[1].hand, p.sides[1].library) = (any(hand), any(12));
        p.sides[0].library.reverse();
        let mut again = see(&p);
        changed += u32::from(again.opp_hand != seen.opp_hand);
        again.opp_hand.clone_from(&seen.opp_hand);
        assert!(again == seen, "board {seed}: {:?}", diff(&seen, &again));
    }
    println!("another hand in {changed} of 300");
    assert!(changed > 150, "{changed}");
}

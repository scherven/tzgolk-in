//! The reader over whole random games with real decks: at every question of the bare
//! engine a view is read without a panic and has no fault, and how long that takes.
//! The answers are the engine's own options at random, so tokens, copies, stolen
//! and face-down cards all come up. The questions' names are only as near as the
//! reader needs them (combat, damage, mulligans): the rest is the layer's.
//!
//! GAMES: how many (200); SPEED: one thread, times only.
#![recursion_limit = "1024"]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use antikythera_core::card::CardRef;
use antikythera_core::decision::{DecisionKind, StepResult};
use antikythera_core::engine::{Engine, EngineOptions, GameConfig};
use mtg_aky::cards::cards;
use mtg_aky::layer::Layer;
use mtg_aky::speed::mix;
use mtg_aky::waiting::Waiting;
use mtg_aky::{eng, from_aky};

/// Decks of the format as names; without those a card is missing for.
fn decks() -> Vec<(Vec<String>, Vec<CardRef>)> {
    let path = std::env::var("MTG_HUMAN_DECKS").expect("MTG_HUMAN_DECKS");
    let text = std::fs::read_to_string(path).expect("the decks");
    let names = |l: &str| -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(l).expect("a JSON line");
        v["deck"].as_array().expect("a deck").iter().map(|n| n.as_str().expect("a name").to_string()).collect()
    };
    text.lines().take(2_000).map(names).filter_map(|n| cards().deck(&n).ok().map(|d| (n, d))).collect()
}

fn waiting(k: &DecisionKind) -> Waiting {
    match k {
        DecisionKind::DeclareAttackers => Waiting::DeclareAttackers,
        DecisionKind::DeclareBlockers => Waiting::DeclareBlockers,
        DecisionKind::AssignCombatDamage { .. } => Waiting::AssignCombatDamage,
        DecisionKind::Mulligan | DecisionKind::Bottom => Waiting::MulliganDecision,
        _ => Waiting::Priority,
    }
}

#[derive(Default)]
struct Sum {
    questions: BTreeMap<String, u32>,
    objects: usize,
    shown: Duration,
    read: Duration,
    faults: Vec<String>,
}

fn game(decks: &[(Vec<String>, Vec<CardRef>)], k: u64, check: bool, sum: &mut Sum) {
    let pick = |x: u64| &decks[(mix(x) % decks.len() as u64) as usize];
    let two = [pick(k), pick(k ^ 0xABCD)];
    let lists = two.map(|d| from_aky::deck(&d.0));
    let config = GameConfig { decks: two.map(|d| d.1.clone()).to_vec(), starting_life: 20, seed: k, logging: false, sideboards: Vec::new() };
    let options = EngineOptions { starting_player: None, lazy_combat: false, most_objects: None };
    let mut l = Layer::new(Engine::new_with(cards().pool.clone(), &config, &options));
    for step in 0..20_000 {
        let StepResult::Decision(d) = l.engine.current() else { return };
        let (n, w, kind, me) = (d.options.len() as u64, waiting(&d.kind), format!("{:?}", d.kind), usize::from(d.player.0));
        if n > 1 {
            let t = Instant::now();
            eng::shown(&l.engine);
            let u = Instant::now();
            let v = from_aky::read(&l, w, Vec::new(), &lists[me]);
            sum.read += u.elapsed();
            sum.shown += u - t;
            sum.objects += v.objs.len();
            if check {
                *sum.questions.entry(kind.split([' ', '{']).next().expect("a name").to_string()).or_default() += 1;
                sum.faults.extend(v.faults().into_iter().map(|f| format!("game {k} step {step} {kind}: {f}")));
            } else {
                *sum.questions.entry(String::new()).or_default() += 1;
            }
        }
        let i = mix(k.wrapping_mul(1_000_003) ^ step) % n;
        l.engine.step(i as u32).expect("an offered option");
    }
}

#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn random_games_are_read_without_a_fault() {
    let decks = decks();
    let games = std::env::var("GAMES").ok().map_or(200, |v| v.parse::<u64>().expect("a number"));
    let speed = std::env::var("SPEED").is_ok();
    let threads = if speed { 1 } else { std::env::var("RUST_TEST_THREADS").map_or(2, |n| n.parse().expect("a number")) };
    let sums: Vec<Sum> = std::thread::scope(|s| {
        let work = |t: u64| {
            let mut sum = Sum::default();
            (0..games).filter(|k| k % threads == t).for_each(|k| game(&decks, k, !speed, &mut sum));
            sum
        };
        let hs: Vec<_> = (0..threads).map(|t| std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || work(t)).expect("a thread")).collect();
        hs.into_iter().map(|h| h.join().expect("no panic")).collect()
    });
    let mut all = Sum::default();
    for s in sums {
        s.questions.into_iter().for_each(|(k, n)| *all.questions.entry(k).or_default() += n);
        (all.objects, all.shown, all.read) = (all.objects + s.objects, all.shown + s.shown, all.read + s.read);
        all.faults.extend(s.faults);
    }
    let n = all.questions.values().sum::<u32>();
    let us = |d: Duration| d.as_secs_f64() * 1e6 / f64::from(n);
    println!("{} decks, {games} games, {n} questions, {:.1} objects each: {:.2} us to read, {:.2} us for the state shown", decks.len(), all.objects as f64 / f64::from(n), us(all.read), us(all.shown));
    println!("{:?}", all.questions);
    assert!(all.faults.is_empty(), "{} faults\n{}", all.faults.len(), all.faults[..all.faults.len().min(40)].join("\n"));
}

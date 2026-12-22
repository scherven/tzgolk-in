//! `mtg-play choices`: does the model get to make every choice?
//!
//! ```text
//! mtg-play choices --games N [--threads 8] [--seed 1]
//! ```
//!
//! Plays N games of the heuristic on the floor and counts, per kind of
//! decision, what a net asked there could learn from:
//!
//! - `asked`: decisions with two or more options left
//! - `dropped`: decisions where an option got no action id, so no net can take it
//! - `alike`: decisions where two options that differ in words have the same
//!   inputs (features and card id), apart from their place in the list and the
//!   heuristic's score: a net can only guess between them
//!
//! Two copies of one card in the same state are the same words: not counted.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use engine::game::object_reads::Reader;
use engine::types::actions::GameAction;
use engine::types::identifiers::ObjectId;
use engine::types::zones::Zone;
use rand08::rngs::SmallRng;
use rand08::SeedableRng;
use selfplay::cli::Args;
use selfplay::game::Game;
use serde_json::json;

use crate::combat;
use crate::play::{PlayGame, D_ACT, N_POS};

#[derive(Default)]
struct Count {
    asked: u32,
    options: u32,
    dropped: u32,
    alike: u32,
    examples: Vec<String>,
}

/// Bytes of the options' features that only say where in the list they are, or
/// what the heuristic thinks.
const NOT_CONTENT: [usize; 2] = [66, 70];

/// An option in words, every card number replaced by the card and its state.
fn words(g: &PlayGame, id: u16) -> String {
    let d = g.decision();
    let Some(i) = d.index_of(id) else { return String::new() };
    if d.step.is_some() {
        return g.action_name(id);
    }
    let text = format!("{:?}", d.candidates[i].action);
    let mut parts = text.split("ObjectId(");
    let mut out = parts.next().unwrap_or("").to_string();
    for p in parts {
        let (n, rest) = p.split_once(')').unwrap_or((p, ""));
        match n.parse().ok().and_then(|n| d.view.objects.get(&ObjectId(n))) {
            Some(o) => {
                let on = o.zone == Zone::Battlefield;
                let whose = if if on { o.controller } else { o.owner } == d.me { "my" } else { "their" };
                out += &format!("[{whose} {} {:?} {:?}/{:?} tapped={} damage={} counters={:?} with={}]", o.name, o.zone, o.power(Reader::Outside), o.toughness(Reader::Outside), on && o.tapped, o.damage_marked(Reader::Outside), o.counters(Reader::Outside), o.attachments.len());
            }
            None => out += n,
        }
        out += rest;
    }
    // The deck slot a card came from says nothing, nor does the order of a set.
    if let GameAction::SelectCards { .. } = d.candidates[i].action {
        let mut cards: Vec<&str> = out.split("], ").collect();
        cards.iter_mut().for_each(|c| *c = c.trim_start_matches("SelectCards { cards: [").trim_end_matches([']', ' ', '}']));
        cards.sort_unstable();
        return cards.join("; ");
    }
    match out.split_once(", card_id: ") {
        Some((a, _)) => a.to_string(),
        None => out,
    }
}

fn one_game(seed: u64, counts: &mut BTreeMap<String, Count>) {
    let bot = PlayGame::bot("floor").expect("a bot");
    let mut rng = SmallRng::seed_from_u64(seed);
    let mut g = PlayGame::new(2, seed);
    (0..2).for_each(|s| g.set_mode(s, combat::FLOOR));
    let mut legal = Vec::new();
    while g.to_move().is_some() {
        legal.clear();
        g.legal(&mut legal);
        let d = g.decision();
        let kind: String = format!("{:?}", d.view.waiting_for).chars().take_while(|c| c.is_alphanumeric()).collect();
        let mut rows = vec![0u8; legal.len() * D_ACT];
        g.action_features(&legal, &mut rows);
        let content = |k: usize| {
            let mut r = rows[k * D_ACT..(k + 1) * D_ACT].to_vec();
            NOT_CONTENT.iter().for_each(|&b| r[b] = 0);
            // A positional id says nothing but the place, except 0: pass.
            (r, if usize::from(legal[k]) >= N_POS || legal[k] == 0 { legal[k] } else { 1 })
        };
        let words: Vec<String> = legal.iter().map(|&id| words(&g, id)).collect();
        let inputs: Vec<_> = (0..legal.len()).map(content).collect();
        let pair = (0..legal.len()).flat_map(|a| (0..a).map(move |b| (b, a))).find(|&(b, a)| inputs[a] == inputs[b] && words[a] != words[b]);
        let c = counts.entry(kind).or_default();
        c.asked += 1;
        c.options += legal.len() as u32;
        c.dropped += u32::from(d.unnamed() > 0);
        if let Some((a, b)) = pair {
            c.alike += 1;
            if c.examples.len() < 6 {
                c.examples.push(format!("{} | {}", words[a], words[b]));
            }
        }
        let k = bot(&g, &legal, &mut rng);
        g.apply(legal[k]);
    }
}

pub fn main(args: &[String]) {
    let a = Args::parse(args);
    let (games, threads, seed): (usize, usize, u64) = (a.num("games", 100), a.num("threads", 8), a.num("seed", 1));
    let (next, total) = (AtomicUsize::new(0), Mutex::new(BTreeMap::<String, Count>::new()));
    std::thread::scope(|s| {
        for _ in 0..threads {
            std::thread::Builder::new()
                .stack_size(256 << 20)
                .spawn_scoped(s, || {
                    let mut mine = BTreeMap::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= games {
                            break;
                        }
                        one_game(seed.wrapping_mul(1_000_003) + i as u64, &mut mine);
                    }
                    let mut all = total.lock().expect("lock");
                    for (k, c) in mine {
                        let t = all.entry(k).or_default();
                        (t.asked, t.options, t.dropped, t.alike) = (t.asked + c.asked, t.options + c.options, t.dropped + c.dropped, t.alike + c.alike);
                        t.examples.extend(c.examples);
                        t.examples.truncate(12);
                    }
                })
                .expect("spawn");
        }
    });
    let all = total.into_inner().expect("lock");
    let mut rows: Vec<_> = all.into_iter().collect();
    rows.sort_by_key(|(_, c)| std::cmp::Reverse(c.asked));
    for (k, c) in rows {
        println!("{}", json!({"kind": k, "asked_per_game": f64::from(c.asked) / games as f64, "asked": c.asked, "options": c.options, "dropped": c.dropped, "alike": c.alike, "examples": c.examples}));
    }
}

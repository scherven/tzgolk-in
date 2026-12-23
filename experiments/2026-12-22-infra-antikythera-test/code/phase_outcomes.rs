//! Every result of playing one card in a fixed position, in phase. Built as an example of mtg-ai (copied to mtg/ai/examples).
//! phase_outcomes POSITION.json CARDS.txt OUT.jsonl THREADS     each line of CARDS: "hand NAME" or "board NAME"
use engine::ai_support::legal_actions;
use engine::game::object_reads::Reader;
use engine::game::engine::apply_as_current_for_simulation;
use engine::types::actions::GameAction;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::zones::Zone;
use mtg_room::cards::{CardPool, DataPaths};
use mtg_room::puzzle::{build, Card, Puzzle};
use std::collections::BTreeSet;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const NODES: usize = 4000;

fn names(s: &GameState, ids: impl Iterator<Item = engine::types::identifiers::ObjectId>) -> Vec<String> {
    let mut v: Vec<String> = ids.filter_map(|i| s.objects.get(&i)).filter(|o| !o.is_token).map(|o| o.name.clone()).collect();
    v.sort();
    v
}

fn summary(s: &GameState) -> String {
    let mut out = format!("life {} {}", s.players[0].life, s.players[1].life);
    for p in 0..2 {
        out += &format!(" | hand{p} {} | grave{p} {}", names(s, s.players[p].hand.iter().copied()).join(","), names(s, s.players[p].graveyard.iter().copied()).join(","));
    }
    out += &format!(" | exile {}", names(s, s.objects.values().filter(|o| o.zone == Zone::Exile).map(|o| o.id)).join(","));
    let mut b: Vec<String> = Vec::new();
    for o in s.objects.values().filter(|o| o.zone == Zone::Battlefield && !o.is_emblem) {
        let land = o.card_types.core_types.contains(&engine::types::card_type::CoreType::Land);
        let creature = o.card_types.core_types.contains(&engine::types::card_type::CoreType::Creature);
        let mut t = format!("{}{}", o.controller.0, o.name);
        if creature {
            t += &format!(" {}/{}", o.power(Reader::Outside).unwrap_or(0), o.toughness(Reader::Outside).unwrap_or(0));
        }
        if o.tapped && !land {
            t += " tapped";
        }
        if o.damage_marked(Reader::Outside) > 0 {
            t += &format!(" damage{}", o.damage_marked(Reader::Outside));
        }
        b.push(t);
    }
    b.sort();
    out + " | board " + &b.join(", ")
}

/// "attack NAME": pass to the opponent's next upkeep, attacking with NAME alone; the opponent blocks it with nothing, or with one creature.
struct Turn {
    card: engine::types::identifiers::ObjectId,
    from: u32,
}

struct Walk {
    turn: Option<Turn>,
    nodes: usize,
    cut: bool,
    leaves: BTreeSet<String>,
    problems: BTreeSet<String>,
}

fn walk(w: &mut Walk, mut s: GameState, depth: usize) {
    for _ in 0..90 {
        w.nodes += 1;
        if let Some(t) = &w.turn {
            let card = t.card;
            let options: Option<Vec<GameAction>> = match &s.waiting_for {
                WaitingFor::DeclareAttackers { valid_attacker_ids, .. } => {
                    let attacks = if valid_attacker_ids.contains(&card) { vec![(card, engine::game::combat::AttackTarget::Player(engine::types::player::PlayerId(1)))] } else { vec![] };
                    Some(vec![GameAction::DeclareAttackers { attacks, bands: vec![] }])
                }
                WaitingFor::DeclareBlockers { valid_blocker_ids, valid_block_targets, .. } => {
                    let mut v = vec![GameAction::DeclareBlockers { assignments: vec![] }];
                    v.extend(valid_blocker_ids.iter().filter(|b| valid_block_targets.get(b).is_some_and(|x| x.contains(&card))).map(|b| GameAction::DeclareBlockers { assignments: vec![(*b, card)] }));
                    Some(v)
                }
                WaitingFor::Priority { .. } if s.turn_number > t.from && s.stack.is_empty() => {
                    w.leaves.insert(summary(&s));
                    return;
                }
                WaitingFor::Priority { .. } => Some(vec![GameAction::PassPriority]),
                _ => None,
            };
            if let Some(options) = options {
                if options.len() == 1 {
                    if let Err(e) = apply_as_current_for_simulation(&mut s, options.into_iter().next().unwrap()) {
                        w.problems.insert(format!("refused: {e:?}").chars().take(120).collect());
                        return;
                    }
                } else {
                    for x in options {
                        let mut t = s.clone();
                        match apply_as_current_for_simulation(&mut t, x) {
                            Ok(_) => walk(w, t, depth + 1),
                            Err(e) => {
                                w.problems.insert(format!("block refused: {e:?}").chars().take(120).collect());
                            }
                        }
                    }
                    return;
                }
                continue;
            }
        }
        if w.nodes > NODES || depth > 14 {
            w.cut = true;
            return;
        }
        match &s.waiting_for {
            WaitingFor::GameOver { winner } => {
                w.leaves.insert(format!("over, winner {:?} | {}", winner.map(|p| p.0), summary(&s)));
                return;
            }
            WaitingFor::Priority { .. } if s.stack.is_empty() => {
                w.leaves.insert(summary(&s));
                return;
            }
            WaitingFor::Priority { .. } => {
                if let Err(e) = apply_as_current_for_simulation(&mut s, GameAction::PassPriority) {
                    w.problems.insert(format!("pass refused: {e:?}").chars().take(120).collect());
                    return;
                }
            }
            _ => {
                let mut a: Vec<GameAction> = legal_actions(&s).into_iter().filter(|a| !matches!(a, GameAction::CancelCast)).collect();
                if a.is_empty() {
                    w.problems.insert(format!("no answer at {:.60}", format!("{:?}", s.waiting_for)));
                    return;
                }
                if matches!(s.waiting_for, WaitingFor::ManaPayment { .. }) {
                    a.truncate(1);
                }
                if std::env::var_os("TRACE").is_some() {
                    eprintln!("{depth} {:.90} -> {} options, first {:.200}", format!("{:?}", s.waiting_for), a.len(), format!("{:?}", a.last()));
                }
                for x in a {
                    let mut t = s.clone();
                    match apply_as_current_for_simulation(&mut t, x) {
                        Ok(_) => walk(w, t, depth + 1),
                        Err(e) => {
                            w.problems.insert(format!("refused: {e:?}").chars().take(120).collect());
                        }
                    }
                }
                return;
            }
        }
    }
    w.cut = true;
}

fn one(cards: &CardPool, base: &Puzzle, place: &str, name: &str) -> String {
    let mut p = base.clone();
    if place == "hand" {
        p.me.hand.push(name.into());
    } else {
        p.me.battlefield.push(Card::Name(name.into()));
    }
    let s = match build(cards, &p, 5) {
        Ok((s, _)) => s,
        Err(e) => return serde_json::json!({"card": name, "place": place, "error": e}).to_string(),
    };
    let mut w = Walk { turn: None, nodes: 0, cut: false, leaves: BTreeSet::new(), problems: BTreeSet::new() };
    let mut plays = 0;
    if place == "attack" {
        let card = s.objects.values().filter(|o| o.zone == Zone::Battlefield && o.owner.0 == 0 && (o.name == name || name.starts_with(&format!("{} //", o.name)))).map(|o| o.id).max().expect("the card");
        w.turn = Some(Turn { card, from: s.turn_number });
        walk(&mut w, s, 0);
        return serde_json::json!({"card": name, "place": place, "plays": 0, "nodes": w.nodes, "cut": w.cut, "leaves": w.leaves, "problems": w.problems}).to_string();
    }
    for a in legal_actions(&s) {
        let id = match &a {
            GameAction::CastSpell { object_id, .. } | GameAction::PlayLand { object_id, .. } => *object_id,
            GameAction::ActivateAbility { source_id, .. } => *source_id,
            _ => continue,
        };
        if s.objects.get(&id).is_none_or(|o| o.name != name && !name.starts_with(&format!("{} //", o.name))) {
            continue;
        }
        plays += 1;
        let mut t = s.clone();
        match apply_as_current_for_simulation(&mut t, a) {
            Ok(_) => walk(&mut w, t, 0),
            Err(e) => {
                w.problems.insert(format!("play refused: {e:?}").chars().take(120).collect());
            }
        }
    }
    serde_json::json!({"card": name, "place": place, "plays": plays, "nodes": w.nodes, "cut": w.cut, "leaves": w.leaves, "problems": w.problems}).to_string()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let base: Puzzle = serde_json::from_str(&std::fs::read_to_string(&a[0]).unwrap()).unwrap();
    let list: Vec<(String, String)> = std::fs::read_to_string(&a[1]).unwrap().lines().filter_map(|l| l.split_once(' ')).map(|(p, n)| (p.into(), n.into())).collect();
    let root = std::path::PathBuf::from(std::env::var("PHASE_ROOT").unwrap_or_else(|_| "mtg/phase.nosync".into()));
    let cards = CardPool::load(&DataPaths::under(&root)).unwrap();
    let out = Mutex::new(std::fs::File::create(&a[2]).unwrap());
    let next = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..a[3].parse::<usize>().unwrap() {
            std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(sc, || loop {
                let Some((place, name)) = list.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                let line = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(&cards, &base, place, name))).unwrap_or_else(|_| serde_json::json!({"card": name, "place": place, "error": "panic"}).to_string());
                writeln!(out.lock().unwrap(), "{line}").unwrap();
            }).unwrap();
        }
    });
}

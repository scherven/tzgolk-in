//! Every result of playing one card in a fixed position, in Antikythera; same files as phase_outcomes.
//! aky-outcomes POSITION.json CARDS.txt OUT.jsonl
use antikythera_core::card::{CardPool, CardRef};
use antikythera_core::decision::{Choice, DecisionKind, StepResult};
use antikythera_core::engine::{Engine, PlayerSetup, Setup, SetupPermanent};
use antikythera_core::ids::{ObjId, PlayerId};
use antikythera_core::state::{GameState, ObjKind};
use antikythera_core::turn::Step;
use std::collections::BTreeSet;
use std::io::Write;
use std::sync::Arc;

const NODES: usize = 40000;

fn names(s: &GameState, ids: &[ObjId]) -> String {
    let mut v: Vec<&str> = ids.iter().filter(|i| s.obj(**i).is_some_and(|o| o.kind == ObjKind::Card)).map(|i| s.name_of(*i)).collect();
    v.sort_unstable();
    v.join(",")
}

fn summary(s: &GameState) -> String {
    let (a, b) = (s.player(PlayerId(0)), s.player(PlayerId(1)));
    let mut out = format!("life {} {}", a.life, b.life);
    for (p, x) in [a, b].into_iter().enumerate() {
        out += &format!(" | hand{p} {} | grave{p} {}", names(s, &x.hand), names(s, &x.graveyard));
    }
    let ex: Vec<ObjId> = a.exile.iter().chain(&b.exile).copied().collect();
    out += &format!(" | exile {}", names(s, &ex));
    let mut v: Vec<String> = Vec::new();
    for id in &s.battlefield {
        let (Some(o), Some(c)) = (s.obj(*id), s.characteristics(*id)) else { continue };
        let mut t = format!("{}{}", o.controller.0, s.name_of(*id));
        if c.is_creature() {
            t += &format!(" {}/{}", c.power(), c.toughness());
        }
        if o.tapped && !format!("{:?}", c.types).contains("Land") {
            t += " tapped";
        }
        if o.damage > 0 {
            t += &format!(" damage{}", o.damage);
        }
        v.push(t);
    }
    v.sort();
    out + " | board " + &v.join(", ")
}

/// See phase_outcomes.
#[derive(Clone, Copy)]
struct Turn {
    card: ObjId,
    from: u32,
}

#[derive(Default)]
struct Walk {
    turn: Option<Turn>,
    blocked: bool,
    nodes: usize,
    cut: bool,
    leaves: BTreeSet<String>,
    problems: BTreeSet<String>,
}

fn walk(w: &mut Walk, mut e: Engine, depth: usize) {
    for _ in 0..90 {
        w.nodes += 1;
        if w.nodes > NODES || depth > 14 {
            w.cut = true;
            return;
        }
        let d = match e.current() {
            StepResult::Over(r) => {
                w.leaves.insert(format!("over, {r:?} | {}", summary(e.state())));
                return;
            }
            StepResult::Decision(d) => d.clone(),
        };
        if matches!(d.kind, DecisionKind::PriorityAction) {
            if e.state().stack.is_empty() && w.turn.is_none_or(|t| e.state().turn_number > t.from) {
                w.leaves.insert(summary(e.state()));
                return;
            }
            let pass = d.options.iter().position(|c| matches!(c, Choice::Pass)).unwrap_or(0);
            if let Err(x) = e.step(pass as u32) {
                w.problems.insert(format!("{x:?}"));
                return;
            }
            continue;
        }
        let done = |c: &Choice| matches!(c, Choice::Done) || matches!(c, Choice::Attackers(v) if v.is_empty()) || matches!(c, Choice::Blocks(v) if v.is_empty());
        let only: Vec<usize> = match (w.turn, &d.kind) {
            (Some(t), DecisionKind::DeclareAttackers) => {
                let mine = d.options.iter().position(|c| matches!(c, Choice::AddAttacker(i) if *i == t.card) || matches!(c, Choice::Attackers(v) if v[..] == [t.card]));
                mine.or_else(|| d.options.iter().position(done)).into_iter().collect()
            }
            // One blocker at most: once one is chosen, only "done".
            (Some(_), DecisionKind::DeclareBlockers) => {
                let chosen = !d.options.iter().any(|c| matches!(c, Choice::Blocks(_))) && w.blocked;
                (0..d.options.len()).filter(|i| done(&d.options[*i]) || !chosen && matches!(&d.options[*i], Choice::AddBlock { .. }) || matches!(&d.options[*i], Choice::Blocks(v) if v.len() == 1)).collect()
            }
            _ => (0..d.options.len()).collect(),
        };
        if only.is_empty() {
            w.problems.insert(format!("no answer at {:?}: {:?}", d.kind, d.options).chars().take(160).collect());
        }
        for o in only {
            let was = w.blocked;
            w.blocked |= matches!(d.options[o], Choice::AddBlock { .. });
            let mut t = e.clone();
            match t.step(o as u32) {
                Ok(_) => walk(w, t, depth + 1),
                Err(x) => {
                    w.problems.insert(format!("{x:?}"));
                }
            }
            w.blocked = was;
        }
        return;
    }
    w.cut = true;
}

fn find(pool: &CardPool, n: &str) -> Option<CardRef> {
    pool.lookup(n).or_else(|| pool.lookup(n.split(" // ").next().unwrap_or(n)))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let pool = Arc::new(antikythera_dsl::builtin_pool());
    let p: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[0]).unwrap()).unwrap();
    let list = |side: &str, zone: &str| -> Vec<CardRef> { p[side][zone].as_array().into_iter().flatten().map(|n| find(&pool, n.as_str().unwrap()).unwrap_or_else(|| panic!("{n}"))).collect() };
    let side = |k: &str| PlayerSetup {
        life: p[k]["life"].as_i64().unwrap_or(20) as i32,
        library: list(k, "library"),
        hand: list(k, "hand"),
        battlefield: list(k, "battlefield").into_iter().map(SetupPermanent::new).collect(),
        graveyard: list(k, "graveyard"),
        ..Default::default()
    };
    let base = Setup { players: vec![side("me"), side("opp")], turn_number: p["turn"].as_u64().unwrap_or(5) as u32, active_player: PlayerId(0), step: Step::PrecombatMain, seed: 5, logging: false, opening_hand: false };
    let mut out = std::fs::File::create(&a[2]).unwrap();
    for l in std::fs::read_to_string(&a[1]).unwrap().lines() {
        let Some((place, name)) = l.split_once(' ') else { continue };
        let line = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let Some(c) = find(&pool, name) else { return serde_json::json!({"card": name, "place": place, "error": "no such card"}) };
            let mut s = base.clone();
            if place == "hand" { s.players[0].hand.push(c) } else { s.players[0].battlefield.push(SetupPermanent::new(c)) }
            let e = Engine::from_setup(pool.clone(), &s);
            let StepResult::Decision(d) = e.current().clone() else { return serde_json::json!({"card": name, "place": place, "error": "over at once"}) };
            let ids: Vec<String> = e.state().player(PlayerId(0)).hand.iter().chain(&e.state().battlefield).filter(|i| e.state().obj(**i).is_some_and(|o| o.def == c)).map(|i| format!("{i:?}")).collect();
            let mut w = Walk::default();
            let mut plays = 0;
            if place == "attack" {
                let Some(card) = e.state().battlefield.iter().copied().filter(|i| e.state().obj(*i).is_some_and(|o| o.def == c && o.controller == PlayerId(0))).max() else { return serde_json::json!({"card": name, "place": place, "error": "not on the battlefield"}) };
                w.turn = Some(Turn { card, from: e.state().turn_number });
                walk(&mut w, e, 0);
                return serde_json::json!({"card": name, "place": place, "plays": 0, "nodes": w.nodes, "cut": w.cut, "leaves": w.leaves, "problems": w.problems});
            }
            for (o, ch) in d.options.iter().enumerate() {
                let t = format!("{ch:?}");
                if ids.iter().any(|i| t.contains(i.as_str())) {
                    plays += 1;
                    let mut x = e.clone();
                    if x.step(o as u32).is_ok() {
                        walk(&mut w, x, 0);
                    }
                }
            }
            serde_json::json!({"card": name, "place": place, "plays": plays, "nodes": w.nodes, "cut": w.cut, "leaves": w.leaves, "problems": w.problems})
        }))
        .unwrap_or_else(|_| serde_json::json!({"card": name, "place": place, "error": "panic"}));
        writeln!(out, "{line}").unwrap();
    }
}

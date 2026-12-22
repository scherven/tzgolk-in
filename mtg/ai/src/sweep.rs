//! `mtg-play sweep`: the floor's verdict on any card, in standard positions.
//!
//! ```text
//! mtg-play sweep --cards NAMES.txt --out FILE.jsonl [--threads 8]
//!          [--mode cards|combat] [--walks 3] [--card-secs 20]
//! ```
//!
//! `cards`: each card is held in hand through a scripted pair of turns (my
//! main phases, my attack, their spells, their attack, end steps), then cast
//! and played on with, `walks` times. Every decision that is about the card
//! is judged ([`crate::floor`]). One line per card: the decisions, each with
//! the options, what the floor did to them and why, and for a play struck as
//! doing nothing or harmful what the engine's state shows it changed (`diff`:
//! the paths in the serialised [`GameState`] that differ after it resolved).
//!
//! `combat`: each creature or other permanent is put on either side of a
//! fight. Where the floor claims a sure kill, or that a block option is sure
//! death, or that an attack lets the counter-attack kill, the engine plays
//! every block to check it (`false` lists the claims it refutes).
//!
//! Running the same command again skips the cards already in the file.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use engine::ai_support::{legal_actions, AiDecisionContract, CandidateAction};
use engine::game::combat::AttackTarget;
use engine::game::engine::apply_as_current;
use engine::types::actions::GameAction;
use engine::types::card_type::CoreType;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::phase::Phase;
use engine::types::player::PlayerId;
use mtg_room::cards::{CardPool, DataPaths};
use mtg_room::obs::sample_world;
use mtg_room::puzzle::{build, Card, Puzzle, Side};
use mtg_room::trace::describe;
use phase_ai::auto_play::eligible_ai_decision;
use phase_ai::contest::settle_headless_contest;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use selfplay::cli::{die, Args};
use serde_json::{json, Value};

use crate::combat::{Declaration, To};
use crate::floor::{explore, judge, value, Why};

const ME: PlayerId = PlayerId(0);
const OPP: PlayerId = PlayerId(1);

fn names(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn on(v: &[&str]) -> Vec<Card> {
    v.iter().map(|s| Card::Name(s.to_string())).collect()
}

fn library() -> Vec<String> {
    let mut l = Vec::new();
    for (n, c) in [("Plains", 2), ("Island", 2), ("Swamp", 2), ("Mountain", 2), ("Forest", 4), ("Runeclaw Bear", 4), ("Shock", 4), ("Short Sword", 2), ("Giant Spider", 2)] {
        l.extend(std::iter::repeat_n(n.to_string(), c));
    }
    l
}

/// Both sides have a board, a hand and a graveyard, so nearly every cost can
/// be paid and nearly every target exists.
fn table(card: &str, life: i32) -> Puzzle {
    let lands = ["Plains", "Plains", "Island", "Island", "Swamp", "Swamp", "Mountain", "Mountain", "Forest", "Forest"];
    let mut mine = on(&lands);
    mine.extend(on(&["Runeclaw Bear", "Centaur Courser", "Short Sword", "Font of Fertility"]));
    let mut theirs = on(&["Mountain", "Mountain", "Forest", "Forest", "Forest", "Island"]);
    theirs.extend(on(&["Runeclaw Bear", "Air Elemental", "Short Sword", "Font of Fertility"]));
    let grave = names(&["Walking Corpse", "Divination", "Forest"]);
    Puzzle {
        name: card.to_string(),
        about: String::new(),
        turn: 9,
        active: String::new(),
        me: Side { life: Some(life), hand: vec![card.to_string(), "Giant Spider".into(), "Divination".into()], battlefield: mine, graveyard: grave.clone(), library: library() },
        opp: Side { life: Some(life), hand: names(&["Shock", "Giant Spider"]), battlefield: theirs, graveyard: grave, library: library() },
        goals: Vec::new(),
        until: 0,
        opp_agent: None,
    }
}

/// Where in the turn a decision is made.
fn place(s: &GameState) -> String {
    let who = if s.active_player == ME { "my" } else { "their" };
    let fight = s.combat.as_ref().map_or("", |c| if c.attackers.is_empty() { "" } else { "+attack" });
    let stack = match s.stack.last() {
        None => "",
        Some(e) if e.controller == ME => "+mystack",
        Some(_) => "+theirstack",
    };
    format!("{who} {:?}{fight}{stack}", s.phase)
}

/// The object an option is about, for the actions a player takes at priority.
fn about(a: &GameAction) -> Option<ObjectId> {
    match a {
        GameAction::PassPriority => None,
        GameAction::CastSpell { object_id, .. } | GameAction::PlayLand { object_id, .. } => Some(*object_id),
        GameAction::ActivateAbility { source_id, .. } => Some(*source_id),
        // Foretell, plot, crew, equip, morph...: the first object named.
        other => {
            let v = serde_json::to_value(other).ok()?;
            let d = v.get("data")?.as_object()?;
            ["object_id", "source_id", "card_id", "vehicle_id", "equipment_id", "permanent_id"].iter().find_map(|k| d.get(*k)?.as_u64()).map(|n| ObjectId(n as _))
        }
    }
}

/// Paths of `b` that differ from `a`, object ids replaced by the names in `s`.
fn diff(a: &Value, b: &Value, path: &str, out: &mut BTreeSet<String>) {
    if out.len() > 400 {
        return;
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys: BTreeSet<&String> = x.keys().chain(y.keys()).collect();
            for k in keys {
                let step = if !k.is_empty() && k.chars().all(|c| c.is_ascii_digit()) { "*" } else { k };
                match (x.get(k), y.get(k)) {
                    (Some(p), Some(q)) => diff(p, q, &format!("{path}.{step}"), out),
                    _ => {
                        out.insert(format!("{path}.{step}+-"));
                    }
                }
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                out.insert(format!("{path}[len {}]", if y.len() > x.len() { "+" } else { "-" }));
            } else {
                for (p, q) in x.iter().zip(y) {
                    diff(p, q, &format!("{path}[]"), out);
                }
            }
        }
        _ if a != b => {
            out.insert(path.to_string());
        }
        _ => {}
    }
}

/// What the state shows after `a` resolved, each choice on the way answered
/// with its first option that isn't cancelling.
fn changed(s: &GameState, a: &GameAction) -> Vec<String> {
    let mut c = s.clone();
    if apply_as_current(&mut c, a.clone()).is_err() {
        return Vec::new();
    }
    for _ in 0..40 {
        match &c.waiting_for {
            WaitingFor::GameOver { .. } => break,
            WaitingFor::Priority { .. } if c.stack.is_empty() => break,
            WaitingFor::Priority { .. } => {
                if apply_as_current(&mut c, GameAction::PassPriority).is_err() {
                    break;
                }
            }
            _ => {
                let Some(a) = legal_actions(&c).into_iter().find(|a| !matches!(a, GameAction::CancelCast)) else { break };
                if apply_as_current(&mut c, a).is_err() {
                    break;
                }
            }
        }
    }
    let (Ok(x), Ok(y)) = (serde_json::to_value(s), serde_json::to_value(&c)) else { return Vec::new() };
    let mut out = BTreeSet::new();
    diff(&x, &y, "", &mut out);
    out.into_iter().collect()
}

struct Log {
    rows: Vec<Value>,
    /// Kinds of strike already explained by a diff.
    explained: HashSet<String>,
}

impl Log {
    /// Judge the options about the card (and passing) and write down the verdict.
    fn judge(&mut self, s: &GameState, w: &GameState, options: &[CandidateAction]) -> Vec<bool> {
        let v = judge(w, ME, options, None);
        let kind = short(&s.waiting_for);
        let now = value(w, ME);
        let mut rows = Vec::new();
        for (i, c) in options.iter().enumerate() {
            let what = describe(s, &c.action);
            let mark = match v.why(i) {
                None => String::new(),
                Some((true, w)) => format!("forced {}", w.name()),
                Some((false, w)) if v.is_struck(i) => format!("struck {}", w.name()),
                Some((false, w)) => format!("against {}", w.name()),
            };
            let mut row = json!([what, mark]);
            let struck = v.forced.is_none() && v.why(i).is_some();
            if struck && matches!(v.why(i), Some((_, Why::Nothing | Why::Harmful))) {
                let skip = match &c.action {
                    GameAction::CastSpell { object_id, .. } => (*object_id, true),
                    GameAction::ActivateAbility { source_id, .. } => (*source_id, false),
                    _ => (ObjectId(u64::MAX), false),
                };
                if let Some(o) = explore(w, ME, &c.action, skip.0, skip.1, 48) {
                    row.as_array_mut().unwrap().push(json!([now, o.board, o.best]));
                }
                if self.explained.insert(format!("{kind} {what} {mark}")) {
                    row.as_array_mut().unwrap().push(json!(changed(w, &c.action)));
                }
            }
            rows.push(row);
        }
        self.rows.push(json!({"at": place(s), "wait": kind, "opts": rows}));
        (0..options.len()).map(|i| v.forced.map_or(!v.is_struck(i), |f| f.0 == i)).collect()
    }
}

fn short(w: &WaitingFor) -> String {
    format!("{w:?}").chars().take_while(|c| c.is_alphanumeric()).collect()
}

fn attackers(a: &GameAction) -> usize {
    match a {
        GameAction::DeclareAttackers { attacks, .. } => attacks.len(),
        GameAction::DeclareBlockers { assignments } => usize::from(!assignments.is_empty()),
        _ => 0,
    }
}

/// Play the script. `cast`: play the card when possible (the walk's seed),
/// else hold it.
fn drive(mut s: GameState, card: &str, cast: Option<u64>, log: &mut Log, until: Instant) {
    let players = [ME, OPP].into_iter().collect();
    let mut rng = ChaCha8Rng::seed_from_u64(cast.unwrap_or(0));
    let is_card = |s: &GameState, id: ObjectId| s.objects.get(&id).is_some_and(|o| o.owner == ME && (o.name == card || card.split(" // ").any(|f| f == o.name)));
    let end = s.turn_number + 2;
    let (mut used, mut their_casts): (Vec<String>, u32) = (Vec::new(), 0);
    let mut played = false;
    let mut same = 0;
    let mut last = 0;
    for _ in 0..600 {
        if s.turn_number > end || Instant::now() > until || matches!(s.waiting_for, WaitingFor::GameOver { .. }) {
            return;
        }
        // The same turn for too long: a loop.
        same = if s.turn_number == last { same + 1 } else { 0 };
        last = s.turn_number;
        if same > 250 {
            return;
        }
        let Some((owner, actor)) = eligible_ai_decision(&s, &players) else {
            if settle_headless_contest(&mut s, &players, &mut rng) {
                continue;
            }
            return;
        };
        let options = AiDecisionContract::issue(&s, owner).candidates;
        if options.is_empty() {
            return;
        }
        let priority = matches!(s.waiting_for, WaitingFor::Priority { .. });
        let pass = options.iter().position(|c| matches!(c.action, GameAction::PassPriority));
        let k = if actor == OPP {
            if priority {
                let main = s.active_player == OPP && s.phase == Phase::PreCombatMain && s.stack.is_empty();
                let spell = options.iter().position(|c| matches!(c.action, GameAction::CastSpell { .. })).filter(|_| main && their_casts < 2);
                if spell.is_some() {
                    their_casts += 1;
                }
                spell.or(pass).unwrap_or(0)
            } else {
                (0..options.len()).max_by_key(|&i| (attackers(&options[i].action), std::cmp::Reverse(i))).unwrap_or(0)
            }
        } else if priority {
            let mut list: Vec<usize> = (0..options.len()).filter(|&i| about(&options[i].action).is_some_and(|id| is_card(&s, id))).collect();
            if list.is_empty() {
                pass.unwrap_or(0)
            } else {
                list.extend(pass);
                let these: Vec<CandidateAction> = list.iter().map(|&i| options[i].clone()).collect();
                let open = log.judge(&s, &sample_world(&s, ME), &these);
                let new = |i: &usize| {
                    let what = describe(&s, &these[*i].action);
                    Some(list[*i]) != pass && !used.contains(&what)
                };
                // Play it when the walk says so: what the floor leaves first.
                let mut go: Vec<usize> = (0..these.len()).filter(new).collect();
                if go.iter().any(|&i| open[i]) {
                    go.retain(|&i| open[i]);
                }
                if cast.is_some() && !go.is_empty() && (!played || rng.random_bool(0.6)) {
                    let i = go[rng.random_range(0..go.len())];
                    used.push(describe(&s, &these[i].action));
                    played = true;
                    list[i]
                } else {
                    pass.unwrap_or(list[0])
                }
            }
        } else if matches!(s.waiting_for, WaitingFor::DeclareAttackers { .. } | WaitingFor::DeclareBlockers { .. }) {
            (0..options.len()).max_by_key(|&i| (attackers(&options[i].action), std::cmp::Reverse(i))).unwrap_or(0)
        } else if options.len() > 1 && played && options.len() <= 40 {
            let open = log.judge(&s, &sample_world(&s, ME), &options);
            let open: Vec<usize> = (0..options.len()).filter(|&i| open[i]).collect();
            open[rng.random_range(0..open.len())]
        } else {
            0
        };
        if apply_as_current(&mut s, options[k].action.clone()).is_err() {
            // Refused: anything that isn't.
            let ok = options.iter().enumerate().filter(|(i, _)| *i != k).any(|(_, c)| {
                let mut t = s.clone();
                let ok = apply_as_current(&mut t, c.action.clone()).is_ok();
                if ok {
                    s = t;
                }
                ok
            });
            if !ok {
                return;
            }
        }
    }
}

fn sweep_card(cards: &CardPool, name: &str, walks: u64, secs: u64) -> Value {
    let mut log = Log { rows: Vec::new(), explained: HashSet::new() };
    let mut errors = Vec::new();
    let t = Instant::now();
    for life in [20, 5] {
        for walk in 0..=walks {
            // Low life matters for what a card is worth, less for its choices.
            if life == 5 && walk > 1 {
                continue;
            }
            match build(cards, &table(name, life), 7 + walk) {
                Ok((s, _)) => drive(s, name, (walk > 0).then_some(walk), &mut log, t + std::time::Duration::from_secs(secs)),
                Err(e) => errors.push(e),
            }
        }
    }
    json!({"card": name, "rows": log.rows, "errors": errors, "secs": t.elapsed().as_secs_f32()})
}

// ── combat claims checked by the engine ─────────────────────────────────────

/// Play `s` on until the fight is over or `turn` has passed; every choice of
/// `free`'s player is explored, the rest take their first option. True if
/// some line ends with `want`.
fn some_line(s: &GameState, turn: u32, free: PlayerId, budget: &mut u32, want: &dyn Fn(&GameState) -> bool) -> Option<bool> {
    let mut s = s.clone();
    let players = [ME, OPP].into_iter().collect();
    for _ in 0..200 {
        let over = matches!(s.waiting_for, WaitingFor::GameOver { .. });
        let done = s.combat.is_none() && s.stack.is_empty() && !matches!(s.phase, Phase::DeclareAttackers | Phase::DeclareBlockers | Phase::CombatDamage | Phase::BeginCombat);
        if over || s.turn_number > turn || (s.turn_number == turn && done && matches!(s.phase, Phase::EndCombat | Phase::PostCombatMain | Phase::End)) {
            return Some(want(&s));
        }
        let (owner, actor) = eligible_ai_decision(&s, &players)?;
        if let Some(d) = Declaration::start(&s, actor).filter(|d| d.is_block()) {
            if actor == free {
                // Every set of blocks.
                let mut open = vec![d];
                let mut any = false;
                while let Some(d) = open.pop() {
                    for k in 0..d.options().len() {
                        let mut e = d.clone();
                        if e.choose(k) {
                            open.push(e);
                            continue;
                        }
                        if *budget == 0 {
                            return None;
                        }
                        *budget -= 1;
                        let mut t = s.clone();
                        if apply_as_current(&mut t, e.finish(&s)).is_err() {
                            continue;
                        }
                        any = true;
                        if some_line(&t, turn, free, budget, want)? {
                            return Some(true);
                        }
                    }
                }
                if any {
                    return Some(false);
                }
            }
        }
        let options = AiDecisionContract::issue(&s, owner).candidates;
        let pass = options.iter().position(|c| matches!(c.action, GameAction::PassPriority));
        let k = match (&s.waiting_for, pass) {
            (_, Some(p)) => p,
            // The other side attacks with everything and doesn't block.
            (WaitingFor::DeclareAttackers { .. }, _) => (0..options.len()).max_by_key(|&i| attackers(&options[i].action))?,
            (WaitingFor::DeclareBlockers { .. }, _) => (0..options.len()).min_by_key(|&i| attackers(&options[i].action))?,
            _ => 0,
        };
        apply_as_current(&mut s, options.get(k)?.action.clone()).ok()?;
    }
    None
}

fn life_of(s: &GameState, p: PlayerId) -> i32 {
    s.players.iter().find(|x| x.id == p).map_or(0, |x| x.life)
}

fn lost(s: &GameState, p: PlayerId) -> bool {
    matches!(&s.waiting_for, WaitingFor::GameOver { winner } if *winner != Some(p)) || life_of(s, p) <= 0
}

/// Pass on to `p`'s declaration of the wanted kind.
fn until_declare(s: &mut GameState, p: PlayerId, block: bool) -> bool {
    let players = [ME, OPP].into_iter().collect();
    for _ in 0..120 {
        match &s.waiting_for {
            WaitingFor::DeclareAttackers { player, .. } if !block && *player == p => return true,
            WaitingFor::DeclareBlockers { player, .. } if block && *player == p => return true,
            WaitingFor::GameOver { .. } => return false,
            _ => {}
        }
        let Some((owner, _)) = eligible_ai_decision(s, &players) else { return false };
        let options = AiDecisionContract::issue(s, owner).candidates;
        let Some(k) = options
            .iter()
            .position(|c| matches!(c.action, GameAction::PassPriority))
            .or_else(|| (0..options.len()).max_by_key(|&i| attackers(&options[i].action)))
        else {
            return false;
        };
        if apply_as_current(s, options[k].action.clone()).is_err() {
            return false;
        }
    }
    false
}

fn combat_card(cards: &CardPool, name: &str) -> Value {
    let (mut claims, mut wrong, mut errors) = (BTreeMap::<&str, u32>::new(), Vec::new(), Vec::new());
    let t = Instant::now();
    let lands = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let side = |extra: &[&str]| Side { life: Some(20), hand: Vec::new(), battlefield: on(&[&lands[..], extra].concat()), graveyard: Vec::new(), library: library() };
    // The card beside my attackers, then beside theirs.
    for mine in [true, false] {
        let (a, b): (Vec<&str>, Vec<&str>) =
            if mine { (vec![name, "Centaur Courser"], vec!["Runeclaw Bear", "Giant Spider"]) } else { (vec!["Centaur Courser", "Runeclaw Bear"], vec![name, "Runeclaw Bear"]) };
        let position = |my_life: i32, opp_life: i32, theirs: bool| -> Result<GameState, String> {
            let p = Puzzle {
                name: name.into(), about: String::new(), turn: 9, active: if theirs { "opp".into() } else { String::new() }, me: Side { life: Some(my_life), ..side(&a) },
                opp: Side { life: Some(opp_life), ..side(&b) }, goals: Vec::new(), until: 0, opp_agent: None,
            };
            build(cards, &p, 7).map(|x| x.0)
        };
        let label = if mine { "mine" } else { "theirs" };
        // A sure kill: at the highest life the floor still claims it.
        for life in (1..=16).rev() {
            let mut s = match position(20, life, false) {
                Ok(s) => s,
                Err(e) => {
                    errors.push(e);
                    break;
                }
            };
            if !until_declare(&mut s, ME, false) {
                break;
            }
            let Some(d) = Declaration::start(&s, ME) else { break };
            if !crate::floor::lethal_from(&d) {
                continue;
            }
            *claims.entry("lethal").or_default() += 1;
            let mut e = d.clone();
            loop {
                let j = e.options().iter().position(|t| matches!(t, To::Attack(AttackTarget::Player(_)))).unwrap_or(0);
                if !e.choose(j) {
                    break;
                }
            }
            let turn = s.turn_number;
            let mut c = s.clone();
            if apply_as_current(&mut c, e.finish(&s)).is_ok() {
                match some_line(&c, turn, OPP, &mut 400, &|s| !lost(s, OPP)) {
                    Some(true) => {
                        let fact = judge(&s, ME, &d.candidates(), Some(&d)).forced.is_some();
                        wrong.push(json!(["lethal", label, life, if fact { "fact" } else { "advice" }]));
                    }
                    None => *claims.entry("lethal?").or_default() += 1,
                    _ => {}
                }
            }
            break;
        }
        // Their attack on me: an option struck because it is sure death.
        for life in 1..=12 {
            let Ok(mut s) = position(life, 20, true) else { break };
            if !until_declare(&mut s, ME, true) {
                break;
            }
            let Some(d) = Declaration::start(&s, ME) else { break };
            let v = judge(&s, ME, &d.candidates(), Some(&d));
            let struck: Vec<usize> = v.struck.iter().chain(&v.leans).filter(|x| x.1 == Why::Survive).map(|x| x.0).collect();
            if struck.is_empty() {
                continue;
            }
            *claims.entry("survive").or_default() += 1;
            let turn = s.turn_number;
            for k in struck {
                // Every way to finish the declaration from here.
                let mut open = vec![(d.clone(), k)];
                let mut lives = false;
                while let Some((d, k)) = open.pop() {
                    let mut e = d.clone();
                    if e.choose(k) {
                        open.extend((0..e.options().len()).map(|j| (e.clone(), j)));
                        continue;
                    }
                    let mut c = s.clone();
                    if apply_as_current(&mut c, e.finish(&s)).is_ok() && some_line(&c, turn, ME, &mut 60, &|s| !lost(s, ME)) == Some(true) {
                        lives = true;
                        break;
                    }
                }
                if lives {
                    let kind = if v.is_struck(k) { "fact" } else { "advice" };
                    wrong.push(json!(["survive", label, life, kind, format!("{:?}", d.options()[k]).chars().take(24).collect::<String>()]));
                }
            }
        }
        // The counter-attack: an attack struck though I can live through it.
        for life in 1..=12 {
            let Ok(mut s) = position(life, 20, false) else { break };
            if !until_declare(&mut s, ME, false) {
                break;
            }
            let Some(d) = Declaration::start(&s, ME) else { break };
            let v = judge(&s, ME, &d.candidates(), Some(&d));
            let struck: Vec<usize> = v.leans.iter().filter(|x| x.1 == Why::SwingBack).map(|x| x.0).collect();
            if struck.is_empty() {
                continue;
            }
            *claims.entry("swing_back").or_default() += 1;
            let turn = s.turn_number + 1;
            for k in struck {
                let mut e = d.clone();
                let mut more = e.choose(k);
                while more {
                    more = e.choose(0);
                }
                let mut c = s.clone();
                if apply_as_current(&mut c, e.finish(&s)).is_err() {
                    continue;
                }
                if some_line(&c, turn, ME, &mut 200, &|s| !lost(s, ME)) == Some(true) {
                    wrong.push(json!(["swing_back", label, life]));
                }
            }
        }
    }
    json!({"card": name, "claims": claims, "false": wrong, "errors": errors, "secs": t.elapsed().as_secs_f32()})
}

pub fn main(args: &[String]) {
    let a = Args::parse(args);
    let phase = std::env::var("MTG_PHASE").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../phase.nosync"));
    let cards = Arc::new(CardPool::load(&DataPaths::under(&phase)).unwrap_or_else(|e| die(&e)));
    let mode = a.get("mode").unwrap_or("cards").to_string();
    let (threads, walks, secs): (usize, u64, u64) = (a.num("threads", 8), a.num("walks", 3), a.num("card-secs", 20));
    let list: Vec<String> = std::fs::read_to_string(a.req("cards")).unwrap_or_else(|e| die(&e.to_string())).lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    let out = std::path::PathBuf::from(a.req("out"));
    let old = std::fs::read_to_string(&out).unwrap_or_default();
    let rows: Vec<(&str, Value)> = old.lines().filter_map(|l| Some((l, serde_json::from_str(l).ok()?))).collect();
    let done: HashSet<String> = rows.iter().filter_map(|r| r.1["card"].as_str().map(String::from)).collect();
    let tmp = out.with_extension("tmp");
    std::fs::write(&tmp, rows.iter().map(|r| format!("{}\n", r.0)).collect::<String>()).and_then(|_| std::fs::rename(&tmp, &out)).unwrap_or_else(|e| die(&e.to_string()));
    let file = Mutex::new(std::fs::OpenOptions::new().append(true).open(&out).unwrap_or_else(|e| die(&e.to_string())));
    let next = AtomicUsize::new(0);
    std::panic::set_hook(Box::new(|_| {}));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let work = || loop {
                let Some(name) = list.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                if done.contains(name) {
                    continue;
                }
                let supported = cards.is_supported(name);
                let face = name.split(" // ").next().unwrap_or(name);
                let Some(f) = cards.db.get_face_by_name(face) else {
                    continue;
                };
                let permanent = !f.card_type.core_types.iter().any(|t| matches!(t, CoreType::Instant | CoreType::Sorcery | CoreType::Land));
                if mode == "combat" && !permanent {
                    continue;
                }
                let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| if mode == "combat" { combat_card(&cards, face) } else { sweep_card(&cards, face, walks, secs) }));
                let mut v = got.unwrap_or_else(|_| json!({"card": face, "panic": true}));
                v["card"] = json!(name);
                v["supported"] = json!(supported);
                let mut f = file.lock().unwrap();
                writeln!(f, "{v}").and_then(|_| f.flush()).unwrap_or_else(|e| die(&e.to_string()));
            };
            std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(scope, work).expect("spawn");
        }
    });
}

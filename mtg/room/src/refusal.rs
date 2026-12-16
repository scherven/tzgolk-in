//! Actions the engine offered and then refused.
//!
//! phase's decision contract sometimes lists a candidate that the engine
//! rejects when it is applied (an engine bug: the candidate generator and the
//! rules disagree). The room and the training layer strike such a candidate
//! and let the seat decide again, so play goes on; every strike is recorded
//! here so the bugs can be found and fixed after a run. See `room refusals`.

use std::collections::BTreeMap;

use engine::types::actions::GameAction;
use engine::types::game_state::GameState;
use engine::types::identifiers::ObjectId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Refusal {
    /// Where it happened: "room", "play", ... (free text).
    #[serde(default)]
    pub source: String,
    /// Game seed (room game seed or training deal).
    #[serde(default)]
    pub seed: u64,
    pub turn: u32,
    /// The kind of decision (the `WaitingFor` variant).
    pub waiting: String,
    /// Cards behind the decision: what is being cast or activated or paid
    /// for, then the objects the refused action names.
    pub cards: Vec<String>,
    /// The refused action, with object ids replaced by card names.
    pub action: String,
    /// The rejection at the decision-contract boundary.
    pub error: String,
    /// The engine's own error for the same action (the boundary hides it).
    #[serde(default)]
    pub engine: String,
}

/// The engine's own error for `action` (applied to a copy of `state`).
pub fn engine_error(state: &GameState, action: &GameAction) -> String {
    let mut copy = state.clone();
    match engine::game::engine::apply_as_current(&mut copy, action.clone()) {
        Ok(_) => "accepted when applied directly".to_string(),
        Err(e) => {
            let mut text = format!("{e:?}");
            text.truncate(300);
            text
        }
    }
}

impl Refusal {
    pub fn new(source: &str, seed: u64, state: &GameState, action: &GameAction, error: String) -> Refusal {
        let waiting = format!("{:?}", state.waiting_for);
        let waiting: String = waiting.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let mut ids = Vec::new();
        if let Ok(v) = serde_json::to_value(&state.waiting_for) {
            source_ids(&v, &mut ids);
        }
        if let Ok(v) = serde_json::to_value(action) {
            source_ids(&v, &mut ids);
            if ids.is_empty() {
                // No object_id/source_id (e.g. CrewVehicle's vehicle_id): any id the action names.
                any_ids(&v, &mut ids);
            }
        }
        let mut cards: Vec<String> = Vec::new();
        for id in ids {
            let name = crate::trace::name_of(state, ObjectId(id as _));
            if !cards.contains(&name) {
                cards.push(name);
            }
        }
        Refusal {
            source: source.to_string(),
            seed,
            turn: state.turn_number,
            waiting,
            cards,
            action: crate::trace::describe(state, action),
            engine: engine_error(state, action),
            error,
        }
    }

    /// Grouping key for reports: decision kind and the first card.
    pub fn key(&self) -> String {
        format!("{} | {}", self.waiting, self.cards.first().map(String::as_str).unwrap_or("-"))
    }
}

/// Ids under `object_id` / `source_id` keys (the spell or ability behind a
/// prompt; not the long `choices` lists).
fn source_ids(v: &serde_json::Value, out: &mut Vec<u64>) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, x) in map {
                if k == "object_id" || k == "source_id" {
                    if let Some(id) = x.as_u64() {
                        out.push(id);
                    }
                } else if k != "choices" {
                    source_ids(x, out);
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|x| source_ids(x, out)),
        _ => {}
    }
}

fn any_ids(v: &serde_json::Value, out: &mut Vec<u64>) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, x) in map {
                if k.ends_with("_id") {
                    if let Some(id) = x.as_u64() {
                        out.push(id);
                    }
                } else {
                    any_ids(x, out);
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|x| any_ids(x, out)),
        _ => {}
    }
}

/// One row per (decision kind, card): count, games touched, and an example.
#[derive(Debug, Serialize)]
pub struct RefusalRow {
    pub key: String,
    pub count: u64,
    pub games: u64,
    pub example_action: String,
    pub example_error: String,
}

pub fn summarize<'a>(refusals: impl IntoIterator<Item = &'a Refusal>) -> Vec<RefusalRow> {
    let mut rows: BTreeMap<String, (u64, std::collections::BTreeSet<(String, u64)>, &'a Refusal)> = BTreeMap::new();
    for r in refusals {
        let e = rows.entry(r.key()).or_insert((0, Default::default(), r));
        e.0 += 1;
        e.1.insert((r.source.clone(), r.seed));
    }
    let mut out: Vec<RefusalRow> = rows
        .into_iter()
        .map(|(key, (count, games, r))| RefusalRow {
            key,
            count,
            games: games.len() as u64,
            example_action: r.action.clone(),
            example_error: if r.engine.is_empty() { r.error.chars().take(160).collect() } else { r.engine.chars().take(200).collect() },
        })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count));
    out
}

pub fn print_rows(rows: &[RefusalRow]) {
    if rows.is_empty() {
        println!("refusals: none");
        return;
    }
    println!("refusals (decision | card: count, games):");
    for r in rows {
        println!("  {:6} {:5}g  {}", r.count, r.games, r.key);
        println!("                 e.g. {}  →  {}", r.example_action, r.example_error);
    }
}

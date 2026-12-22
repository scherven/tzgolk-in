//! Traces for the viewer: a board snapshot and readable candidate list at
//! every game decision. Only recorded when a room runs with `trace = true`
//! (`room trace`), since a traced room is ~100x larger than a training record.
//!
//! The snapshot is the full board (both hands included): the viewer is an
//! analyst's tool. What the deciding seat could see is marked per object
//! (`hidden_from_actor`), so the viewer can show the agent's view too.

use engine::game::object_reads::Reader;
use engine::ai_support::CandidateAction;
use engine::types::actions::GameAction;
use engine::types::game_state::GameState;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceStep {
    pub turn: u32,
    pub phase: String,
    pub active: u8,
    /// What phase is waiting for, abbreviated.
    pub waiting: String,
    pub players: [PlayerSnap; 2],
    pub battlefield: Vec<ObjectSnap>,
    pub stack: Vec<String>,
    /// Readable candidate list, in contract order (matches `Decision::w`).
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayerSnap {
    pub life: i32,
    pub library: usize,
    pub hand: Vec<String>,
    pub graveyard: Vec<String>,
    pub exile: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectSnap {
    pub id: u64,
    pub name: String,
    pub controller: u8,
    pub tapped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pt: Option<(i32, i32)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loyalty: Option<u32>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub damage: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub counters: Vec<(String, u32)>,
    pub token: bool,
    pub face_down: bool,
    /// Card types, e.g. "Artifact Creature" (empty in older traces).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub types: String,
    /// The permanent this Aura / Equipment is attached to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attached_to: Option<u64>,
    /// In combat: attacking, and the attackers this creature blocks.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attacking: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocking: Vec<u64>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

pub(crate) fn name_of(state: &GameState, id: engine::types::identifiers::ObjectId) -> String {
    state
        .objects
        .get(&id)
        .map_or_else(|| format!("#{}", id.0), |o| o.name.clone())
}

pub fn snapshot(state: &GameState, candidates: &[CandidateAction]) -> TraceStep {
    let mut players: [PlayerSnap; 2] = Default::default();
    for (p, snap) in players.iter_mut().enumerate() {
        if let Some(player) = state.players.iter().find(|pl| pl.id == PlayerId(p as u8)) {
            snap.life = player.life;
            snap.library = player.library.len();
            snap.hand = player.hand.iter().map(|&id| name_of(state, id)).collect();
            snap.graveyard = player.graveyard.iter().map(|&id| name_of(state, id)).collect();
        }
    }
    let mut battlefield = Vec::new();
    for object in state.objects.values() {
        match object.zone {
            Zone::Battlefield => battlefield.push(ObjectSnap {
                types: object.card_types.core_types.iter().map(|t| format!("{t:?}")).collect::<Vec<_>>().join(" "),
                attached_to: match object.attached_to {
                    Some(engine::game::game_object::AttachTarget::Object(id)) => Some(id.0 as u64),
                    _ => None,
                },
                attacking: state.combat.as_ref().is_some_and(|c| c.attackers.iter().any(|a| a.object_id == object.id)),
                blocking: state
                    .combat
                    .as_ref()
                    .and_then(|c| c.blocker_to_attacker.get(&object.id))
                    .map(|v| v.iter().map(|a| a.0 as u64).collect())
                    .unwrap_or_default(),
                id: object.id.0 as u64,
                name: object.name.clone(),
                controller: object.controller.0,
                tapped: object.tapped,
                pt: object.power(Reader::Outside).zip(object.toughness(Reader::Outside)),
                loyalty: object.loyalty(Reader::Outside),
                damage: object.damage_marked(Reader::Outside),
                counters: object
                    .counters(Reader::Outside)
                    .iter()
                    .map(|(k, v)| (format!("{k:?}"), *v))
                    .collect(),
                token: object.is_token,
                face_down: object.face_down,
            }),
            Zone::Exile if (object.owner.0 as usize) < 2 => {
                players[object.owner.0 as usize].exile.push(object.name.clone())
            }
            _ => {}
        }
    }
    battlefield.sort_by_key(|o| (o.controller, o.id));
    let stack = state
        .stack
        .iter()
        .map(|entry| format!("{} (P{})", name_of(state, entry.source_id), entry.controller.0))
        .collect();
    TraceStep {
        turn: state.turn_number,
        phase: format!("{:?}", state.phase),
        active: state.active_player.0,
        waiting: abbreviate(&format!("{:?}", state.waiting_for), 120),
        players,
        battlefield,
        stack,
        options: candidates.iter().map(|c| describe(state, &c.action)).collect(),
    }
}

/// "CastSpell: Lightning Bolt → Grizzly Bears". The variant name plus the
/// action's fields, with every object id replaced by that object's name.
pub fn describe(state: &GameState, action: &GameAction) -> String {
    let kind: &'static str = action.into();
    let Ok(value) = serde_json::to_value(action) else {
        return kind.to_string();
    };
    let Some(data) = value.get("data") else {
        return kind.to_string();
    };
    let mut parts = Vec::new();
    render(state, None, data, &mut parts);
    if parts.is_empty() {
        kind.to_string()
    } else {
        abbreviate(&format!("{kind}: {}", parts.join(", ")), 200)
    }
}

fn render(state: &GameState, key: Option<&str>, value: &serde_json::Value, out: &mut Vec<String>) {
    use serde_json::Value;
    let is_id_key = key.is_some_and(|k| k.ends_with("id") || k.ends_with("ids") || k.ends_with("_id") || k == "targets");
    match value {
        Value::Null => {}
        Value::Number(n) if is_id_key => {
            if let Some(id) = n.as_u64() {
                out.push(name_of(state, engine::types::identifiers::ObjectId(id as _)));
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                render(state, Some(k), v, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                render(state, key, item, out);
            }
        }
        other => {
            let text = match other {
                Value::String(s) => s.clone(),
                v => v.to_string(),
            };
            match key {
                Some(k) => out.push(format!("{k}={text}")),
                None => out.push(text),
            }
        }
    }
}

fn abbreviate(text: &str, max: usize) -> String {
    if text.len() <= max {
        text.to_string()
    } else {
        let mut end = max;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}…", &text[..end])
    }
}

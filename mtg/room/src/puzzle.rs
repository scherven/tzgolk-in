//! Puzzles and fixed-deck games, traced for the viewer.
//!
//! A puzzle is a position (who is active, the turn, each side's life, hand
//! and battlefield) and goals graded on the outcome, not on one line of play:
//! `win` (the seat under test wins before the turn limit), `survive`, `land`
//! (it played a land), `cast:NAME` (NAME left its hand), `keep:NAME` (NAME is
//! still in its hand), `kill:NAME` (the opponent's NAME is off the
//! battlefield), `alive:NAME` (its own NAME is on the battlefield),
//! `pt:NAME:P/T` (its own NAME has that power and toughness), `open:A|B` (a
//! decision the floor left open offered options naming A and B), `open-at:W`
//! (a decision left open while the engine waited for W). Sides may
//! also start with cards in the graveyard.
//!
//! The position is set up from a real game: both decks hold the puzzle's
//! cards plus filler basics, the game is started and played to the first
//! main phase (play first, keep), then cards are moved between zones, life
//! and turn set, and creatures on the battlefield made able to attack.
//!
//! `room puzzles` plays each puzzle with the agent under test in seat 0;
//! `room games` plays games between two agents on fixed decks. Both write room
//! event files (one event per puzzle, or per game) the viewer opens.

use std::collections::HashMap;

use engine::ai_support::legal_actions;
use engine::game::engine::apply_as_current;
use engine::types::actions::DebugAction;
use engine::types::actions::{GameAction, MulliganChoice};
use engine::types::card_type::CoreType;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::phase::Phase;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use serde::{Deserialize, Serialize};

use crate::cards::CardPool;
use crate::game::{EndReason, GameRecord};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Card {
    Name(String),
    Full { name: String, #[serde(default)] tapped: bool },
}

impl Card {
    pub fn name(&self) -> &str {
        match self {
            Card::Name(n) | Card::Full { name: n, .. } => n,
        }
    }
    pub fn tapped(&self) -> bool {
        matches!(self, Card::Full { tapped: true, .. })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Side {
    #[serde(default)]
    pub life: Option<i32>,
    #[serde(default)]
    pub hand: Vec<String>,
    #[serde(default)]
    pub battlefield: Vec<Card>,
    #[serde(default)]
    pub graveyard: Vec<String>,
    /// Library filler (default: 20 basics of the side's first basic on the battlefield, else Plains).
    #[serde(default)]
    pub library: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Puzzle {
    pub name: String,
    #[serde(default)]
    pub about: String,
    #[serde(default = "default_turn")]
    pub turn: u32,
    /// "opp" if the opponent is the active player.
    #[serde(default)]
    pub active: String,
    #[serde(default)]
    pub me: Side,
    #[serde(default)]
    pub opp: Side,
    pub goals: Vec<String>,
    /// Turns after the start turn to play (0: stop at the end of this turn).
    #[serde(default)]
    pub until: u32,
    /// The opponent's agent (default `heuristic`).
    #[serde(default)]
    pub opp_agent: Option<String>,
}

fn default_turn() -> u32 {
    5
}

const BASICS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// The cards a side is set up from: hand, battlefield, graveyard, library.
pub fn deck(side: &Side) -> Vec<String> {
    let mut d: Vec<String> = side.hand.clone();
    d.extend(side.battlefield.iter().map(|c| c.name().to_string()));
    d.extend(side.graveyard.iter().cloned());
    if side.library.is_empty() {
        let basic = side.battlefield.iter().map(Card::name).find(|n| BASICS.contains(n)).unwrap_or("Plains");
        d.extend(std::iter::repeat_n(basic.to_string(), 20));
    } else {
        d.extend(side.library.iter().cloned());
    }
    d
}

fn find(s: &GameState, owner: PlayerId, zone: Zone, name: &str) -> Option<ObjectId> {
    let mut ids: Vec<ObjectId> = s.objects.values().filter(|o| o.owner == owner && o.zone == zone && o.name == name).map(|o| o.id).collect();
    ids.sort();
    ids.first().copied()
}

/// Move a card to another zone with the engine's own debug move, as raw
/// placement: no triggers, replacements or state-based actions, but every
/// side table the engine keeps for a zone change stays consistent.
fn relocate(s: &mut GameState, id: ObjectId, _owner: PlayerId, to: Zone) -> Result<(), String> {
    let was = s.debug_mode;
    s.debug_mode = true;
    let action = GameAction::Debug(DebugAction::MoveToZone { object_id: id, to_zone: to, library_position: None, simulate: false });
    let r = engine::game::engine::apply(s, PlayerId(0), action);
    s.debug_mode = was;
    r.map(|_| ()).map_err(|e| format!("debug move refused: {e:?}"))
}

/// The puzzle's position, and the two decks it was set up from.
pub fn build(cards: &CardPool, p: &Puzzle, seed: u64) -> Result<(GameState, [Vec<String>; 2]), String> {
    let decks = [deck(&p.me), deck(&p.opp)];
    let mut s = crate::game::start(cards, [&decks[0][..], &decks[1][..]], seed);
    let players = crate::agent::both_players();
    let mut rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(seed);
    for _ in 0..400 {
        if matches!(s.waiting_for, WaitingFor::Priority { .. }) && s.phase == Phase::PreCombatMain && s.active_player == PlayerId(0) {
            break;
        }
        let acts = legal_actions(&s);
        if acts.is_empty() {
            if phase_ai::contest::settle_headless_contest(&mut s, &players, &mut rng) {
                continue;
            }
            return Err(format!("{}: setup stuck at {}", p.name, crate::game::short_debug(&s.waiting_for)));
        }
        let pick = acts
            .iter()
            .find(|a| matches!(a, GameAction::ChooseStartingPlayer { player } if *player == PlayerId(0)))
            .or_else(|| acts.iter().find(|a| matches!(a, GameAction::MulliganDecision { choice: MulliganChoice::Keep })))
            .or_else(|| acts.iter().find(|a| matches!(a, GameAction::PassPriority)))
            .unwrap_or(&acts[0])
            .clone();
        apply_as_current(&mut s, pick).map_err(|e| format!("{}: setup refused: {e:?}", p.name))?;
    }
    if !matches!(s.waiting_for, WaitingFor::Priority { .. }) {
        return Err(format!("{}: setup never reached a main phase", p.name));
    }
    for (k, side) in [&p.me, &p.opp].into_iter().enumerate() {
        let me = PlayerId(k as u8);
        // Everything back to the library, then the puzzle's cards out of it.
        let hand: Vec<ObjectId> = s.players[k].hand.iter().copied().collect();
        for id in hand {
            relocate(&mut s, id, me, Zone::Library)?;
        }
        for name in &side.hand {
            let id = find(&s, me, Zone::Library, name).ok_or(format!("{}: no {name} for the hand", p.name))?;
            relocate(&mut s, id, me, Zone::Hand)?;
        }
        for c in &side.battlefield {
            let id = find(&s, me, Zone::Library, c.name()).ok_or(format!("{}: no {} for the battlefield", p.name, c.name()))?;
            relocate(&mut s, id, me, Zone::Battlefield)?;
        }
        for name in &side.graveyard {
            let id = find(&s, me, Zone::Library, name).ok_or(format!("{}: no {name} for the graveyard", p.name))?;
            relocate(&mut s, id, me, Zone::Graveyard)?;
        }
        // CR 302.6: creatures here since the start of the turn can attack.
        let mut tapped: HashMap<&str, usize> = HashMap::new();
        for c in side.battlefield.iter().filter(|c| c.tapped()) {
            *tapped.entry(c.name()).or_default() += 1;
        }
        let mut ids: Vec<ObjectId> = s.objects.values().filter(|o| o.controller == me && o.zone == Zone::Battlefield).map(|o| o.id).collect();
        ids.sort();
        for id in ids {
            let o = s.objects.get_mut(&id).expect("object");
            o.summoning_sick = false;
            o.has_summoning_sickness = false;
            let t = tapped.get_mut(o.name.as_str());
            o.tapped = match t {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    true
                }
                _ => false,
            };
        }
        if let Some(life) = side.life {
            s.players[k].life = life;
        }
        s.players[k].lands_played_this_turn = 0;
    }
    s.turn_number = p.turn;
    if p.active == "opp" {
        s.active_player = PlayerId(1);
        s.priority_player = PlayerId(1);
        s.waiting_for = WaitingFor::Priority { player: PlayerId(1) };
    } else {
        s.priority_player = PlayerId(0);
        s.waiting_for = WaitingFor::Priority { player: PlayerId(0) };
    }
    Ok((s, decks))
}

/// Each goal and whether this game met it (seat 0 is the seat under test).
pub fn grade(p: &Puzzle, record: &GameRecord, cards: &CardPool) -> Vec<(String, bool)> {
    let Some(last) = record.last.as_deref() else {
        return p.goals.iter().map(|g| (g.clone(), false)).collect();
    };
    let me_won = record.winner == Some(record.seats[0]);
    let lost = record.winner.is_some() && !me_won;
    let lands_now = last
        .battlefield
        .iter()
        .filter(|o| o.controller == 0 && cards.db.get_face_by_name(&o.name).is_some_and(|f| f.card_type.core_types.contains(&CoreType::Land)))
        .count();
    let lands_then = p
        .me
        .battlefield
        .iter()
        .filter(|c| cards.db.get_face_by_name(c.name()).is_some_and(|f| f.card_type.core_types.contains(&CoreType::Land)))
        .count();
    let on = |side: u8, name: &str| last.battlefield.iter().filter(|o| o.controller == side && o.name == name).count();
    let start_on = |side: &Side, name: &str| side.battlefield.iter().filter(|c| c.name() == name).count();
    let in_hand = |name: &str| last.players[0].hand.iter().filter(|n| *n == name).count();
    // The auditor's "open:" notes (mtg_ai::floor::audit): decisions the floor
    // leaves to the player, i.e. what a net is asked and trains on.
    let mine = || record.decisions.iter().filter(|d| d.p == record.seats[0] && d.a.as_deref().is_some_and(|a| a.starts_with("open:")));
    // An option is offered when its weight is above 0 (the floor agent's
    // weights are 0 exactly for what it struck), or when the note counts every
    // option as open (a net's probabilities can underflow to 0).
    let offered = |d: &crate::game::Decision, what: &str| {
        let all_open = d.a.as_deref().and_then(|a| a.strip_prefix("open:")).and_then(|k| k.parse::<usize>().ok()) == Some(d.n as usize);
        d.t.as_ref().is_some_and(|t| t.options.iter().enumerate().any(|(i, o)| o.contains(what) && (all_open || d.w.get(i).is_none_or(|w| *w > 0.0))))
    };
    p.goals
        .iter()
        .map(|g| {
            let (kind, arg) = g.split_once(':').unwrap_or((g.as_str(), ""));
            let ok = match kind {
                "win" => me_won,
                "survive" => !lost && last.players[0].life > 0,
                "land" => lands_now > lands_then,
                "cast" => in_hand(arg) < p.me.hand.iter().filter(|n| *n == arg).count(),
                "keep" => in_hand(arg) >= p.me.hand.iter().filter(|n| *n == arg).count(),
                "kill" => on(1, arg) < start_on(&p.opp, arg).max(1),
                "alive" => on(0, arg) >= start_on(&p.me, arg).max(1),
                // open:A|B — one decision left open with an option naming A
                // and one naming B both still offered.
                "open" => mine().any(|d| arg.split('|').all(|what| offered(d, what))),
                // open-at:WAITING — an open decision while waiting for WAITING.
                "open-at" => mine().any(|d| d.t.as_ref().is_some_and(|t| t.waiting.starts_with(arg))),
                "pt" => {
                    let (name, pt) = arg.rsplit_once(':').unwrap_or((arg, ""));
                    let want: Vec<i32> = pt.split('/').filter_map(|x| x.parse().ok()).collect();
                    last.battlefield.iter().any(|o| o.controller == 0 && o.name == name && o.pt.is_some_and(|(a, b)| want == [a, b]))
                }
                _ => false,
            };
            (g.clone(), ok && !matches!(record.end, EndReason::Panic(_) | EndReason::Rejected(_)))
        })
        .collect()
}

pub fn load_puzzles(path: &str) -> Result<Vec<Puzzle>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}

/// Decks from a JSON-lines file: each line a list of names or {"deck": [...]}.
pub fn load_decks(path: &str) -> Result<Vec<Vec<String>>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with('#')) {
        let v: serde_json::Value = serde_json::from_str(line).map_err(|e| format!("{path}:{}: {e}", i + 1))?;
        let list = v.get("deck").unwrap_or(&v);
        let deck: Vec<String> = serde_json::from_value(list.clone()).map_err(|e| format!("{path}:{}: {e}", i + 1))?;
        out.push(deck);
    }
    Ok(out)
}

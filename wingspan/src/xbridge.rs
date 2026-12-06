//! Bridge to an outside Wingspan agent (tools/xbridge): our engine referees,
//! the outside agent is asked at each of its seat's decisions.
//!
//! The protocol is one JSON line each way per query. We send the whole state
//! (`export`) with the frame stack and the legal steps; the agent answers with
//! a *plan*: semantic tokens ("card:<wingsearch id>", "slot:forest:2",
//! "food:seed", "accept", ...) that `Plan::take` matches against our legal
//! steps at this and the following decisions of that seat. Their engine and
//! ours cut a turn into decisions differently, so matching is lenient:
//! - a token may be satisfied a few decisions later (`LOOKAHEAD`), so a
//!   commutative run (eggs, food payments) may arrive in another order;
//! - `accept` and `power:*` tokens are dropped when no yes/no is on offer
//!   (our engine merged that gate into the next step);
//! - the plan is cleared at every chance event: the agent only plans up to
//!   the first one (it cannot know the outcome).
//! A decision no token matches goes back to the agent as a new query.

use crate::data::{self, BIRDS, BONUS_CARDS};
use crate::frame::Step;
use crate::ids::*;
use crate::state::{GameState, NO_BIRD};
use serde_json::{json, Value};

pub const HAB: [&str; 3] = ["forest", "grassland", "wetland"];
pub const FOOD: [&str; 6] = ["invertebrate", "seed", "fish", "fruit", "rodent", "nectar"];

fn ws(c: CardId) -> u32 {
    BIRDS[c.0 as usize].ws_id
}

fn cards(it: impl Iterator<Item = CardId>) -> Vec<u32> {
    it.map(ws).collect()
}

/// The whole state, for the bridge (the agent's encoder hides what its seat
/// may not see; the deck is sent as a set, never in an order).
pub fn export(s: &GameState) -> Value {
    let n = s.n() as usize;
    let players: Vec<Value> = (0..n)
        .map(|p| {
            let pl = &s.players[p];
            let rows: Vec<Value> = (0..3)
                .map(|h| {
                    let row: Vec<Value> = (0..pl.row_len[h] as usize)
                        .map(|c| {
                            let sl = &pl.mat[h][c];
                            json!({"bird": ws(CardId(sl.bird)), "eggs": sl.eggs, "cached": &sl.cached[..5], "tucked": sl.tucked})
                        })
                        .collect();
                    Value::Array(row)
                })
                .collect();
            json!({
                "food": &pl.food[..5],
                "rows": rows,
                "hand": cards(pl.hand.iter()),
                "hand_public": cards(pl.hand_public.iter()),
                "bonus": pl.bonus.iter().map(|b| BONUS_CARDS[b.0 as usize].name).collect::<Vec<_>>(),
                "bonus_seen": pl.bonus_seen.iter().map(|b| BONUS_CARDS[b.0 as usize].name).collect::<Vec<_>>(),
                "cubes": pl.cubes,
                "goal_points": pl.goal_points,
                "pink_spent": pl.pink_spent,
                "seen": cards(pl.seen.iter()),
                "setup_food": &pl.setup_food[..5],
            })
        })
        .collect();
    json!({
        "n": n,
        "round": s.round,
        "first": s.first.0,
        "active": s.active.0,
        "turns_this_round": s.turns_this_round,
        "deck": cards(s.deck.iter()),
        "discard": cards(s.discard.iter()),
        "limbo": cards(s.limbo.iter()),
        "tray": s.tray.iter().map(|&b| if b == NO_BIRD { Value::Null } else { json!(ws(CardId(b))) }).collect::<Vec<_>>(),
        "bonus_deck": s.bonus_deck.iter().map(|b| BONUS_CARDS[b.0 as usize].name).collect::<Vec<_>>(),
        "bonus_discard": s.bonus_discard.iter().map(|b| BONUS_CARDS[b.0 as usize].name).collect::<Vec<_>>(),
        "feeder": s.feeder,
        "goals": s.goals.iter().map(|g| format!("{g:?}")).collect::<Vec<_>>(),
        "eot_discards": s.eot_discards,
        "stack": s.stack.iter().map(|f| format!("{f:?}")).collect::<Vec<_>>(),
        "players": players,
    })
}

/// Wingsearch id -> our card id (core birds and every set: ids are unique).
pub fn card_of_ws(w: u32) -> Option<CardId> {
    BIRDS.iter().position(|b| b.ws_id == w).map(|i| CardId(i as u16))
}

pub fn bonus_of_name(name: &str) -> Option<BonusId> {
    BONUS_CARDS.iter().position(|b| b.name == name).map(|i| BonusId(i as u8))
}

fn hab(x: &str) -> Option<Habitat> {
    HAB.iter().position(|&h| h == x).map(Habitat::from_index)
}

fn food(x: &str) -> Option<Food> {
    FOOD.iter().position(|&f| f == x).map(Food::from_index)
}

/// The legal step `tok` asks for, if any.
pub fn match_token(tok: &str, legal: &[Step]) -> Option<Step> {
    let parts: Vec<&str> = tok.split(':').collect();
    let find = |want: Step| legal.iter().copied().find(|&s| s == want);
    match parts.as_slice() {
        ["card", w] => find(Step::Card(card_of_ws(w.parse().ok()?)?)),
        ["bonus", name @ ..] => find(Step::Bonus(bonus_of_name(&name.join(":"))?)),
        ["action", a] => {
            let k = match *a {
                "gain" => 1,
                "lay" => 2,
                "draw" => 3,
                _ => return None,
            };
            find(Step::Action(k))
        }
        ["hab", h] => find(Step::Habitat(hab(h)?)),
        ["slot", h, c] => find(Step::Slot(hab(h)?, c.parse().ok()?)),
        // A food from wherever this decision takes it: a supply/payment token
        // (`Food`), or a die (a plain face first, then a dual face).
        ["food", f] => {
            let f = food(f)?;
            find(Step::Food(f)).or_else(|| find(Step::Die(Face::from_index(f as usize), f))).or_else(|| {
                legal.iter().copied().find(|s| matches!(s, Step::Die(face, g) if *g == f && face.foods().1.is_some()))
            })
        }
        ["die", f, kind] => {
            let f = food(f)?;
            if *kind == "dual" {
                legal.iter().copied().find(|s| matches!(s, Step::Die(face, g) if *g == f && face.foods().1.is_some()))
            } else {
                find(Step::Die(Face::from_index(f as usize), f))
            }
        }
        ["reset"] => find(Step::Reset),
        ["deck"] => find(Step::Deck),
        ["seat", k] => find(Step::Seat(Seat(k.parse().ok()?))),
        ["accept"] | ["power", _, "yes"] => find(Step::Yes),
        ["skip"] | ["power", _, "no"] => find(Step::No).or_else(|| find(Step::Stop)),
        ["stop"] => find(Step::Stop).or_else(|| find(Step::No)),
        _ => None,
    }
}

/// Tokens that stand for a gate our engine may not ask (it merged it into
/// the next step, or forces it): dropped when they match nothing.
fn droppable(tok: &str) -> bool {
    tok == "accept" || tok.starts_with("power:")
}

/// How far ahead a token may be satisfied.
const LOOKAHEAD: usize = 6;

/// One seat's pending plan.
#[derive(Default, Clone, Debug)]
pub struct Plan {
    pub toks: Vec<String>,
}

impl Plan {
    /// The step for this decision, consuming its token, or None (query again).
    pub fn take(&mut self, legal: &[Step]) -> Option<Step> {
        loop {
            // Drop leading gate tokens that match nothing here.
            while let Some(t) = self.toks.first() {
                if droppable(t) && match_token(t, legal).is_none() {
                    // A "no" gate our engine does not ask is still a decline
                    // we cannot express: keep going, the next token decides.
                    self.toks.remove(0);
                } else {
                    break;
                }
            }
            if self.toks.is_empty() {
                return None;
            }
            for i in 0..self.toks.len().min(LOOKAHEAD) {
                if let Some(st) = match_token(&self.toks[i], legal) {
                    self.toks.remove(i);
                    return Some(st);
                }
            }
            return None;
        }
    }
    pub fn clear(&mut self) {
        self.toks.clear();
    }
}

pub fn step_str(s: Step) -> String {
    format!("{s:?}")
}

/// Every core goal is one of these (the bridge agent maps the names).
pub fn goal_name(g: data::Goal) -> String {
    format!("{g:?}")
}

//! [`Position`]s on phase: set up, and played by moves in words.

use std::collections::HashSet;

use engine::ai_support::AiDecisionContract;
use engine::game::combat::AttackTarget;
use engine::game::engine::{apply, apply_as_current};
use engine::types::actions::{DebugAction, GameAction};
use engine::types::card_type::CoreType;
use engine::types::counter::CounterType;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use mtg_room::puzzle::{Puzzle, Side};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::{library, Do, Position};
use crate::act::Act;
use crate::view::Id;

/// One of phase's own moves for setting up: nothing triggers.
fn debug(s: &mut GameState, action: DebugAction) -> Result<(), String> {
    let was = std::mem::replace(&mut s.debug_mode, true);
    let done = apply(s, PlayerId(0), GameAction::Debug(action));
    s.debug_mode = was;
    done.map(|_| ()).map_err(|e| format!("a debug move refused: {e:?}"))
}

pub fn start(p: &Position) -> Result<GameState, String> {
    let pool = &mtg_ai::ctx::ctx().cards;
    if let Some(decks) = &p.opening {
        let decks = decks.clone().map(|n| vec![n; 40]);
        let mut s = mtg_room::game::start(pool, [&decks[0], &decks[1]], 1);
        for _ in 0..100 {
            match s.waiting_for {
                WaitingFor::MulliganDecision { .. } => return Ok(s),
                WaitingFor::ChooseStartingPlayer { .. } => {
                    let player = PlayerId(p.theirs.into());
                    apply_as_current(&mut s, GameAction::ChooseStartingPlayer { player }).map_err(|e| format!("the starter refused: {e:?}"))?;
                }
                _ => {
                    if !contest(&mut s) {
                        return Err(format!("the game starts with {}", mtg_room::game::short_debug(&s.waiting_for)));
                    }
                }
            }
        }
        return Err("no mulligan is asked".into());
    }
    let side = |k: usize| {
        // What is to be exiled comes out of the library.
        let library = library(&p.sides[k]).into_iter().chain(p.more[k].exile.iter().cloned()).collect();
        Side { library, ..p.sides[k].clone() }
    };
    let puzzle = Puzzle {
        name: p.name.clone(), about: String::new(), turn: p.turn, active: if p.theirs { "opp".into() } else { String::new() }, me: side(0), opp: side(1),
        goals: Vec::new(), until: 0, opp_agent: None,
    };
    let (mut s, _) = mtg_room::puzzle::build(pool, &puzzle, 1)?;
    for (k, more) in p.more.iter().enumerate() {
        let me = PlayerId(k as u8);
        for n in &more.exile {
            let mut there: Vec<ObjectId> = s.players[k].library.iter().copied().filter(|id| s.objects[id].name == *n).collect();
            there.sort();
            let object_id = *there.first().ok_or_else(|| format!("no {n} to exile"))?;
            debug(&mut s, DebugAction::MoveToZone { object_id, to_zone: Zone::Exile, library_position: None, simulate: false })?;
        }
        // The library: the names in their order, of each name the lowest numbers first.
        let mut left: Vec<ObjectId> = s.players[k].library.iter().copied().collect();
        left.sort();
        let mut order = Vec::new();
        for n in library(&p.sides[k]).iter().rev() {
            let i = left.iter().position(|id| s.objects[id].name == *n).ok_or_else(|| format!("no {n} for the library"))?;
            order.push(left.remove(i));
        }
        if !left.is_empty() {
            return Err(format!("{} cards too many in a library", left.len()));
        }
        s.players[k].library = order.into_iter().collect();
        let on = |s: &GameState, n: &String| {
            let mine = s.battlefield.iter().find(|id| s.objects[id].owner == me && s.objects[id].base_name == *n);
            mine.copied().ok_or_else(|| format!("no {n} on that side"))
        };
        for (n, kind, count) in &more.counters {
            let object_id = on(&s, n)?;
            let counter_type = match kind.as_str() {
                "+1/+1" => CounterType::Plus1Plus1,
                "-1/-1" => CounterType::Minus1Minus1,
                "loyalty" => CounterType::Loyalty,
                "stun" => CounterType::Stun,
                _ => return Err(format!("no counter {kind}")),
            };
            // So many, those it enters with not added.
            let has = s.objects[&object_id].counters(engine::game::object_reads::Reader::Outside).get(&counter_type).copied().unwrap_or(0);
            debug(&mut s, DebugAction::ModifyCounters { object_id, counter_type, delta: *count as i32 - has as i32 })?;
        }
    }
    for (k, more) in p.more.iter().enumerate() {
        for (n, to) in &more.attached {
            let named = |s: &GameState, n: &String, seat: Option<usize>| {
                let it = s.battlefield.iter().find(|id| seat.is_none_or(|k| usize::from(s.objects[id].owner.0) == k) && s.objects[id].base_name == *n);
                it.copied().ok_or_else(|| format!("no {n} to attach"))
            };
            let (object_id, host) = (named(&s, n, Some(k))?, named(&s, to, None)?);
            debug(&mut s, DebugAction::Attach { object_id, target: engine::game::game_object::AttachTarget::Object(host) })?;
        }
    }
    // Setting up is no history: nothing died, came or got a counter this turn.
    s.zone_changes_this_turn.clear();
    s.battlefield_entries_this_turn.clear();
    s.counter_added_this_turn.clear();
    // The layers as they stand now that all is in place.
    engine::game::layers::evaluate_layers(&mut s);
    Ok(s)
}

fn both() -> HashSet<PlayerId> {
    [PlayerId(0), PlayerId(1)].into()
}

fn contest(s: &mut GameState) -> bool {
    phase_ai::contest::settle_headless_contest(s, &both(), &mut ChaCha8Rng::seed_from_u64(1))
}

/// The options of the open question, but for backing out of a cast; decisions
/// with a single one are answered first. None once the game is over. An attack or
/// block has its whole declarations here.
pub fn settle(s: &mut GameState) -> Result<Option<Vec<GameAction>>, String> {
    for _ in 0..5_000 {
        if matches!(s.waiting_for, WaitingFor::GameOver { .. }) {
            return Ok(None);
        }
        let Some((owner, _)) = phase_ai::auto_play::eligible_ai_decision(s, &both()) else {
            if contest(s) {
                continue;
            }
            return Err(format!("stuck at {}", mtg_room::game::short_debug(&s.waiting_for)));
        };
        // As the play layer lists them for a seat asked in steps.
        let candidates = AiDecisionContract::issue(s, owner).candidates.into_iter().chain(mtg_ai::combat::more_splits(s));
        let mut list: Vec<GameAction> = candidates.map(|c| c.action).collect();
        list.retain(|a| *a != GameAction::CancelCast);
        if list.len() != 1 {
            return Ok(Some(list));
        }
        submit(s, list.remove(0))?;
    }
    Err("5,000 forced decisions".into())
}

fn submit(s: &mut GameState, action: GameAction) -> Result<(), String> {
    let what = format!("{action:?}");
    apply_as_current(s, action).map(|_| ()).map_err(|e| format!("{what:.200} refused: {e:?}"))
}

pub fn play(s: &mut GameState, m: &Do) -> Result<(), String> {
    for _ in 0..5_000 {
        let list = settle(s)?.ok_or("the game is over")?;
        let (attacks, blocks) = (matches!(s.waiting_for, WaitingFor::DeclareAttackers { .. }), matches!(s.waiting_for, WaitingFor::DeclareBlockers { .. }));
        if let Do::PassTo(step) = m {
            if format!("{:?}", s.phase) == *step {
                return Ok(());
            }
            if attacks {
                submit(s, GameAction::DeclareAttackers { attacks: vec![], bands: vec![] })?;
                continue;
            }
            if blocks {
                submit(s, GameAction::DeclareBlockers { assignments: vec![] })?;
                continue;
            }
        }
        if *m == Do::Resolve && (!matches!(s.waiting_for, WaitingFor::Priority { .. }) || s.stack.is_empty()) {
            return Ok(());
        }
        let active = s.active_player;
        let find = |name: &str, mine: bool| {
            let it = s.battlefield.iter().find(|id| (s.objects[id].controller == active) == mine && s.objects[id].name == name);
            it.copied().ok_or_else(|| format!("no {name} on the {} side", if mine { "active" } else { "other" }))
        };
        let at = |name: &str| -> Result<AttackTarget, String> {
            if name == "player" {
                return Ok(AttackTarget::Player(PlayerId(1 - active.0)));
            }
            let id = find(name, false)?;
            Ok(if s.objects[&id].card_types.core_types.contains(&CoreType::Planeswalker) { AttackTarget::Planeswalker(id) } else { AttackTarget::Battle(id) })
        };
        let whole = match m {
            Do::Attack(names) => Some(GameAction::DeclareAttackers { attacks: names.iter().map(|n| Ok((find(n, true)?, at("player")?))).collect::<Result<_, String>>()?, bands: vec![] }),
            Do::AttackAt(list) => Some(GameAction::DeclareAttackers { attacks: list.iter().map(|(n, t)| Ok((find(n, true)?, at(t)?))).collect::<Result<_, String>>()?, bands: vec![] }),
            Do::Block(list) => Some(GameAction::DeclareBlockers { assignments: list.iter().map(|(b, a)| Ok((find(b, false)?, find(a, true)?))).collect::<Result<_, String>>()? }),
            _ => None,
        };
        if let Some(action) = whole {
            return submit(s, action);
        }
        let name = |id: Id| s.objects.get(&ObjectId(id.0.into())).map_or("?".into(), |o| o.name.clone());
        let on = matches!(m, Do::PassTo(_) | Do::Resolve);
        let want = if on { &Do::Pass } else { m };
        let nth = if let Do::ActivateNth(_, n) = m { *n } else { 0 };
        // What has no `Act` (another way to pay) is no move here.
        let acts: Vec<(Act, &GameAction)> = list.iter().filter_map(|a| Some((crate::from_phase::act(s, a).ok()?, a))).collect();
        let Some((_, action)) = acts.iter().filter(|(a, _)| want.fits(a, &name)).nth(nth) else {
            let w = mtg_room::game::short_debug(&s.waiting_for);
            return Err(format!("at {w} there is only {:?}", acts.iter().map(|a| &a.0).collect::<Vec<_>>()));
        };
        let action = (*action).clone();
        submit(s, action)?;
        if !on {
            return Ok(());
        }
    }
    Err("5,000 decisions".into())
}

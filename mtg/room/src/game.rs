//! One game of Magic between two decks, each seat driven by an agent.
//!
//! The loop asks phase who must decide (`eligible_ai_decision`), issues the
//! decision contract for that seat, lets the agent choose one candidate (or,
//! for phase's privileged AI, an action), and applies it through phase's
//! contract check. Every choice is recorded so the game replays exactly.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

use engine::ai_support::{apply_ai_action_proposal, ActionMetadata, AiDecisionContract, AiProposalApplication, CandidateAction, TacticalClass};
use engine::database::ComboTable;
use engine::game::deck_loading::{load_and_hydrate_decks, resolve_deck_list, DeckList, PlayerDeckList};
use engine::types::actions::GameAction;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use phase_ai::auto_play::eligible_ai_decision;
use phase_ai::contest::settle_headless_contest;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::agent::{both_players, Agent};
use crate::cards::CardPool;
use crate::obs::{MatchMemory, PlayObs};

/// Decisions after which a game is stopped and scored as a draw.
pub const MAX_DECISIONS: usize = 6_000;

/// MAX_DECISIONS, or MTG_ROOM_MAX_DECISIONS for a replay that should stop sooner.
fn max_decisions() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("MTG_ROOM_MAX_DECISIONS").ok().and_then(|v| v.parse().ok()).unwrap_or(MAX_DECISIONS))
}

/// Game objects (cards, tokens, emblems...) after which a game is stopped and
/// scored as a draw: a runaway token or copy loop makes every engine action
/// slower without bound, so the decision cap alone would take hours to fire.
/// Seconds of a game's own engine work after which a training game is
/// stopped and scored as a draw (a safety net for engine slow paths;
/// `MTG_MAX_GAME_SECS` overrides it). A normal FDN game takes about 0.4 s.
pub fn max_game_secs() -> f64 {
    static CAP: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *CAP.get_or_init(|| std::env::var("MTG_MAX_GAME_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(5.0))
}

/// A normal two-player limited game stays well under 400. `MTG_MAX_OBJECTS`
/// overrides it.
pub fn max_objects() -> usize {
    static CAP: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *CAP.get_or_init(|| std::env::var("MTG_MAX_OBJECTS").ok().and_then(|v| v.parse().ok()).unwrap_or(600))
}

/// One recorded choice. Fair agents always pick a candidate index; phase's AI
/// may return an action outside the sorted candidate list, which is stored whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Choice {
    Index(u16),
    Action(Box<GameAction>),
}

fn weights_or_nan<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<f32>, D::Error> {
    let w: Vec<Option<f32>> = Deserialize::deserialize(d)?;
    Ok(w.into_iter().map(|x| x.unwrap_or(f32::NAN)).collect())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decision {
    /// 0 or 1: which player of this game decided.
    pub p: u8,
    pub c: Choice,
    /// Number of candidates offered (0 for privileged choices that bypass them).
    pub n: u16,
    /// Candidates the engine refused before this one was applied.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub r: u16,
    /// The agent's weight per candidate (traced games only). JSON has no NaN:
    /// a candidate the agent gave no weight is written `null` and read back as NaN.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "weights_or_nan")]
    pub w: Vec<f32>,
    /// Board and readable options at this decision (traced games only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<Box<crate::trace::TraceStep>>,
    /// The auditor's note on the choice (traced games only, see [`set_auditor`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a: Option<String>,
}

/// Judges a seat's choice from a world it may search in (`obs::sample_world`) before it is applied: the
/// candidates offered and the action chosen. Returns a short note, or None
/// when it has nothing to say. Set once by a binary (the `mtg` binary sets the
/// floor's, `mtg_ai::floor::audit`); called in traced games only.
pub type Auditor = fn(&GameState, PlayerId, &[CandidateAction], &GameAction) -> Option<String>;

static AUDITOR: std::sync::OnceLock<Auditor> = std::sync::OnceLock::new();

/// MTG_ROOM_SLOW=SECONDS: report each agent call or audit slower than that.
fn slow_note(what: &str, since: std::time::Instant, state: &GameState, n: usize) {
    static LIMIT: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    let Some(limit) = *LIMIT.get_or_init(|| std::env::var("MTG_ROOM_SLOW").ok().and_then(|v| v.parse().ok())) else { return };
    let secs = since.elapsed().as_secs_f64();
    if secs >= limit {
        let w = format!("{:?}", state.waiting_for);
        eprintln!("slow {what}: {secs:.2}s, turn {}, {n} options, {}", state.turn_number, w.chars().take(120).collect::<String>());
    }
}

pub fn set_auditor(f: Auditor) {
    let _ = AUDITOR.set(f);
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum EndReason {
    GameOver,
    /// Hit `MAX_DECISIONS`; scored as a draw.
    DecisionCap,
    /// Hit `max_objects()`; scored as a draw.
    ObjectCap,
    /// Past `GameSetup::until_turn` (puzzles); scored as a draw.
    TurnLimit,
    /// phase offered no decision and the game was not over.
    Stuck(String),
    /// The engine refused a contract-issued choice.
    Rejected(String),
    Panic(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameRecord {
    pub seed: u64,
    /// Room seats playing as PlayerId(0) and PlayerId(1).
    pub seats: [u8; 2],
    /// Room seat of the winner; None for a draw or an aborted game.
    pub winner: Option<u8>,
    /// Room seat that took the first turn.
    pub first: Option<u8>,
    pub turns: u32,
    pub end: EndReason,
    pub ms: u64,
    pub decisions: Vec<Decision>,
    /// Cards each player drew or started with (left the library), by name.
    /// This is the "in hand or drawn" set behind GIH win rates.
    pub drawn: [Vec<String>; 2],
    /// Cards of each player that were public at the end (battlefield,
    /// graveyard, exile, stack, command). Feeds the opponent's match memory.
    pub public: [Vec<String>; 2],
    /// Final board (traced games only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<Box<crate::trace::TraceStep>>,
    /// Candidates the engine offered and then refused (struck and retried).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refusals: Vec<crate::refusal::Refusal>,
}

pub struct GameSetup<'a> {
    pub cards: &'a CardPool,
    pub decks: [&'a [String]; 2],
    pub seats: [u8; 2],
    pub memories: [&'a MatchMemory; 2],
    pub seed: u64,
    /// Record weights and a board snapshot at every decision (for the viewer).
    pub trace: bool,
    /// Start from this position instead of a new game between `decks` (puzzles).
    pub start: Option<GameState>,
    /// Stop once the turn number passes this (puzzles).
    pub until_turn: Option<u32>,
}

/// Play one game. Never panics: an engine panic becomes `EndReason::Panic`.
pub fn play_game(setup: GameSetup<'_>, agents: [&mut dyn Agent; 2]) -> GameRecord {
    let started = Instant::now();
    let mut decisions = Vec::new();
    let mut summary = None;
    let mut refusals = Vec::new();
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        play_inner(&setup, agents, &mut decisions, &mut summary, &mut refusals)
    }));
    let end = match outcome {
        Ok(end) => end,
        Err(payload) => EndReason::Panic(panic_message(payload)),
    };
    let (winner, first, turns, drawn, public, last) = summary.unwrap_or_default();
    let winner = if end == EndReason::GameOver {
        winner.map(|p: u8| setup.seats[p as usize])
    } else {
        None
    };
    GameRecord {
        seed: setup.seed,
        seats: setup.seats,
        winner,
        first: first.map(|p: u8| setup.seats[p as usize]),
        turns,
        end,
        ms: started.elapsed().as_millis() as u64,
        decisions,
        drawn,
        public,
        last,
        refusals,
    }
}

type Summary = (
    Option<u8>,
    Option<u8>,
    u32,
    [Vec<String>; 2],
    [Vec<String>; 2],
    Option<Box<crate::trace::TraceStep>>,
);

/// A started game between two deck lists (player 0 gets `decks[0]`).
pub fn start(cards: &CardPool, decks: [&[String]; 2], seed: u64) -> GameState {
    let list = DeckList {
        player: PlayerDeckList {
            main_deck: decks[0].to_vec(),
            ..Default::default()
        },
        opponent: PlayerDeckList {
            main_deck: decks[1].to_vec(),
            ..Default::default()
        },
        ..Default::default()
    };
    let payload = resolve_deck_list(&cards.db, &ComboTable::default(), &list);
    let mut state = GameState::new_two_player(seed);
    load_and_hydrate_decks(&mut state, &payload, Some(&cards.db));
    engine::game::engine::start_game(&mut state);
    state
}

fn play_inner(
    setup: &GameSetup<'_>,
    mut agents: [&mut dyn Agent; 2],
    decisions: &mut Vec<Decision>,
    summary: &mut Option<Summary>,
    refusals: &mut Vec<crate::refusal::Refusal>,
) -> EndReason {
    let mut state = match &setup.start {
        Some(s) => s.clone(),
        None => start(setup.cards, setup.decks, setup.seed),
    };
    let players = both_players();
    let mut guard = crate::guard::CastGuard::default();
    // One stream per seat for agent sampling, one for the host (contests).
    let mut seat_rngs = [
        ChaCha8Rng::seed_from_u64(setup.seed ^ 0xA5A5_0000_0000_0001),
        ChaCha8Rng::seed_from_u64(setup.seed ^ 0xA5A5_0000_0000_0002),
    ];
    let mut host_rng = ChaCha8Rng::seed_from_u64(setup.seed ^ 0x5A5A_0000_0000_0003);
    for (p, agent) in agents.iter_mut().enumerate() {
        agent.game_start(&state, PlayerId(p as u8));
    }
    let first = Some(state.active_player.0);

    let end = loop {
        if let WaitingFor::GameOver { .. } = &state.waiting_for {
            break EndReason::GameOver;
        }
        if decisions.len() >= max_decisions() {
            break EndReason::DecisionCap;
        }
        if setup.until_turn.is_some_and(|t| state.turn_number > t) {
            break EndReason::TurnLimit;
        }
        if state.objects.len() > max_objects() {
            break EndReason::ObjectCap;
        }
        let Some((owner, actor)) = eligible_ai_decision(&state, &players) else {
            if settle_headless_contest(&mut state, &players, &mut host_rng) {
                continue;
            }
            break EndReason::Stuck(short_debug(&state.waiting_for));
        };
        let p = actor.0 as usize;
        let mut contract = AiDecisionContract::issue(&state, owner);
        let agent = &mut *agents[p];
        let snap = setup.trace.then(|| Box::new(crate::trace::snapshot(&state, &contract.candidates)));
        let n = contract.candidates.len();
        if n == 0 {
            // phase offered nothing (e.g. a cast offer whose faces all fail
            // their check). If a cast is pending, the host cancels it and play
            // goes on; reported as a `NoCandidates` refusal.
            if let Some(next) = guard.host_cancel(&state) {
                let mut r = crate::refusal::Refusal::new("room", setup.seed, &state, &GameAction::CancelCast, "no candidates; the host cancelled the cast".into());
                r.waiting = format!("NoCandidates {}", r.waiting);
                r.engine = String::new();
                refusals.push(r);
                state = next;
                continue;
            }
            break EndReason::Stuck(format!("no candidates at {}", short_debug(&state.waiting_for)));
        }
        // phase occasionally offers a candidate it then refuses (e.g. an
        // exile-from-graveyard cost with a wrong-sized selection). The state is
        // restored, that candidate is struck, and the agent decides again among
        // the rest. Only the applied choice is recorded; `r` counts refusals.
        // Casts cancelled at this very point are not offered again (see guard.rs).
        let guarded = if agent.privileged() { Vec::new() } else { guard.strikes(&state, &contract.candidates) };
        let mut struck: Vec<usize> = guarded.clone();
        // An answer of its own (`Decided::free`) was refused: hold it to the list.
        let mut list_only = false;
        let failed = loop {
            let (action, choice, weights) = if agent.privileged() {
                let Some((action, weights)) = agent.act_privileged(&state, &contract, &mut seat_rngs[p]) else {
                    break Some(EndReason::Stuck(format!("privileged agent chose nothing at {}", short_debug(&state.waiting_for))));
                };
                let choice = match contract.candidates.iter().position(|c| c.action == action) {
                    Some(i) => Choice::Index(i as u16),
                    None => Choice::Action(Box::new(action.clone())),
                };
                (action, choice, weights)
            } else {
                let allowed: Vec<usize> = (0..n).filter(|i| !struck.contains(i)).collect();
                if allowed.is_empty() {
                    break Some(EndReason::Rejected(format!("every candidate refused at {}", short_debug(&state.waiting_for))));
                }
                let offered: Vec<CandidateAction> = allowed.iter().map(|&i| contract.candidates[i].clone()).collect();
                let t_act = std::time::Instant::now();
                let decided = {
                    let obs = PlayObs::new(&state, actor, &offered, setup.decks[p], setup.memories[p]);
                    agent.act(&obs, &mut seat_rngs[p])
                };
                slow_note("act", t_act, &state, n);
                let i = allowed[decided.index.min(allowed.len() - 1)];
                // Weights back onto the full candidate list (0 for struck ones).
                let weights = if decided.weights.is_empty() {
                    Vec::new()
                } else {
                    let mut w = vec![0.0; n];
                    for (k, &j) in allowed.iter().enumerate() {
                        w[j] = decided.weights.get(k).copied().unwrap_or(0.0);
                    }
                    w
                };
                match decided.free.filter(|_| !list_only) {
                    Some(action) => match contract.candidates.iter().position(|c| c.action == action) {
                        Some(i) => (action, Choice::Index(i as u16), weights),
                        None => (action.clone(), Choice::Action(Box::new(action)), weights),
                    },
                    None => (contract.candidates[i].action.clone(), Choice::Index(i as u16), weights),
                }
            };
            // An answer that isn't on the list is checked by the engine alone.
            if let Choice::Action(_) = &choice {
                contract.candidates.push(CandidateAction { action: action.clone(), metadata: ActionMetadata::for_actor(Some(actor), TacticalClass::Utility) });
            }
            // The engine restores the state itself when it refuses an action.
            let before = crate::guard::CastGuard::needs_before(&state, &action).then(|| std::sync::Arc::new(state.clone()));
            let forced = !agent.privileged() && n - struck.len() == 1;
            let audit = match (setup.trace, AUDITOR.get()) {
                (true, Some(f)) => {
                    let listed = &contract.candidates[..n.min(contract.candidates.len())];
                    let t_audit = std::time::Instant::now();
                    let note = f(&crate::obs::sample_world(&state, actor), actor, listed, &action);
                    slow_note("audit", t_audit, &state, n);
                    note
                }
                _ => None,
            };
            match apply_ai_action_proposal(&mut state, &contract, actor, action.clone(), 0) {
                AiProposalApplication::AppliedAction { .. } | AiProposalApplication::AppliedStackPass { .. } => {
                    if let Some(r) = guard.applied(before, &action, &state, forced, "room", setup.seed) {
                        refusals.push(r);
                    }
                    decisions.push(Decision {
                        p: p as u8,
                        c: choice,
                        n: n.min(u16::MAX as usize) as u16,
                        r: (struck.len() - guarded.len()) as u16,
                        w: if setup.trace { crate::draft::round_weights(&weights) } else { Vec::new() },
                        t: snap,
                        a: audit,
                    });
                    break None;
                }
                AiProposalApplication::Stale => break Some(EndReason::Rejected("stale contract".into())),
                AiProposalApplication::Rejected { rejection } => {
                    contract.state_revision = state.state_revision;
                    refusals.push(crate::refusal::Refusal::new("room", setup.seed, &state, &action, short_debug(&rejection)));
                    match choice {
                        _ if agent.privileged() => break Some(EndReason::Rejected(short_debug(&rejection))),
                        Choice::Index(i) => struck.push(i as usize),
                        Choice::Action(_) => list_only = true,
                    }
                }
            }
        };
        if let Some(end) = failed {
            break end;
        }
    };

    let winner = match &state.waiting_for {
        WaitingFor::GameOver { winner } => winner.map(|w| w.0),
        _ => None,
    };
    let last = setup.trace.then(|| Box::new(crate::trace::snapshot(&state, &[])));
    *summary = Some((winner, first, state.turn_number, zone_names(&state, false), zone_names(&state, true), last));
    end
}

/// Per player: names of their cards outside the library (`public == false`),
/// or in public zones only (`public == true`).
fn zone_names(state: &GameState, public: bool) -> [Vec<String>; 2] {
    let mut out = [Vec::new(), Vec::new()];
    for object in state.objects.values() {
        let p = object.owner.0 as usize;
        if p > 1 || object.is_token {
            continue;
        }
        let keep = if public {
            !matches!(object.zone, Zone::Library | Zone::Hand)
        } else {
            object.zone != Zone::Library
        };
        if keep {
            out[p].push(object.name.clone());
        }
    }
    for names in &mut out {
        names.sort();
    }
    out
}

pub fn short_debug(value: &impl std::fmt::Debug) -> String {
    let mut text = format!("{value:?}");
    text.truncate(300);
    text
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic".to_string()
    }
}

fn is_zero(n: &u16) -> bool {
    *n == 0
}

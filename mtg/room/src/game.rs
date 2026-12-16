//! One game of Magic between two decks, each seat driven by an agent.
//!
//! The loop asks phase who must decide (`eligible_ai_decision`), issues the
//! decision contract for that seat, lets the agent choose one candidate (or,
//! for phase's privileged AI, an action), and applies it through phase's
//! contract check. Every choice is recorded so the game replays exactly.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

use engine::ai_support::{apply_ai_action_proposal, AiDecisionContract, AiProposalApplication};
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

/// One recorded choice. Fair agents always pick a candidate index; phase's AI
/// may return an action outside the sorted candidate list, which is stored whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Choice {
    Index(u16),
    Action(Box<GameAction>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decision {
    /// 0 or 1: which player of this game decided.
    pub p: u8,
    pub c: Choice,
    /// Number of candidates offered (0 for privileged choices that bypass them).
    pub n: u16,
    /// The agent's weight per candidate (traced games only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub w: Vec<f32>,
    /// Board and readable options at this decision (traced games only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<Box<crate::trace::TraceStep>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum EndReason {
    GameOver,
    /// Hit `MAX_DECISIONS`; scored as a draw.
    DecisionCap,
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
}

pub struct GameSetup<'a> {
    pub cards: &'a CardPool,
    pub decks: [&'a [String]; 2],
    pub seats: [u8; 2],
    pub memories: [&'a MatchMemory; 2],
    pub seed: u64,
    /// Record weights and a board snapshot at every decision (for the viewer).
    pub trace: bool,
}

/// Play one game. Never panics: an engine panic becomes `EndReason::Panic`.
pub fn play_game(setup: GameSetup<'_>, agents: [&mut dyn Agent; 2]) -> GameRecord {
    let started = Instant::now();
    let mut decisions = Vec::new();
    let mut summary = None;
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        play_inner(&setup, agents, &mut decisions, &mut summary)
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
) -> EndReason {
    let mut state = start(setup.cards, setup.decks, setup.seed);
    let players = both_players();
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
        if decisions.len() >= MAX_DECISIONS {
            break EndReason::DecisionCap;
        }
        let Some((owner, actor)) = eligible_ai_decision(&state, &players) else {
            if settle_headless_contest(&mut state, &players, &mut host_rng) {
                continue;
            }
            break EndReason::Stuck(short_debug(&state.waiting_for));
        };
        let p = actor.0 as usize;
        let contract = AiDecisionContract::issue(&state, owner);
        let agent = &mut *agents[p];
        let snap = setup.trace.then(|| Box::new(crate::trace::snapshot(&state, &contract.candidates)));
        let (action, choice, weights) = if agent.privileged() {
            let Some((action, weights)) = agent.act_privileged(&state, &contract, &mut seat_rngs[p]) else {
                break EndReason::Stuck(format!("privileged agent chose nothing at {}", short_debug(&state.waiting_for)));
            };
            let choice = match contract.candidates.iter().position(|c| c.action == action) {
                Some(i) => Choice::Index(i as u16),
                None => Choice::Action(Box::new(action.clone())),
            };
            (action, choice, weights)
        } else {
            if contract.candidates.is_empty() {
                break EndReason::Stuck(format!("no candidates at {}", short_debug(&state.waiting_for)));
            }
            let obs = PlayObs::new(
                &state,
                actor,
                &contract.candidates,
                setup.decks[p],
                setup.memories[p],
            );
            let decided = agent.act(&obs, &mut seat_rngs[p]);
            let i = decided.index.min(contract.candidates.len() - 1);
            (contract.candidates[i].action.clone(), Choice::Index(i as u16), decided.weights)
        };
        decisions.push(Decision {
            p: p as u8,
            c: choice,
            n: contract.candidates.len().min(u16::MAX as usize) as u16,
            w: if setup.trace { crate::draft::round_weights(&weights) } else { Vec::new() },
            t: snap,
        });
        match apply_ai_action_proposal(&mut state, &contract, actor, action, 0) {
            AiProposalApplication::AppliedAction { .. }
            | AiProposalApplication::AppliedStackPass { .. } => {}
            AiProposalApplication::Stale => break EndReason::Rejected("stale contract".into()),
            AiProposalApplication::Rejected { rejection } => {
                break EndReason::Rejected(short_debug(&rejection))
            }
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

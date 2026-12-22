//! Seat agents: who makes a seat's picks, build and game decisions.
//!
//! An agent is created per seat per event from a spec string:
//! - `random`: uniform picks, a random two-colour build, uniform game actions.
//! - `heuristic`: our own rules-of-thumb drafter, builder and player
//!   (`heuristic.rs`). Fair: it sees only what a human in the seat sees.
//!   The baseline and evaluation anchor.
//! - `phase[:DIFFICULTY][:play[=K]]`: phase's own draft bot, deck suggester
//!   and (with `play`) search AI (`phase_agent.rs`). A baseline in every test.
//! - learned agents plug in by implementing [`Agent`] (net inference lives in
//!   the selfplay layer and only ever receives `PickObs`/`BuildObs`/`PlayObs`).

use std::collections::HashSet;
use std::sync::Arc;

use draft_core::types::DraftCardInstance;
use engine::ai_support::AiDecisionContract;
use engine::types::actions::GameAction;
use engine::types::game_state::GameState;
use engine::types::player::PlayerId;
use rand::seq::SliceRandom;
use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::cards::CardPool;
use crate::obs::{BuildObs, PickObs, PlayObs};

/// A choice among listed options, with the agent's weight for every option
/// (same order as the options; empty if the agent has none to show). Weights
/// are whatever the agent ranks by (a net's probabilities, a heuristic's
/// scores) and are what the viewer draws.
#[derive(Debug, Clone, Default)]
pub struct Decided {
    pub index: usize,
    pub weights: Vec<f32>,
    /// Play decisions only: an answer that need not be on the list, e.g. any
    /// legal declaration of attackers or blockers (phase's list holds few of
    /// them). The engine checks it; if it refuses, `index` is used instead.
    pub free: Option<GameAction>,
}

impl Decided {
    pub fn bare(index: usize) -> Self {
        Self::weighted(index, Vec::new())
    }

    pub fn weighted(index: usize, weights: Vec<f32>) -> Self {
        Self { index, weights, free: None }
    }
}

/// A submitted deck, with the agent's score for each pool card (by pool
/// position) and an optional note on how it built (shown in the viewer).
#[derive(Debug, Clone, Default)]
pub struct Built {
    pub deck: Vec<String>,
    pub pool_weights: Vec<f32>,
    pub note: Option<String>,
}

pub trait Agent {
    /// Spec string this agent was made from; goes into every record.
    fn label(&self) -> String;
    /// Index into `obs.pack`.
    fn pick(&mut self, obs: &PickObs, rng: &mut ChaCha8Rng) -> Decided;
    /// Main deck as card names, basics included, at least `min_deck_size`.
    fn build(&mut self, obs: &BuildObs, rng: &mut ChaCha8Rng) -> Built;
    /// Index into `obs.candidates`. Called for fair agents only.
    fn act(&mut self, obs: &PlayObs, rng: &mut ChaCha8Rng) -> Decided;
    /// True for agents that need the unfiltered state (only the replay agent, which feeds back recorded choices).
    fn privileged(&self) -> bool {
        false
    }
    /// Privileged agents choose here instead of `act`: the action, and a
    /// weight per contract candidate (NaN where the agent gave none).
    fn act_privileged(
        &mut self,
        _full: &GameState,
        _contract: &AiDecisionContract,
        _rng: &mut ChaCha8Rng,
    ) -> Option<(GameAction, Vec<f32>)> {
        None
    }
    /// Called before each game with the seat it plays.
    fn game_start(&mut self, _full: &GameState, _seat: PlayerId) {}
}

/// Make an agent from a spec string.
/// Makes agents for specs this crate does not know (e.g. `net:...` from
/// `mtg/ai`). Returns None for specs it does not handle either.
pub type AgentFactory = fn(&str, &Arc<CardPool>, u64) -> Option<Result<Box<dyn Agent>, String>>;

static EXTRA_AGENTS: std::sync::OnceLock<AgentFactory> = std::sync::OnceLock::new();

/// Register the factory for extra agent kinds (once, before rooms run).
pub fn register_agent_factory(factory: AgentFactory) {
    let _ = EXTRA_AGENTS.set(factory);
}

pub fn make_agent(spec: &str, cards: &Arc<CardPool>, seed: u64) -> Result<Box<dyn Agent>, String> {
    if let Some(made) = EXTRA_AGENTS.get().and_then(|f| f(spec, cards, seed)) {
        return made;
    }
    let (kind, _arg) = spec.split_once(':').unwrap_or((spec, ""));
    match kind {
        "random" => Ok(Box::new(RandomAgent)),
        "heuristic" => Ok(Box::new(crate::heuristic::HeuristicAgent::from_spec(spec, Arc::clone(cards))?)),
        "phase" => Ok(Box::new(crate::phase_agent::PhaseAgent::parse(spec, cards)?)),
        _ => Err(format!(
            "unknown agent '{spec}': use random, heuristic or phase[:DIFFICULTY][:play[=K]]"
        )),
    }
}

// ── random ──────────────────────────────────────────────────────────────────

pub struct RandomAgent;

impl Agent for RandomAgent {
    fn label(&self) -> String {
        "random".into()
    }

    fn pick(&mut self, obs: &PickObs, rng: &mut ChaCha8Rng) -> Decided {
        let n = obs.pack.len();
        Decided::weighted(rng.random_range(0..n), vec![1.0 / n as f32; n])
    }

    fn build(&mut self, obs: &BuildObs, rng: &mut ChaCha8Rng) -> Built {
        Built {
            deck: random_two_colour_build(obs.pool, obs.min_deck_size, rng),
            pool_weights: Vec::new(),
            note: Some("random two-colour build".into()),
        }
    }

    fn act(&mut self, obs: &PlayObs, rng: &mut ChaCha8Rng) -> Decided {
        let n = obs.candidates.len();
        Decided::weighted(rng.random_range(0..n), vec![1.0 / n as f32; n])
    }
}

/// Two random colours, up to 23 spells of those colours (colourless allowed),
/// topped up from the rest, then basics split by colour count.
pub fn random_two_colour_build(pool: &[DraftCardInstance], min_deck: usize, rng: &mut ChaCha8Rng) -> Vec<String> {
    const COLOURS: [(&str, &str); 5] = [
        ("W", "Plains"),
        ("U", "Island"),
        ("B", "Swamp"),
        ("R", "Mountain"),
        ("G", "Forest"),
    ];
    let mut order: Vec<usize> = (0..5).collect();
    order.shuffle(rng);
    let chosen = [order[0], order[1]];
    let on_colour = |card: &DraftCardInstance| {
        card.colors
            .iter()
            .all(|c| chosen.iter().any(|&i| COLOURS[i].0 == c))
    };
    let mut cards: Vec<&DraftCardInstance> = pool.iter().collect();
    cards.shuffle(rng);
    let spells = min_deck.saturating_sub(17).max(1);
    let mut deck: Vec<String> = cards
        .iter()
        .filter(|c| on_colour(c))
        .take(spells)
        .map(|c| c.name.clone())
        .collect();
    for card in cards.iter().filter(|c| !on_colour(c)) {
        if deck.len() >= spells {
            break;
        }
        deck.push(card.name.clone());
    }
    let basics = min_deck - deck.len();
    for i in 0..basics {
        deck.push(COLOURS[chosen[i % 2]].1.to_string());
    }
    deck
}

/// Seats of the two players, for engine calls that take a player set.
pub(crate) fn both_players() -> HashSet<PlayerId> {
    [PlayerId(0), PlayerId(1)].into_iter().collect()
}


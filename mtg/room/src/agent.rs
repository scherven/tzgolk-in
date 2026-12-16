//! Seat agents: who makes a seat's picks, build and game decisions.
//!
//! An agent is created per seat per event from a spec string:
//! - `random`: uniform picks, a random two-colour build, uniform game actions.
//! - `phase:<Difficulty>`: phase's heuristic pick (`bot_pick`), its deck
//!   suggestion and its game AI. **Privileged**: phase's AI reads the full game
//!   state (opponent hand, library order). A sparring partner, not a benchmark.
//! - `phase-fair:<Difficulty>`: the same, with phase's determinizer turned on.
//!   It still samples hidden cards from the opponent's real decklist, so it is
//!   only partly fair; see DESIGN.md §1.
//! - learned agents plug in by implementing [`Agent`] (net inference lives in
//!   the selfplay layer and only ever receives `PickObs`/`BuildObs`/`PlayObs`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use draft_core::types::{DeckAddableCards, DraftCardInstance};
use engine::ai_support::AiDecisionContract;
use engine::types::actions::GameAction;
use engine::types::game_state::GameState;
use engine::types::player::PlayerId;
use phase_ai::config::{create_config_for_players, AiConfig, AiDifficulty, Platform};
use phase_ai::session::AiSession;
use phase_bots::bot_ai::{bot_pick, PackShape, PickEnhancement};
use phase_bots::suggest::suggest_deck;
use rand::seq::SliceRandom;
use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::cards::CardPool;
use crate::obs::{BuildObs, PickObs, PlayObs};

pub trait Agent {
    /// Spec string this agent was made from; goes into every record.
    fn label(&self) -> String;
    /// Index into `obs.pack`.
    fn pick(&mut self, obs: &PickObs, rng: &mut ChaCha8Rng) -> usize;
    /// Main deck as card names, basics included, at least `min_deck_size`.
    fn build(&mut self, obs: &BuildObs, rng: &mut ChaCha8Rng) -> Vec<String>;
    /// Index into `obs.candidates`. Called for fair agents only.
    fn act(&mut self, obs: &PlayObs, rng: &mut ChaCha8Rng) -> usize;
    /// True for agents that need the unfiltered state (phase's AI).
    fn privileged(&self) -> bool {
        false
    }
    /// Privileged agents choose here instead of `act`.
    fn act_privileged(
        &mut self,
        _full: &GameState,
        _contract: &AiDecisionContract,
        _rng: &mut ChaCha8Rng,
    ) -> Option<GameAction> {
        None
    }
    /// Called before each game with the seat it plays.
    fn game_start(&mut self, _full: &GameState, _seat: PlayerId) {}
}

/// Make an agent from a spec string.
pub fn make_agent(spec: &str, cards: &Arc<CardPool>, seed: u64) -> Result<Box<dyn Agent>, String> {
    let (kind, arg) = spec.split_once(':').unwrap_or((spec, ""));
    match kind {
        "random" => Ok(Box::new(RandomAgent)),
        "phase" | "phase-fair" => {
            let difficulty = parse_difficulty(if arg.is_empty() { "Medium" } else { arg })?;
            Ok(Box::new(PhaseAgent::new(
                spec,
                difficulty,
                kind == "phase-fair",
                Arc::clone(cards),
                seed,
            )))
        }
        _ => Err(format!(
            "unknown agent '{spec}': use random, phase:<Difficulty>, phase-fair:<Difficulty>"
        )),
    }
}

fn parse_difficulty(text: &str) -> Result<AiDifficulty, String> {
    Ok(match text.to_ascii_lowercase().as_str() {
        "veryeasy" => AiDifficulty::VeryEasy,
        "easy" => AiDifficulty::Easy,
        "medium" => AiDifficulty::Medium,
        "hard" => AiDifficulty::Hard,
        "veryhard" => AiDifficulty::VeryHard,
        _ => return Err(format!("unknown difficulty '{text}'")),
    })
}

// ── random ──────────────────────────────────────────────────────────────────

pub struct RandomAgent;

impl Agent for RandomAgent {
    fn label(&self) -> String {
        "random".into()
    }

    fn pick(&mut self, obs: &PickObs, rng: &mut ChaCha8Rng) -> usize {
        rng.random_range(0..obs.pack.len())
    }

    fn build(&mut self, obs: &BuildObs, rng: &mut ChaCha8Rng) -> Vec<String> {
        random_two_colour_build(obs.pool, obs.min_deck_size, rng)
    }

    fn act(&mut self, obs: &PlayObs, rng: &mut ChaCha8Rng) -> usize {
        rng.random_range(0..obs.candidates.len())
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

// ── phase heuristic bots ────────────────────────────────────────────────────

pub struct PhaseAgent {
    spec: String,
    difficulty: AiDifficulty,
    fair: bool,
    cards: Arc<CardPool>,
    seed: u64,
    config: Option<AiConfig>,
    session: Option<Arc<AiSession>>,
}

impl PhaseAgent {
    fn new(spec: &str, difficulty: AiDifficulty, fair: bool, cards: Arc<CardPool>, seed: u64) -> Self {
        Self {
            spec: spec.to_string(),
            difficulty,
            fair,
            cards,
            seed,
            config: None,
            session: None,
        }
    }
}

impl Agent for PhaseAgent {
    fn label(&self) -> String {
        self.spec.clone()
    }

    fn pick(&mut self, obs: &PickObs, rng: &mut ChaCha8Rng) -> usize {
        let shape = PackShape {
            pack_number: obs.pack_number,
            cards_in_pack: obs.pack.len() as u8 + obs.pick_number,
        };
        bot_pick(
            obs.pack,
            self.difficulty,
            obs.pool,
            Some(&self.cards.db),
            PickEnhancement::Off,
            shape,
            rng,
        )
    }

    fn build(&mut self, obs: &BuildObs, rng: &mut ChaCha8Rng) -> Vec<String> {
        let suggested = suggest_deck(
            obs.pool,
            self.difficulty,
            Some(&self.cards.db),
            obs.min_deck_size,
            0,
            &DeckAddableCards::standard_basics(),
        );
        let mut deck = suggested.main_deck;
        let mut lands: Vec<(String, u8)> = suggested.lands.into_iter().collect();
        lands.sort();
        for (name, count) in lands {
            deck.extend(std::iter::repeat_n(name, count as usize));
        }
        if deck.len() < obs.min_deck_size {
            // suggest_deck always reaches 40 for a normal pool; fall back rather than fail.
            return random_two_colour_build(obs.pool, obs.min_deck_size, rng);
        }
        deck
    }

    fn act(&mut self, obs: &PlayObs, rng: &mut ChaCha8Rng) -> usize {
        rng.random_range(0..obs.candidates.len())
    }

    fn privileged(&self) -> bool {
        true
    }

    fn game_start(&mut self, full: &GameState, _seat: PlayerId) {
        let mut config = create_config_for_players(self.difficulty, Platform::Native, 2)
            .into_measurement(self.seed);
        if self.fair && config.search.determinization_samples == 0 {
            config.search.determinization_samples = 4;
        }
        self.config = Some(config);
        self.session = Some(AiSession::arc_from_game(full));
    }

    fn act_privileged(
        &mut self,
        full: &GameState,
        contract: &AiDecisionContract,
        rng: &mut ChaCha8Rng,
    ) -> Option<GameAction> {
        let config = self.config.as_ref()?;
        let session = self.session.as_ref()?;
        phase_ai::search::choose_action_with_issued_contract(full, config, rng, session, contract)
    }
}

/// Seats of the two players, for engine calls that take a player set.
pub(crate) fn both_players() -> HashSet<PlayerId> {
    [PlayerId(0), PlayerId(1)].into_iter().collect()
}

#[allow(dead_code)]
pub(crate) type Configs = HashMap<PlayerId, AiConfig>;

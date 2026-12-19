//! `phase[:DIFFICULTY][:play[=K]]`: phase's own draft-bot AI as a seat.
//!
//! - **Picks** follow phase's `draft-wasm` bot (`bot_ai::pick_by_evaluation`)
//!   for sets without a phase draft profile (all of ours; phase ships profiles
//!   only for the Mirrodin and Kamigawa blocks):
//!   score = `draft_eval::evaluate_draft_card_default` + `rarity_prior`
//!   + colour discipline (+4 on-colour, VeryHard +6 / −2 off-colour; colourless +1)
//!   + curve bonus.
//!   That module is private to `draft-wasm`, so the 40 lines are ported
//!   verbatim below; the card evaluator itself is phase's public one.
//! - **Builds** with phase's deck suggester, compiled straight from phase's
//!   source file (`draft-wasm/src/suggest.rs`) so it tracks phase main.
//! - **Plays** with our heuristic unless `play` is given. Then it uses phase's
//!   search AI (`phase_ai::search`) at the same difficulty. Bare `play` reads the
//!   full state: perfect information, as every phase preset ships (it cheats).
//!   `play=K` is the fair arm: before every decision the opponent's hidden
//!   cards (hand and library) are resampled with phase's own
//!   `determinize_opponents`, so no part of phase's AI (search, combat AI,
//!   policies) ever sees the real hidden cards; inside search phase then
//!   averages over K further resamples (`determinization_samples = K`).
//!   Residual leak: the resampling draws from the opponent's real decklist
//!   (minus public cards), which a Bo1 player would not know exactly.
//!
//! `hdraft`: our heuristic drafts and builds instead (to compare players on
//! the same kind of decks).
//!
//! Spec examples: `phase` (Hard), `phase:veryhard`, `phase:medium:play`,
//! `phase:hard:play=4`, `phase:hard:play=1:hdraft`.

use std::sync::Arc;

use engine::ai_support::AiDecisionContract;
use engine::types::actions::GameAction;
use engine::types::game_state::GameState;
use engine::types::player::PlayerId;
use phase_ai::config::{create_config, AiConfig, AiDifficulty, Platform};
use phase_ai::draft_eval;
use phase_ai::session::AiSession;
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::{ChaCha20Rng, ChaCha8Rng};

use draft_core::types::{DeckAddableCards, DraftCardInstance};

use crate::agent::{Agent, Built, Decided};
use crate::cards::CardPool;
use crate::heuristic::HeuristicAgent;
use crate::obs::{BuildObs, PickObs, PlayObs};

#[allow(dead_code, clippy::all)]
#[path = "../../phase.nosync/crates/draft-wasm/src/suggest.rs"]
mod phase_suggest;

pub struct PhaseAgent {
    spec: String,
    cards: Arc<CardPool>,
    difficulty: AiDifficulty,
    /// Some: phase's search plays the games.
    play: Option<AiConfig>,
    /// play=K: hide the opponent's real hidden cards before phase decides.
    fair: bool,
    /// Our heuristic drafts and builds.
    hdraft: bool,
    seat: PlayerId,
    session: Option<Arc<AiSession>>,
    fallback: HeuristicAgent,
}

impl PhaseAgent {
    pub fn parse(spec: &str, cards: &Arc<CardPool>) -> Result<Self, String> {
        let mut difficulty = AiDifficulty::Hard;
        let mut play = None;
        let mut hdraft = false;
        for part in spec.split(':').skip(1).filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            match k.to_ascii_lowercase().as_str() {
                "veryeasy" => difficulty = AiDifficulty::VeryEasy,
                "easy" => difficulty = AiDifficulty::Easy,
                "medium" => difficulty = AiDifficulty::Medium,
                "hard" => difficulty = AiDifficulty::Hard,
                "veryhard" => difficulty = AiDifficulty::VeryHard,
                "hdraft" => hdraft = true,
                "play" => play = Some(if v.is_empty() { 0 } else { v.parse::<u32>().map_err(|_| format!("phase agent: bad play={v}"))? }),
                _ => return Err(format!("phase agent: unknown part '{part}' (difficulty, play[=K], hdraft)")),
            }
        }
        let fair = play.is_some_and(|k| k > 0);
        let play = play.map(|k| {
            let mut c = create_config(difficulty, Platform::Native);
            c.search.determinization_samples = k;
            c
        });
        Ok(Self {
            spec: spec.to_string(),
            cards: Arc::clone(cards),
            difficulty,
            play,
            fair,
            hdraft,
            seat: PlayerId(0),
            session: None,
            fallback: HeuristicAgent::new(Arc::clone(cards)),
        })
    }

    /// phase `bot_ai::card_quality`.
    fn quality(&self, card: &DraftCardInstance) -> f64 {
        self.cards.db.get_face_by_name(&card.name).map(draft_eval::evaluate_draft_card_default).unwrap_or(0.0)
            + draft_eval::rarity_prior(&card.rarity)
    }
}

/// phase `bot_ai::curve_bonus`.
fn curve_bonus(cmc: u8, pick_number: u8) -> i8 {
    let early = pick_number < 15;
    match cmc {
        2 | 3 => if early { 2 } else { 1 },
        4 => 1,
        0 | 1 | 5 => 0,
        _ => if early { -1 } else { 0 },
    }
}

impl Agent for PhaseAgent {
    fn label(&self) -> String {
        self.spec.clone()
    }

    /// phase `bot_ai::pick_by_evaluation` → `eval_score` (no set profile).
    fn pick(&mut self, obs: &PickObs, rng: &mut ChaCha8Rng) -> Decided {
        if self.hdraft {
            return self.fallback.pick(obs, rng);
        }
        let colors: Vec<&[String]> = obs.pool.iter().map(|c| c.colors.as_slice()).collect();
        let preferred = draft_eval::dominant_colors(&colors, 3);
        let strict = matches!(self.difficulty, AiDifficulty::VeryHard | AiDifficulty::CEDH);
        let (on, off) = if strict { (6.0, -2.0) } else { (4.0, 0.0) };
        let pick_number = obs.pool.len() as u8;
        let weights: Vec<f32> = obs
            .pack
            .iter()
            .map(|card| {
                let colour = if card.colors.is_empty() {
                    1.0
                } else if preferred.is_empty() {
                    0.0
                } else if card.colors.iter().any(|c| preferred.contains(c)) {
                    on
                } else {
                    off
                };
                (self.quality(card) + colour + f64::from(curve_bonus(card.cmc, pick_number))) as f32
            })
            .collect();
        // phase takes the max with `max_by` (ties: the last); keep that.
        let index = (0..weights.len()).fold(0, |b, i| if weights[i] >= weights[b] { i } else { b });
        Decided { index, weights }
    }

    fn build(&mut self, obs: &BuildObs, rng: &mut ChaCha8Rng) -> Built {
        if self.hdraft {
            return self.fallback.build(obs, rng);
        }
        let s = phase_suggest::suggest_deck(
            obs.pool,
            self.difficulty,
            Some(&self.cards.db),
            obs.min_deck_size,
            0,
            &DeckAddableCards::standard_basics(),
        );
        let mut deck = s.main_deck.clone();
        let mut lands: Vec<_> = s.lands.iter().collect();
        lands.sort();
        for (name, n) in lands {
            deck.extend(std::iter::repeat_n(name.clone(), *n as usize));
        }
        Built {
            deck,
            pool_weights: obs.pool.iter().map(|c| self.quality(c) as f32).collect(),
            note: Some(format!("phase suggest_deck ({:?})", self.difficulty)),
        }
    }

    fn act(&mut self, obs: &PlayObs, rng: &mut ChaCha8Rng) -> Decided {
        self.fallback.act(obs, rng)
    }

    fn privileged(&self) -> bool {
        self.play.is_some()
    }

    fn game_start(&mut self, full: &GameState, seat: PlayerId) {
        self.seat = seat;
        self.session = self.play.is_some().then(|| AiSession::arc_from_game(full));
    }

    fn act_privileged(
        &mut self,
        full: &GameState,
        contract: &AiDecisionContract,
        rng: &mut ChaCha8Rng,
    ) -> Option<(GameAction, Vec<f32>)> {
        let config = self.play.as_ref()?;
        let session = self.session.get_or_insert_with(|| AiSession::arc_from_game(full)).clone();
        let action = if self.fair {
            let mut r = ChaCha20Rng::seed_from_u64(rng.random());
            let seen = phase_ai::determinize::determinize_opponents(full, self.seat, &mut r);
            phase_ai::search::choose_action_with_issued_contract(&seen, config, rng, &session, contract)?
        } else {
            phase_ai::search::choose_action_with_issued_contract(full, config, rng, &session, contract)?
        };
        Some((action, vec![f32::NAN; contract.candidates.len()]))
    }
}


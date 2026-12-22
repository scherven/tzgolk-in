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
//! `temp=T` (with `play`): phase's softmax temperature over its candidate
//! scores instead of the preset's (Hard 0.5); `temp=0` takes the top score.
//!
//! `depth=`, `nodes=`, `branch=`, `rollout=`, `samples=`, `budget=MS` (with
//! `play`): phase's search sizes (Hard: 3, 48, 5, 2, 1, 1500 ms; budget=0
//! removes the wall-clock cap, which otherwise cuts searches short under load).
//!
//! `noeffect`: strike casts that, simulated on a copy to resolution, change
//! nothing but the mana paid (`timing::cast_does_nothing`).
//!
//! `timing`: our spell-timing rule (`timing.rs`) narrows the candidates
//! phase searches.
//!
//! `hdraft`: our heuristic drafts and builds instead (to compare players on
//! the same kind of decks).
//!
//! `cfg=PATH` (with `play`): tuned numbers on top of the difficulty preset,
//! for our Limited version of phase's `ai_tune` (`mtg/tools/tune_phase.py`).
//! JSON keys, each optional: `weight_mult` {EvalWeights field: factor, applied
//! to the early, mid and late sets alike}, `profile` {risk_tolerance,
//! interaction_patience, stabilize_bias}, `keyword_bonuses` and
//! `policy_penalties` {field: value}.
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
    /// `timing`: our spell-timing rule on top of phase's search (`timing.rs`).
    timing: Option<crate::timing::Timing>,
}

impl PhaseAgent {
    pub fn parse(spec: &str, cards: &Arc<CardPool>) -> Result<Self, String> {
        let mut difficulty = AiDifficulty::Hard;
        let mut play = None;
        let mut hdraft = false;
        let mut cfg = None;
        let mut timing = false;
        let mut noeffect = false;
        let mut temp: Option<f64> = None;
        let mut search: Vec<(String, u32)> = Vec::new();
        for part in spec.split(':').skip(1).filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            match k.to_ascii_lowercase().as_str() {
                "veryeasy" => difficulty = AiDifficulty::VeryEasy,
                "easy" => difficulty = AiDifficulty::Easy,
                "medium" => difficulty = AiDifficulty::Medium,
                "hard" => difficulty = AiDifficulty::Hard,
                "veryhard" => difficulty = AiDifficulty::VeryHard,
                "hdraft" => hdraft = true,
                "timing" => timing = true,
                "noeffect" => noeffect = true,
                "depth" | "nodes" | "branch" | "rollout" | "samples" | "budget" => {
                    search.push((k.to_ascii_lowercase(), v.parse::<u32>().map_err(|_| format!("phase agent: bad {part}"))?))
                }
                "temp" => temp = Some(v.parse::<f64>().map_err(|_| format!("phase agent: bad temp={v}"))?),
                "cfg" => cfg = Some(v.to_string()),
                "play" => play = Some(if v.is_empty() { 0 } else { v.parse::<u32>().map_err(|_| format!("phase agent: bad play={v}"))? }),
                _ => return Err(format!("phase agent: unknown part '{part}' (difficulty, play[=K], hdraft, cfg=PATH, timing, noeffect, temp=T, depth/nodes/branch/rollout/samples/budget=N)")),
            }
        }
        let fair = play.is_some_and(|k| k > 0);
        if (temp.is_some() || !search.is_empty()) && play.is_none() {
            return Err("phase agent: temp= and search sizes need play".into());
        }
        let play = match play {
            None if cfg.is_some() => return Err("phase agent: cfg= needs play".into()),
            None => None,
            Some(k) => {
                let mut c = create_config(difficulty, Platform::Native);
                c.search.determinization_samples = k;
                if let Some(path) = &cfg {
                    apply_cfg(&mut c, path)?;
                }
                if let Some(t) = temp {
                    // 0 = always the top-scored candidate (phase's selector falls
                    // back to its argmax when the softmax weights are not finite).
                    c.temperature = t;
                }
                for (k, n) in &search {
                    let n = *n;
                    match k.as_str() {
                        "depth" => c.search.max_depth = n,
                        "nodes" => c.search.max_nodes = n,
                        "branch" => c.search.max_branching = n,
                        "rollout" => c.search.rollout_depth = n,
                        "samples" => c.search.rollout_samples = n,
                        // ms per decision; 0 = no wall-clock cap (node caps only).
                        _ => c.search.time_budget_ms = (n > 0).then_some(n),
                    }
                }
                Some(c)
            }
        };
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
            timing: (timing || noeffect).then(|| {
                let mut t = crate::timing::Timing::new(Arc::clone(cards));
                t.text_rules = timing;
                t.no_effect = noeffect;
                t
            }),
        })
    }

    /// The search config, when phase plays (for diagnostics).
    pub fn play_config(&self) -> Option<&AiConfig> {
        self.play.as_ref()
    }

    /// phase `bot_ai::card_quality`.
    fn quality(&self, card: &DraftCardInstance) -> f64 {
        self.cards.db.get_face_by_name(&card.name).map(draft_eval::evaluate_draft_card_default).unwrap_or(0.0)
            + draft_eval::rarity_prior(&card.rarity)
    }
}

/// `cfg=PATH`: overlay tuned numbers on a preset (see the module docs).
fn apply_cfg(c: &mut AiConfig, path: &str) -> Result<(), String> {
    use serde_json::Value;
    let err = |e: String| format!("phase agent cfg {path}: {e}");
    let text = std::fs::read_to_string(path).map_err(|e| err(e.to_string()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| err(e.to_string()))?;
    fn patch<T: serde::Serialize + serde::de::DeserializeOwned>(t: &T, p: &Value, mult: bool) -> Result<T, String> {
        let mut base = serde_json::to_value(t).map_err(|e| e.to_string())?;
        let (Some(obj), Some(p)) = (base.as_object_mut(), p.as_object()) else { return Err("expected objects".into()) };
        for (k, x) in p {
            let x = x.as_f64().ok_or_else(|| format!("{k}: not a number"))?;
            let old = obj.get(k).and_then(Value::as_f64).ok_or_else(|| format!("unknown field {k}"))?;
            let new = if mult { old * x } else { x };
            obj.insert(k.clone(), serde_json::Number::from_f64(new).map(Value::Number).ok_or_else(|| format!("{k}: not finite"))?);
        }
        serde_json::from_value(base).map_err(|e| e.to_string())
    }
    if let Some(m) = v.get("weight_mult") {
        c.weights.early = patch(&c.weights.early, m, true).map_err(err)?;
        c.weights.mid = patch(&c.weights.mid, m, true).map_err(err)?;
        c.weights.late = patch(&c.weights.late, m, true).map_err(err)?;
    }
    if let Some(m) = v.get("keyword_bonuses") {
        c.keyword_bonuses = patch(&c.keyword_bonuses, m, false).map_err(err)?;
    }
    if let Some(m) = v.get("policy_penalties") {
        c.policy_penalties = patch(&c.policy_penalties, m, false).map_err(err)?;
    }
    if let Some(p) = v.get("profile").and_then(Value::as_object) {
        for (k, x) in p {
            let x = x.as_f64().ok_or_else(|| err(format!("profile.{k}: not a number")))?;
            match k.as_str() {
                "risk_tolerance" => c.profile.risk_tolerance = x,
                "interaction_patience" => c.profile.interaction_patience = x,
                "stabilize_bias" => c.profile.stabilize_bias = x,
                _ => return Err(err(format!("unknown profile field {k}"))),
            }
        }
    }
    Ok(())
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
        Decided::weighted(index, weights)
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
        let nan = vec![f32::NAN; contract.candidates.len()];
        // Timing rule: judged on the real state (only the seat's own hand and
        // public facts are read), then phase searches the remaining candidates.
        let mut narrowed;
        let original = contract;
        let mut contract = contract;
        if let Some(t) = self.timing.as_mut() {
            let v = t.judge(full, self.seat, &contract.candidates);
            if let Some(i) = v.forced {
                return Some((contract.candidates[i].action.clone(), nan));
            }
            if !v.struck.is_empty() {
                narrowed = contract.clone();
                narrowed.candidates = contract.candidates.iter().enumerate().filter(|(i, _)| !v.struck.contains(i)).map(|(_, c)| c.clone()).collect();
                contract = &narrowed;
            }
        }
        let struck_any = !std::ptr::eq(contract, original);
        let action = if self.fair {
            let mut r = ChaCha20Rng::seed_from_u64(rng.random());
            let seen = phase_ai::determinize::determinize_opponents(full, self.seat, &mut r);
            phase_ai::search::choose_action_with_issued_contract(&seen, config, rng, &session, contract)
        } else {
            phase_ai::search::choose_action_with_issued_contract(full, config, rng, &session, contract)
        };
        // With candidates struck, phase may decline to choose (its own picks
        // are bound to the engine's full domain): pass if it can, else take
        // the first candidate left.
        let action = match action {
            Some(a) => a,
            None if struck_any => contract
                .candidates
                .iter()
                .find(|c| matches!(c.action, GameAction::PassPriority))
                .or(contract.candidates.first())?
                .action
                .clone(),
            None => return None,
        };
        Some((action, nan))
    }
}


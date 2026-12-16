//! Deck strength in Rust: the same linear Bradley–Terry model as
//! `train/deck_strength.py` (read from its output), for draft and build
//! rewards computed inside selfplay. See REWARDS.md §3.
//!
//!   s(D) = Σ_card count·w_card + w_#lands·(basics)
//!   S(D) = mean over the field F of σ(s(D) − s_F)
//!   S*(P) = S(greedy best deck from pool P)   (stand-in for the builder)

use std::collections::HashMap;
use std::sync::Arc;

use mtg_room::cards::CardPool;
use mtg_room::heuristic::card_value;
use mtg_room::vocab::{Vocab, BASICS};

pub const SPELLS: usize = 23;
pub const LANDS: usize = 17;

pub struct DeckModel {
    weights: HashMap<String, f32>,
    lands_weight: f32,
    field: Vec<f32>,
    pub source: String,
}

impl DeckModel {
    pub fn load(path: &str) -> Result<DeckModel, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        let w = v["model"]["weights"].as_object().ok_or(format!("{path}: no model.weights"))?;
        let mut weights: HashMap<String, f32> = w.iter().map(|(k, x)| (k.clone(), x.as_f64().unwrap_or(0.0) as f32)).collect();
        let lands_weight = weights.remove("#lands").unwrap_or(0.0);
        let field: Vec<f32> = v["decks"]
            .as_object()
            .map(|d| d.values().filter_map(|x| x["s"].as_f64()).map(|x| x as f32).collect())
            .unwrap_or_default();
        Ok(DeckModel { weights, lands_weight, field, source: path.to_string() })
    }

    /// Before any games: heuristic card values as weights, an empty field
    /// (S then is σ(s − mean) against a deck of average heuristic value).
    pub fn heuristic(vocab: &Vocab, cards: &Arc<CardPool>) -> DeckModel {
        let _ = cards;
        let weights: HashMap<String, f32> = vocab
            .names
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, n)| !BASICS.contains(&n.as_str()))
            .map(|(i, n)| (n.clone(), 0.1 * card_value(&vocab.features[i], "common")))
            .collect();
        let mut vals: Vec<f32> = weights.values().copied().collect();
        vals.sort_by(|a, b| b.total_cmp(a));
        let typical: f32 = vals.iter().skip(vals.len() / 4).take(SPELLS).sum();
        DeckModel { weights, lands_weight: 0.0, field: vec![typical], source: "heuristic".into() }
    }

    pub fn weight(&self, name: &str) -> f32 {
        self.weights.get(name).copied().unwrap_or(0.0)
    }

    pub fn s<'a>(&self, deck: impl IntoIterator<Item = &'a str>) -> f32 {
        let mut s = 0.0;
        for name in deck {
            if BASICS.contains(&name) {
                s += self.lands_weight;
            } else {
                s += self.weight(name);
            }
        }
        s
    }

    /// S(D): expected win rate against the field.
    pub fn strength<'a>(&self, deck: impl IntoIterator<Item = &'a str>) -> f32 {
        let s = self.s(deck);
        if self.field.is_empty() {
            return sigmoid(s);
        }
        self.field.iter().map(|f| sigmoid(s - f)).sum::<f32>() / self.field.len() as f32
    }

    /// The greedy deck from a (partial) pool: best spells by weight, then lands.
    pub fn greedy<'a>(&self, pool: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        let mut spells: Vec<&str> = pool.into_iter().filter(|c| !BASICS.contains(c)).collect();
        spells.sort_by(|a, b| self.weight(b).total_cmp(&self.weight(a)));
        spells.truncate(SPELLS);
        let n = spells.len();
        spells.extend(std::iter::repeat_n("Plains", LANDS + SPELLS - n));
        spells
    }

    /// S*(P), also Φ(P) for a partial pool.
    pub fn pool_strength<'a>(&self, pool: impl IntoIterator<Item = &'a str>) -> f32 {
        let deck = self.greedy(pool);
        self.strength(deck)
    }
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

//! Deck strength in Rust: the same linear Bradley–Terry model as
//! `train/deck_strength.py` (read from its output), for draft and build
//! rewards computed inside selfplay. See REWARDS.md §3.
//!
//!   s(D) = Σ_card count·w_card + w_#lands·(basics) + w_colors[#colours]
//!   S(D) = mean over the field F of σ(s(D) − s_F)
//!   S*(P) = S(greedy best deck from pool P)   (stand-in for the builder)
//!
//! #colours counts the colours in the mana costs of the deck's nonland cards.
//! The greedy deck tries every colour pair (and mono-colour) and keeps the
//! best, so a pool of strong cards in five colours is not mistaken for a deck.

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
    /// By number of colours (0..=5) in the nonland cards' mana costs.
    colors_weight: [f32; 6],
    /// Colour mask (W U B R G = bits 0..4) of each nonland card's mana cost.
    card_colors: HashMap<String, u8>,
    field: Vec<f32>,
    pub source: String,
}

impl DeckModel {
    pub fn load(path: &str, vocab: &Vocab) -> Result<DeckModel, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        let w = v["model"]["weights"].as_object().ok_or(format!("{path}: no model.weights"))?;
        let mut weights: HashMap<String, f32> = w.iter().map(|(k, x)| (k.clone(), x.as_f64().unwrap_or(0.0) as f32)).collect();
        let lands_weight = weights.remove("#lands").unwrap_or(0.0);
        let mut colors_weight = [0f32; 6];
        if let Some(c) = v["model"]["colors"].as_object() {
            for (k, x) in c {
                if let Ok(i) = k.parse::<usize>() {
                    if i < 6 {
                        colors_weight[i] = x.as_f64().unwrap_or(0.0) as f32;
                    }
                }
            }
        }
        let field: Vec<f32> = v["decks"]
            .as_object()
            .map(|d| d.values().filter_map(|x| x["s"].as_f64()).map(|x| x as f32).collect())
            .unwrap_or_default();
        Ok(DeckModel { weights, lands_weight, colors_weight, card_colors: card_colors(vocab), field, source: path.to_string() })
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
        DeckModel {
            weights,
            lands_weight: 0.0,
            colors_weight: [0.0; 6],
            card_colors: card_colors(vocab),
            field: vec![typical],
            source: "heuristic".into(),
        }
    }

    pub fn weight(&self, name: &str) -> f32 {
        self.weights.get(name).copied().unwrap_or(0.0)
    }

    pub fn s<'a>(&self, deck: impl IntoIterator<Item = &'a str>) -> f32 {
        let mut s = 0.0;
        let mut mask = 0u8;
        for name in deck {
            if BASICS.contains(&name) {
                s += self.lands_weight;
            } else {
                s += self.weight(name);
                mask |= self.colors(name);
            }
        }
        s + self.colors_weight[mask.count_ones() as usize]
    }

    pub fn colors(&self, name: &str) -> u8 {
        self.card_colors.get(name).copied().unwrap_or(0)
    }

    /// S(D): expected win rate against the field.
    pub fn strength<'a>(&self, deck: impl IntoIterator<Item = &'a str>) -> f32 {
        let s = self.s(deck);
        if self.field.is_empty() {
            return sigmoid(s);
        }
        self.field.iter().map(|f| sigmoid(s - f)).sum::<f32>() / self.field.len() as f32
    }

    /// The greedy deck from a (partial) pool: for each colour pair (and each
    /// single colour), its best on-colour spells by weight, then lands; the
    /// pair whose deck scores highest.
    pub fn greedy<'a>(&self, pool: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        let mut spells: Vec<&str> = pool.into_iter().filter(|c| !BASICS.contains(c)).collect();
        spells.sort_by(|a, b| self.weight(b).total_cmp(&self.weight(a)));
        let mut best: Option<(f32, Vec<&str>)> = None;
        for allowed in 0u8..32 {
            if allowed.count_ones() > 2 {
                continue;
            }
            let mut deck: Vec<&str> =
                spells.iter().copied().filter(|c| self.colors(c) & !allowed == 0).take(SPELLS).collect();
            let n = deck.len();
            deck.extend(std::iter::repeat_n("Plains", LANDS + SPELLS - n));
            let s = self.s(deck.iter().copied());
            if best.as_ref().is_none_or(|(b, _)| s > *b) {
                best = Some((s, deck));
            }
        }
        best.map(|(_, d)| d).unwrap_or_default()
    }

    /// S*(P), also Φ(P) for a partial pool.
    pub fn pool_strength<'a>(&self, pool: impl IntoIterator<Item = &'a str>) -> f32 {
        let deck = self.greedy(pool);
        self.strength(deck)
    }
}

/// Colour mask of each nonland card's mana cost (Vocab feature bytes 1..=5
/// are the W U B R G pips, 13 is "land").
fn card_colors(vocab: &Vocab) -> HashMap<String, u8> {
    vocab
        .names
        .iter()
        .zip(&vocab.features)
        .skip(1)
        .filter(|(_, f)| f[13] == 0)
        .map(|(n, f)| (n.clone(), (0..5).filter(|&k| f[1 + k] > 0).fold(0u8, |m, k| m | (1 << k))))
        .collect()
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

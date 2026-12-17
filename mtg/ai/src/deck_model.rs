//! Deck strength in Rust: the same logistic model as
//! `train/human_deck_strength.py` (read from its output), for draft and build
//! rewards computed inside selfplay. See REWARDS.md §3.
//!
//!   s(D) = Σ_card count·w_card + w_colors[#colours] + Σ_g w_g[bin_g(D)]
//!   S(D) = mean over the field F of σ(s(D) − s_F)
//!   S*(P) = S(best deck the builder finds in pool P)
//!
//! #colours counts the colours in the mana costs of the deck's nonland cards.
//! The shape groups g bin creatures, cheap spells (mana value ≤ 2), expensive
//! spells (≥ 5) and lands, as the Python fit does.
//!
//! The builder tries every colour pair (and mono-colour). For each it starts
//! from the best cards by weight and swaps cards while s rises, staying inside
//! the model's support: the range of creatures, cheap and expensive spells,
//! lands and spells that humans' decks cover. The model only knows decks in
//! that range, so a deck of 23 removal spells is not scored as a great deck.
//! A pool that cannot fill a deck inside it pays OFF_SUPPORT per card outside.
//! Models without shape or support (older files) keep the old greedy deck.

use std::collections::HashMap;
use std::sync::Arc;

use mtg_room::cards::CardPool;
use mtg_room::heuristic::card_value;
use mtg_room::vocab::{Vocab, BASICS};

pub const SPELLS: usize = 23;
pub const LANDS: usize = 17;
const DECK: i32 = 40;
/// Logit charged per card outside the support (no human data there). About
/// two playable cards' weight, so missing creatures costs like missing cards.
const OFF_SUPPORT: f32 = 0.1;
/// The shape features, in the order of `Counts` and of the Python SHAPE.
const FEATURES: [&str; 4] = ["creatures", "cheap", "expensive", "lands"];
const TABLE: usize = 4096;

/// What the model needs of a card: colour mask of its mana cost (nonland;
/// for a land, of the colours it makes), land, creature (nonland), mana value.
#[derive(Clone, Copy, Default)]
struct Info {
    colors: u8,
    land: bool,
    creature: bool,
    mv: u8,
}

impl Info {
    /// Its contribution to the shape counts.
    fn counts(&self) -> Counts {
        if self.land {
            return [0, 0, 0, 1];
        }
        [i32::from(self.creature), i32::from(self.mv <= 2), i32::from(self.mv >= 5), 0]
    }
}

type Counts = [i32; 4];

struct Group {
    feature: usize,
    upper: Vec<i32>,
    w: Vec<f32>,
}

#[derive(Clone, Copy)]
struct Support {
    lo: Counts,
    hi: Counts,
    spells: (i32, i32),
}

pub struct DeckModel {
    weights: HashMap<String, f32>,
    lands_weight: f32,
    /// By number of colours (0..=5) in the nonland cards' mana costs.
    colors_weight: [f32; 6],
    info: HashMap<String, Info>,
    shape: Vec<Group>,
    support: Option<Support>,
    /// S as a function of s: (s at index 0, step, values).
    table: (f32, f32, Vec<f32>),
    pub source: String,
}

impl DeckModel {
    pub fn load(path: &str, vocab: &Vocab) -> Result<DeckModel, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        let m = &v["model"];
        let w = m["weights"].as_object().ok_or(format!("{path}: no model.weights"))?;
        let mut weights: HashMap<String, f32> = w.iter().map(|(k, x)| (k.clone(), x.as_f64().unwrap_or(0.0) as f32)).collect();
        let lands_weight = weights.remove("#lands").unwrap_or(0.0);
        let mut colors_weight = [0f32; 6];
        if let Some(c) = m["colors"].as_object() {
            for (k, x) in c {
                if let Ok(i) = k.parse::<usize>() {
                    if i < 6 {
                        colors_weight[i] = x.as_f64().unwrap_or(0.0) as f32;
                    }
                }
            }
        }
        let ints = |x: &serde_json::Value| -> Vec<i32> {
            x.as_array().map(|a| a.iter().filter_map(|y| y.as_i64()).map(|y| y as i32).collect()).unwrap_or_default()
        };
        let mut shape = Vec::new();
        for g in m["shape"].as_array().into_iter().flatten() {
            let name = g["feature"].as_str().unwrap_or("");
            let feature = FEATURES.iter().position(|&f| f == name).ok_or(format!("{path}: unknown shape feature {name}"))?;
            let upper = ints(&g["upper"]);
            let w: Vec<f32> = g["w"].as_array().into_iter().flatten().filter_map(|y| y.as_f64()).map(|y| y as f32).collect();
            if w.len() != upper.len() + 1 {
                return Err(format!("{path}: shape {name}: {} weights for {} bounds", w.len(), upper.len()));
            }
            shape.push(Group { feature, upper, w });
        }
        let support = m["support"].as_object().map(|s| {
            let mut lo = [i32::MIN; 4];
            let mut hi = [i32::MAX; 4];
            for (k, name) in FEATURES.iter().enumerate() {
                if let [a, b] = ints(&s.get(*name).cloned().unwrap_or_default())[..] {
                    lo[k] = a;
                    hi[k] = b;
                }
            }
            let spells = match ints(&s.get("spells").cloned().unwrap_or_default())[..] {
                [a, b] => (a, b),
                _ => (SPELLS as i32, SPELLS as i32),
            };
            if lo[3] == i32::MIN {
                lo[3] = LANDS as i32;
                hi[3] = LANDS as i32;
            }
            Support { lo, hi, spells }
        });
        let field: Vec<f32> = v["decks"]
            .as_object()
            .map(|d| d.values().filter_map(|x| x["s"].as_f64()).map(|x| x as f32).collect())
            .unwrap_or_default();
        Ok(DeckModel::new(weights, lands_weight, colors_weight, info(vocab), shape, support, field, path.to_string()))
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
        DeckModel::new(weights, 0.0, [0.0; 6], info(vocab), Vec::new(), None, vec![typical], "heuristic".into())
    }

    #[allow(clippy::too_many_arguments)]
    fn new(
        weights: HashMap<String, f32>,
        lands_weight: f32,
        colors_weight: [f32; 6],
        info: HashMap<String, Info>,
        shape: Vec<Group>,
        support: Option<Support>,
        field: Vec<f32>,
        source: String,
    ) -> DeckModel {
        let exact = |s: f32| -> f32 {
            if field.is_empty() {
                sigmoid(s)
            } else {
                field.iter().map(|f| sigmoid(s - f)).sum::<f32>() / field.len() as f32
            }
        };
        let lo = field.iter().copied().fold(0.0f32, f32::min) - 12.0;
        let hi = field.iter().copied().fold(0.0f32, f32::max) + 12.0;
        let step = (hi - lo) / (TABLE - 1) as f32;
        let values = (0..TABLE).map(|i| exact(lo + step * i as f32)).collect();
        DeckModel { weights, lands_weight, colors_weight, info, shape, support, table: (lo, step, values), source }
    }

    pub fn weight(&self, name: &str) -> f32 {
        self.weights.get(name).copied().unwrap_or(0.0)
    }

    fn info(&self, name: &str) -> Info {
        if BASICS.contains(&name) {
            return Info { land: true, ..Info::default() };
        }
        self.info.get(name).copied().unwrap_or_default()
    }

    fn shape_score(&self, c: &Counts) -> f32 {
        self.shape.iter().map(|g| g.w[g.upper.iter().filter(|&&u| u < c[g.feature]).count()]).sum()
    }

    pub fn s<'a>(&self, deck: impl IntoIterator<Item = &'a str>) -> f32 {
        let mut s = 0.0;
        let mut mask = 0u8;
        let mut c: Counts = [0; 4];
        for name in deck {
            let i = self.info(name);
            if BASICS.contains(&name) {
                s += self.lands_weight;
            } else {
                s += self.weight(name);
                if !i.land {
                    mask |= i.colors;
                }
            }
            add(&mut c, &i.counts(), 1);
        }
        s + self.colors_weight[mask.count_ones() as usize] + self.shape_score(&c)
    }

    pub fn colors(&self, name: &str) -> u8 {
        self.info(name).colors
    }

    /// S as a function of s (interpolated from a table of the field average).
    fn strength_of(&self, s: f32) -> f32 {
        let (lo, step, v) = &self.table;
        let x = ((s - lo) / step).clamp(0.0, (TABLE - 1) as f32);
        let i = (x as usize).min(TABLE - 2);
        let t = x - i as f32;
        v[i] * (1.0 - t) + v[i + 1] * t
    }

    /// S(D): expected win rate against the field.
    pub fn strength<'a>(&self, deck: impl IntoIterator<Item = &'a str>) -> f32 {
        self.strength_of(self.s(deck))
    }

    /// The builder's deck from a (partial) pool: spells, nonbasic lands, then
    /// "Plains" as basic filler to 40 (see the module comment).
    pub fn greedy<'a>(&self, pool: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        self.build(pool).1
    }

    /// S*(P), also Φ(P) for a partial pool.
    pub fn pool_strength<'a>(&self, pool: impl IntoIterator<Item = &'a str>) -> f32 {
        self.strength_of(self.build(pool).0)
    }

    /// (s of the deck, less OFF_SUPPORT per card outside the support; the deck).
    fn build<'a>(&self, pool: impl IntoIterator<Item = &'a str>) -> (f32, Vec<&'a str>) {
        let pool: Vec<&str> = pool.into_iter().filter(|c| !BASICS.contains(c)).collect();
        let Some(sup) = self.support.filter(|_| !self.shape.is_empty()) else {
            let d = self.greedy_flat(&pool);
            return (self.s(d.iter().copied()), d);
        };
        let mut spells: Vec<&str> = pool.iter().copied().filter(|c| !self.info(c).land).collect();
        spells.sort_by(|a, b| self.weight(b).total_cmp(&self.weight(a)));
        let mut lands_all: Vec<&str> = pool.iter().copied().filter(|c| self.info(c).land && self.weight(c) > self.lands_weight).collect();
        lands_all.sort_by(|a, b| self.weight(b).total_cmp(&self.weight(a)));
        // Nonbasic lands that make only the deck's colours (or none).
        let lands_for = |allowed: u8| -> Vec<&str> {
            lands_all.iter().copied().filter(|c| self.info(c).colors & !allowed == 0).collect()
        };
        let shape_max: f32 = self.shape.iter().map(|g| g.w.iter().copied().fold(f32::MIN, f32::max)).sum();
        let color_max = self.colors_weight[1].max(self.colors_weight[2]).max(self.colors_weight[0]);
        // (bound, allowed colours, land count): searched best bound first.
        let mut plans: Vec<(f32, u8, i32)> = Vec::new();
        let mut short: Vec<(u8, i32)> = Vec::new();
        for allowed in 0u8..32 {
            if allowed.count_ones() > 2 {
                continue;
            }
            let cand: Vec<f32> =
                spells.iter().filter(|c| self.colors(c) & !allowed == 0).map(|c| self.weight(c)).collect();
            for nl in sup.lo[3]..=sup.hi[3] {
                let n = DECK - nl;
                if n < sup.spells.0 || n > sup.spells.1 {
                    continue;
                }
                if (cand.len() as i32) < n {
                    short.push((allowed, nl));
                    continue;
                }
                let land_w: f32 = self.land_part(&lands_for(allowed), nl).0;
                let bound = cand.iter().take(n as usize).sum::<f32>() + land_w + color_max + shape_max;
                plans.push((bound, allowed, nl));
            }
        }
        plans.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut best: Option<(f32, Vec<&str>)> = None;
        for &(bound, allowed, nl) in &plans {
            if best.as_ref().is_some_and(|(b, _)| bound <= *b) {
                break;
            }
            let cand: Vec<&str> = spells.iter().copied().filter(|c| self.colors(c) & !allowed == 0).collect();
            let r = self.search(&cand, &lands_for(allowed), nl, &sup);
            if best.as_ref().is_none_or(|(b, _)| r.0 > *b) {
                best = Some(r);
            }
        }
        if let Some(b) = best {
            return b;
        }
        // No colour set fills a deck (a partial pool): every on-colour spell,
        // basics for the rest, the empty slots counted as outside the support.
        let mut best: Option<(f32, Vec<&str>)> = None;
        for (allowed, nl) in short {
            let cand: Vec<&str> = spells.iter().copied().filter(|c| self.colors(c) & !allowed == 0).collect();
            let r = self.search(&cand, &lands_for(allowed), nl, &sup);
            if best.as_ref().is_none_or(|(b, _)| r.0 > *b) {
                best = Some(r);
            }
        }
        best.unwrap_or_else(|| (self.colors_weight[0] - OFF_SUPPORT * DECK as f32, Vec::new()))
    }

    /// The best nonbasic lands for `nl` land slots: (their weight less the
    /// basics' they replace, how many).
    fn land_part(&self, lands: &[&str], nl: i32) -> (f32, usize) {
        let k = lands.len().min(nl.max(0) as usize);
        (lands[..k].iter().map(|c| self.weight(c)).sum::<f32>() + self.lands_weight * (nl as usize - k) as f32, k)
    }

    /// Choose up to 40 − nl spells from `cand` (sorted by weight): start from
    /// the best by weight, then take the best swap while the objective rises.
    fn search<'a>(&self, cand: &[&'a str], lands: &[&'a str], nl: i32, sup: &Support) -> (f32, Vec<&'a str>) {
        let n = ((DECK - nl) as usize).min(cand.len());
        let missing = (DECK - nl) as usize - n;
        let infos: Vec<Info> = cand.iter().map(|c| self.info(c)).collect();
        let feats: Vec<Counts> = infos.iter().map(|i| i.counts()).collect();
        let w: Vec<f32> = cand.iter().map(|c| self.weight(c)).collect();
        let mut chosen: Vec<bool> = (0..cand.len()).map(|i| i < n).collect();
        let mut c: Counts = [0, 0, 0, nl];
        let mut pips = [0i32; 5];
        let mut wsum = 0.0;
        for i in 0..n {
            add(&mut c, &feats[i], 1);
            add_pips(&mut pips, infos[i].colors, 1);
            wsum += w[i];
        }
        let (land_w, _) = self.land_part(lands, nl);
        let objective = |c: &Counts, pips: &[i32; 5], wsum: f32| -> f32 {
            let k = pips.iter().filter(|&&p| p > 0).count();
            let mut off = missing as i32;
            for f in 0..3 {
                off += (sup.lo[f] - c[f]).max(0) + (c[f] - sup.hi[f]).max(0);
            }
            wsum + land_w + self.colors_weight[k] + self.shape_score(c) - OFF_SUPPORT * off as f32
        };
        let mut cur = objective(&c, &pips, wsum);
        for _ in 0..64 {
            let mut best: Option<(f32, usize, usize)> = None;
            for o in (0..cand.len()).filter(|&o| chosen[o]) {
                for i in (0..cand.len()).filter(|&i| !chosen[i]) {
                    let mut c2 = c;
                    add(&mut c2, &feats[o], -1);
                    add(&mut c2, &feats[i], 1);
                    let mut p2 = pips;
                    add_pips(&mut p2, infos[o].colors, -1);
                    add_pips(&mut p2, infos[i].colors, 1);
                    let v = objective(&c2, &p2, wsum - w[o] + w[i]);
                    if v > cur + 1e-6 && best.is_none_or(|(b, _, _)| v > b) {
                        best = Some((v, o, i));
                    }
                }
            }
            let Some((v, o, i)) = best else { break };
            chosen[o] = false;
            chosen[i] = true;
            add(&mut c, &feats[o], -1);
            add(&mut c, &feats[i], 1);
            add_pips(&mut pips, infos[o].colors, -1);
            add_pips(&mut pips, infos[i].colors, 1);
            wsum += w[i] - w[o];
            cur = v;
        }
        let (_, k) = self.land_part(lands, nl);
        let mut deck: Vec<&str> = (0..cand.len()).filter(|&i| chosen[i]).map(|i| cand[i]).collect();
        deck.extend_from_slice(&lands[..k]);
        deck.extend(std::iter::repeat_n("Plains", nl as usize - k));
        (cur, deck)
    }

    /// The old builder, for models without shape and support: for each colour
    /// pair (and single colour), its best on-colour spells by weight, then
    /// basics; the pair whose deck scores highest.
    fn greedy_flat<'a>(&self, pool: &[&'a str]) -> Vec<&'a str> {
        let mut spells: Vec<&str> = pool.to_vec();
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
}

fn add(c: &mut Counts, d: &Counts, sign: i32) {
    for k in 0..4 {
        c[k] += sign * d[k];
    }
}

fn add_pips(p: &mut [i32; 5], mask: u8, sign: i32) {
    for (k, x) in p.iter_mut().enumerate() {
        if mask & (1 << k) != 0 {
            *x += sign;
        }
    }
}

/// What the model needs of each card in the vocabulary (Vocab feature bytes:
/// 0 mana value, 1..=5 the W U B R G pips, 10 creature, 13 land).
fn info(vocab: &Vocab) -> HashMap<String, Info> {
    vocab
        .names
        .iter()
        .zip(&vocab.features)
        .zip(&vocab.identity)
        .skip(1)
        .map(|((n, f), id)| {
            (n, f, id)
        })
        .map(|(n, f, &id)| {
            let land = f[13] != 0;
            let colors = if land { id } else { (0..5).filter(|&k| f[1 + k] > 0).fold(0u8, |m, k| m | (1 << k)) };
            (n.clone(), Info { colors, land, creature: !land && f[10] != 0, mv: f[0] })
        })
        .collect()
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

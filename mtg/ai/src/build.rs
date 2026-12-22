//! Build layer: deck building as a sequence of decisions.
//!
//! Spell phase: add one pool card (its vocabulary id) or stop (`DONE`, allowed
//! once the deck has `MIN_SPELLS`). Land phase: add basics (their vocabulary
//! ids) until the deck reaches the minimum size. Forced steps are skipped.
//!
//! Inputs: dense deck shape (sizes, colour pips, curve); sparse ids for the
//! cards still in the pool and the cards in the deck; action features are the
//! card's features plus copies already in the deck.
//!
//! Score (one player): S(D) − S*(P), the build advantage of REWARDS.md §4.

use mtg_room::vocab::{card_scale, BASICS, CARD_F};
use rand08::rngs::SmallRng;
use selfplay::game::{BotFn, Game, Spec};

use crate::ctx::ctx;
use crate::deck_model::SPELLS;
use crate::encoder::{bytes, Encoder};

/// The "stop adding spells" action. Vocabulary id 0 is the unknown card,
/// never a legal pool card, so it is free.
pub const DONE: u16 = 0;
pub const MIN_SPELLS: usize = 13;
pub const MAX_SPELLS: usize = 30;
pub const SLOTS: u32 = 2;
pub const D_OBS: usize = 24;
pub const D_ACT: usize = CARD_F + 2;

#[derive(Clone)]
pub struct BuildView {
    pub pool: Vec<String>,
    pub remaining: Vec<String>,
    pub deck: Vec<String>,
    pub lands_phase: bool,
    pub min_deck: usize,
}

impl BuildView {
    pub fn new(pool: Vec<String>, min_deck: usize) -> BuildView {
        let remaining = pool.iter().filter(|c| !BASICS.contains(&c.as_str())).cloned().collect();
        BuildView { pool, remaining, deck: Vec::new(), lands_phase: false, min_deck }
    }

    pub fn done(&self) -> bool {
        self.lands_phase && self.deck.len() >= self.min_deck
    }

    fn spells(&self) -> usize {
        self.deck.iter().filter(|c| !BASICS.contains(&c.as_str())).count()
    }

    pub fn legal_ids(&self) -> Vec<u16> {
        let vocab = &ctx().vocab;
        if self.lands_phase {
            return BASICS.iter().map(|b| vocab.id(b) as u16).collect();
        }
        let mut ids: Vec<u16> = Vec::new();
        if self.spells() >= MIN_SPELLS.min(self.pool.len()) {
            ids.push(DONE);
        }
        for c in &self.remaining {
            let id = vocab.id(c) as u16;
            if id != 0 && !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
    }

    pub fn apply(&mut self, id: u16) {
        let vocab = &ctx().vocab;
        if self.lands_phase {
            self.deck.push(vocab.names[id as usize].clone());
            return;
        }
        if id == DONE {
            self.lands_phase = true;
            return;
        }
        let i = self.remaining.iter().position(|c| vocab.id(c) as u16 == id).expect("card not in pool");
        self.deck.push(self.remaining.remove(i));
        if self.spells() >= MAX_SPELLS || self.remaining.is_empty() {
            self.lands_phase = true;
        }
    }

    /// Apply forced steps (a single legal action) until a real choice or done.
    pub fn skip_forced(&mut self) {
        while !self.done() {
            let ids = self.legal_ids();
            if ids.len() != 1 {
                return;
            }
            self.apply(ids[0]);
        }
    }

    fn deck_pips(&self) -> [u32; 5] {
        let vocab = &ctx().vocab;
        let mut pips = [0u32; 5];
        for c in &self.deck {
            let f = vocab.feat(c);
            for k in 0..5 {
                pips[k] += u32::from(f[1 + k]);
            }
        }
        pips
    }
}

impl Encoder for BuildView {
    fn entities() -> Option<std::sync::Arc<selfplay::game::Entities>> {
        static E: std::sync::OnceLock<std::sync::Arc<selfplay::game::Entities>> = std::sync::OnceLock::new();
        Some(E.get_or_init(|| ctx().entities(SLOTS, 0, 1)).clone())
    }

    fn spec() -> Spec {
        let v = ctx().vocab.len();
        let mut action_scale = card_scale().to_vec();
        action_scale.extend([0.5, 1.0]);
        Spec {
            game: format!("mtg-build:{}", ctx().format.spec.label()),
            rules_version: 1,
            encoder_version: 1,
            max_players: 1,
            d_obs: D_OBS,
            obs_scale: vec![1.0 / 8.0; D_OBS],
            d_hidden: 1,
            hidden_scale: vec![0.0],
            n_actions: v,
            score_scale: 1.0,
            aux_names: vec![],
            kind_names: vec!["spell".into(), "land".into()],
            action_groups: vec![],
            eval_opponent: "bot:heuristic".into(),
            n_sparse: v * SLOTS as usize,
            d_action: D_ACT,
            action_scale,
            ..Spec::default()
        }
    }

    fn legal(&self, out: &mut Vec<u16>) {
        out.extend(self.legal_ids());
    }

    fn encode(&self, obs: &mut [u8]) {
        let vocab = &ctx().vocab;
        obs.fill(0);
        obs[0] = bytes(self.deck.len());
        obs[1] = bytes(self.spells());
        obs[2] = bytes(self.deck.len() - self.spells());
        obs[3] = bytes(self.remaining.len());
        obs[4] = u8::from(self.lands_phase);
        for (k, p) in self.deck_pips().iter().enumerate() {
            obs[5 + k] = bytes(*p as usize);
        }
        for c in &self.deck {
            let f = vocab.feat(c);
            if BASICS.contains(&c.as_str()) {
                continue;
            }
            obs[10 + usize::from(f[0]).min(7)] += 1;
            if f[10] > 0 {
                obs[18] += 1;
            }
        }
        obs[19] = bytes(self.min_deck);
    }

    fn encode_sparse(&self, out: &mut Vec<u32>) {
        let vocab = &ctx().vocab;
        out.extend(self.remaining.iter().map(|c| vocab.id(c) * SLOTS));
        out.extend(self.deck.iter().map(|c| vocab.id(c) * SLOTS + 1));
    }

    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        let vocab = &ctx().vocab;
        for (k, &id) in legal.iter().enumerate() {
            let row = &mut out[k * D_ACT..(k + 1) * D_ACT];
            row.fill(0);
            if id == DONE && !self.lands_phase {
                row[CARD_F + 1] = 1;
                continue;
            }
            row[..CARD_F].copy_from_slice(&vocab.features[id as usize]);
            let name = &vocab.names[id as usize];
            row[CARD_F] = bytes(self.deck.iter().filter(|c| *c == name).count());
        }
    }
}

/// Build one pool (from the event bank) as a one-player game.
#[derive(Clone)]
pub struct BuildGame(pub BuildView);

impl Game for BuildGame {
    fn entities() -> Option<std::sync::Arc<selfplay::game::Entities>> {
        <BuildView as Encoder>::entities()
    }

    fn spec() -> Spec {
        BuildView::spec()
    }

    fn built_from() -> Option<serde_json::Value> {
        Some(crate::built::json(crate::built::LINE))
    }

    fn new(_n: u8, deal: u64) -> Self {
        let pools = &ctx().pools;
        assert!(!pools.is_empty(), "the build layer needs pools: set MTG_EVENTS to room event files");
        let pool = pools[(deal % pools.len() as u64) as usize].clone();
        let mut view = BuildView::new(pool, 40);
        view.skip_forced();
        BuildGame(view)
    }

    fn n_players(&self) -> u8 {
        1
    }

    fn to_move(&mut self) -> Option<u8> {
        self.0.skip_forced();
        (!self.0.done()).then_some(0)
    }

    fn legal(&self, out: &mut Vec<u16>) {
        self.0.legal(out)
    }

    fn apply(&mut self, action: u16) {
        self.0.apply(action)
    }

    fn encode(&self, obs: &mut [u8]) {
        self.0.encode(obs)
    }

    fn encode_hidden(&self, out: &mut [u8]) {
        out.fill(0)
    }

    fn encode_sparse(&self, out: &mut Vec<u32>) {
        self.0.encode_sparse(out)
    }

    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        self.0.action_features(legal, out)
    }

    fn baseline(&self, out: &mut [f32]) {
        out.fill(0.0)
    }

    fn decision_kind(&self) -> u8 {
        u8::from(self.0.lands_phase)
    }

    fn scores(&self) -> Vec<f32> {
        let model = &ctx().model;
        let s = model.strength(self.0.deck.iter().map(String::as_str));
        let best = model.pool_strength(self.0.pool.iter().map(String::as_str));
        vec![s - best]
    }

    fn aux(&self, _seat: u8, _out: &mut [f32]) {}

    fn determinize(&self, _observer: u8, _rng: &mut SmallRng) -> Self {
        self.clone() // nothing is hidden while building
    }

    fn action_name(&self, action: u16) -> String {
        if action == DONE && !self.0.lands_phase {
            "done".into()
        } else {
            ctx().vocab.names.get(action as usize).cloned().unwrap_or_default()
        }
    }

    /// The pool size, the deck (name -> copies), its land count, colours
    /// (of the nonland cards' mana costs), nonland mana-value curve
    /// (mv 0..6, 7+), the score S(D) - S*(P) and S(D) itself.
    fn stats(&self) -> Option<serde_json::Value> {
        let c = ctx();
        let v = &self.0;
        let mut deck = serde_json::Map::new();
        let (mut lands, mut mask, mut curve) = (0, 0u8, [0u32; 8]);
        for name in &v.deck {
            let n = deck.get(name).and_then(|x| x.as_u64()).unwrap_or(0);
            deck.insert(name.clone(), (n + 1).into());
            let f = c.vocab.feat(name);
            if f[13] > 0 {
                lands += 1;
            } else {
                mask |= c.model.colors(name);
                curve[usize::from(f[0]).min(7)] += 1;
            }
        }
        Some(serde_json::json!({
            "pool": v.pool.len(),
            "deck": deck,
            "cards": v.deck.len(),
            "lands": lands,
            "colors": crate::ctx::color_letters(mask),
            "curve": curve,
            "score": self.scores()[0],
            "strength": c.model.strength(v.deck.iter().map(String::as_str)),
        }))
    }

    fn bot(name: &str) -> Option<BotFn<Self>> {
        match name {
            "heuristic" => Some(heuristic_bot),
            _ => None,
        }
    }
}

/// Spells by deck-model weight until 23 (or the best are gone), then basics
/// toward the colour with the most pips per land.
fn heuristic_bot(g: &BuildGame, legal: &[u16], _rng: &mut SmallRng) -> usize {
    let c = ctx();
    let v = &g.0;
    if v.lands_phase {
        let pips = v.deck_pips();
        let lands = |b: &str| v.deck.iter().filter(|c| *c == b).count() as f32;
        return (0..legal.len())
            .max_by(|&a, &b| {
                let need = |i: usize| pips[i] as f32 / (1.0 + lands(BASICS[i]));
                need(a).total_cmp(&need(b))
            })
            .unwrap_or(0);
    }
    if v.spells() >= SPELLS {
        if let Some(i) = legal.iter().position(|&x| x == DONE) {
            return i;
        }
    }
    (0..legal.len())
        .filter(|&i| legal[i] != DONE)
        .max_by(|&a, &b| {
            let w = |i: usize| c.model.weight(&c.vocab.names[legal[i] as usize]);
            w(a).total_cmp(&w(b))
        })
        .unwrap_or(0)
}

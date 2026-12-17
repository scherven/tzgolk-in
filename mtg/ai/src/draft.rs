//! Draft layer: the pick encoder, and the whole pod draft as a selfplay game.
//!
//! Inputs (only what the seat sees, `PickObs`):
//! - dense: pack/pick number, sizes, the pool's colour pips, curve and types,
//!   the colours in the current pack;
//! - sparse ids (vocabulary × slot): pool cards, cards in the pack, cards seen
//!   earlier in the draft and passed (signals);
//! - actions: one id per distinct card in the pack (its vocabulary index), so
//!   the id head learns a per-card pick value; the action features add format-free
//!   card features, copies already in the pool, colour fit and rarity.
//!
//! Score: each seat's S*(pool) from the deck model. The game baseline is the
//! same quantity for the partial pool, Φ(P), so a `residual` net learns the
//! potential-shaped return of REWARDS.md §5.

use mtg_room::draft::DraftState;
use mtg_room::obs::PickObs;
use mtg_room::vocab::{card_scale, CARD_F};
use rand08::rngs::SmallRng;
use selfplay::game::{BotFn, Game, Spec};

use crate::ctx::ctx;
use crate::encoder::{bytes, Encoder};

pub const SLOTS: u32 = 3;
pub const D_OBS: usize = 32;
pub const D_ACT: usize = CARD_F + 4;

/// An owned copy of a pick decision (names, so it is cheap to keep).
#[derive(Clone)]
pub struct PickView {
    pub pack: Vec<(String, String)>, // (name, rarity)
    pub pool: Vec<String>,
    pub seen_passed: Vec<String>,
    pub pack_number: u8,
    pub pick_number: u8,
    pub pod: u8,
    /// Distinct vocabulary ids in pack order, and the first pack index of each.
    pub ids: Vec<u16>,
    pub index_of: Vec<usize>,
}

impl PickView {
    pub fn from_obs(obs: &PickObs) -> PickView {
        let seen_passed = obs
            .memory
            .seen
            .iter()
            .flat_map(|s| {
                let mut left = s.cards.clone();
                if let Some(i) = left.iter().position(|c| *c == s.picked) {
                    left.remove(i);
                }
                left
            })
            .collect();
        PickView::new(
            obs.pack.iter().map(|c| (c.name.clone(), c.rarity.clone())).collect(),
            obs.pool.iter().map(|c| c.name.clone()).collect(),
            seen_passed,
            obs.pack_number,
            obs.pick_number,
            obs.pod_size,
        )
    }

    /// From names: `pack` as (name, rarity); `seen_passed` = cards seen in
    /// earlier packs of this draft and passed on.
    pub fn new(
        pack: Vec<(String, String)>,
        pool: Vec<String>,
        seen_passed: Vec<String>,
        pack_number: u8,
        pick_number: u8,
        pod: u8,
    ) -> PickView {
        let vocab = &ctx().vocab;
        let (mut ids, mut index_of) = (Vec::new(), Vec::new());
        for (i, (name, _)) in pack.iter().enumerate() {
            let id = vocab.id(name) as u16;
            if !ids.contains(&id) {
                ids.push(id);
                index_of.push(i);
            }
        }
        PickView { pack, pool, seen_passed, pack_number, pick_number, pod, ids, index_of }
    }

    fn pool_pips(&self) -> [u32; 5] {
        let vocab = &ctx().vocab;
        let mut pips = [0u32; 5];
        for c in &self.pool {
            let f = vocab.feat(c);
            for k in 0..5 {
                pips[k] += u32::from(f[1 + k]);
            }
        }
        pips
    }
}

impl Encoder for PickView {
    fn entities() -> Option<std::sync::Arc<selfplay::game::Entities>> {
        static E: std::sync::OnceLock<std::sync::Arc<selfplay::game::Entities>> = std::sync::OnceLock::new();
        Some(E.get_or_init(|| ctx().entities(SLOTS, 0, 1)).clone())
    }

    fn spec() -> Spec {
        let v = ctx().vocab.len();
        let mut obs_scale = vec![1.0 / 8.0; D_OBS];
        obs_scale[0] = 1.0;
        obs_scale[1] = 1.0 / 8.0;
        let mut action_scale: Vec<f32> = card_scale().to_vec();
        action_scale.extend([0.5, 0.1, 0.5, 1.0]);
        Spec {
            game: format!("mtg-draft:{}", ctx().format.spec.label()),
            rules_version: 1,
            encoder_version: 1,
            max_players: 8,
            d_obs: D_OBS,
            obs_scale,
            d_hidden: 1,
            hidden_scale: vec![0.0],
            n_actions: v,
            score_scale: 1.0,
            aux_names: vec![],
            kind_names: vec!["pick".into()],
            action_groups: vec![],
            eval_opponent: "bot:heuristic".into(),
            n_sparse: v * SLOTS as usize,
            d_action: D_ACT,
            action_scale,
        }
    }

    fn legal(&self, out: &mut Vec<u16>) {
        out.extend_from_slice(&self.ids);
    }

    fn encode(&self, obs: &mut [u8]) {
        let vocab = &ctx().vocab;
        obs.fill(0);
        obs[0] = self.pack_number;
        obs[1] = self.pick_number;
        obs[2] = self.pack.len() as u8;
        obs[3] = bytes(self.pool.len());
        obs[4] = self.pod;
        for (k, p) in self.pool_pips().iter().enumerate() {
            obs[5 + k] = bytes(*p as usize);
        }
        for c in &self.pool {
            let f = vocab.feat(c);
            if f[13] > 0 && f[10] == 0 {
                obs[20] = obs[20].saturating_add(1);
                continue;
            }
            let mv = usize::from(f[0]).min(7);
            obs[10 + mv] = obs[10 + mv].saturating_add(1);
            if f[10] > 0 {
                obs[18] = obs[18].saturating_add(1);
            } else {
                obs[19] = obs[19].saturating_add(1);
            }
        }
        for (name, _) in &self.pack {
            let f = vocab.feat(name);
            for k in 0..5 {
                if f[1 + k] > 0 {
                    obs[21 + k] = obs[21 + k].saturating_add(1);
                }
            }
        }
    }

    fn encode_sparse(&self, out: &mut Vec<u32>) {
        let vocab = &ctx().vocab;
        let slot = |s: u32, name: &str| vocab.id(name) * SLOTS + s;
        out.extend(self.pool.iter().map(|c| slot(0, c)));
        out.extend(self.pack.iter().map(|(c, _)| slot(1, c)));
        out.extend(self.seen_passed.iter().map(|c| slot(2, c)));
    }

    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        let vocab = &ctx().vocab;
        let pips = self.pool_pips();
        let total: u32 = pips.iter().sum::<u32>().max(1);
        for (k, &id) in legal.iter().enumerate() {
            let row = &mut out[k * D_ACT..(k + 1) * D_ACT];
            let Some(j) = self.ids.iter().position(|&x| x == id) else { continue };
            let (name, rarity) = &self.pack[self.index_of[j]];
            let f = vocab.feat(name);
            row[..CARD_F].copy_from_slice(f);
            row[CARD_F] = bytes(self.pool.iter().filter(|c| *c == name).count());
            // Share of the pool's pips in this card's colours (0..10).
            let mine: u32 = (0..5).filter(|&c| f[1 + c] > 0).map(|c| pips[c]).sum();
            row[CARD_F + 1] = ((10 * mine) / total) as u8;
            row[CARD_F + 2] = match rarity.to_ascii_lowercase().as_str() {
                "mythic" => 3,
                "rare" => 2,
                "uncommon" => 1,
                _ => 0,
            };
            row[CARD_F + 3] = u8::from(f[1..6].iter().all(|&p| p == 0));
        }
    }
}

/// MTG_SEARCH_HIDE_POOLS=1: search doesn't see other seats' real pools
/// (`DraftGame::determinize`).
fn hide_pools() -> bool {
    static H: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *H.get_or_init(|| std::env::var("MTG_SEARCH_HIDE_POOLS").map_or(false, |v| v == "1"))
}

/// The whole pod draft as one selfplay game: every seat a player.
#[derive(Clone)]
pub struct DraftGame {
    state: DraftState,
    view: Option<PickView>,
    /// Per seat: (pool size, S*(pool)), so each pool is built once per pick
    /// rather than at every seat's decision.
    strength: Vec<(usize, f32)>,
}

impl DraftGame {
    fn refresh(&mut self) {
        let c = ctx();
        self.view = self.state.to_move().map(|seat| PickView::from_obs(&self.state.obs(seat, &c.format.card_list)));
        self.strength.resize(self.state.pools.len(), (usize::MAX, 0.0));
        for (seat, pool) in self.state.pools.iter().enumerate() {
            if self.strength[seat].0 != pool.len() {
                self.strength[seat] = (pool.len(), c.model.pool_strength(pool.iter().map(|c| c.name.as_str())));
            }
        }
    }

    fn view(&self) -> &PickView {
        self.view.as_ref().expect("no pick pending")
    }

    pub fn pools(&self) -> &[Vec<draft_core::types::DraftCardInstance>] {
        &self.state.pools
    }
}

impl Game for DraftGame {
    fn entities() -> Option<std::sync::Arc<selfplay::game::Entities>> {
        <PickView as Encoder>::entities()
    }

    fn spec() -> Spec {
        PickView::spec()
    }

    fn new(n_players: u8, deal: u64) -> Self {
        let packs = ctx().format.open_packs(deal, n_players).unwrap_or_else(|e| panic!("opening packs: {e}"));
        let mut g = DraftGame { state: DraftState::new(packs), view: None, strength: Vec::new() };
        g.refresh();
        g
    }

    fn n_players(&self) -> u8 {
        self.state.seats as u8
    }

    fn to_move(&mut self) -> Option<u8> {
        // Single-card packs (the last pick) are forced.
        while let Some(seat) = self.state.to_move() {
            if self.state.current[seat].len() > 1 {
                return Some(seat as u8);
            }
            self.state.pick(0, &[]);
            self.refresh();
        }
        None
    }

    fn legal(&self, out: &mut Vec<u16>) {
        self.view().legal(out)
    }

    fn apply(&mut self, action: u16) {
        let v = self.view();
        let j = v.ids.iter().position(|&x| x == action).expect("illegal pick id");
        let index = v.index_of[j];
        self.state.pick(index, &[]);
        self.refresh();
    }

    fn encode(&self, obs: &mut [u8]) {
        self.view().encode(obs)
    }

    fn encode_hidden(&self, out: &mut [u8]) {
        out.fill(0);
    }

    fn encode_sparse(&self, out: &mut Vec<u32>) {
        self.view().encode_sparse(out)
    }

    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        self.view().action_features(legal, out)
    }

    fn baseline(&self, out: &mut [f32]) {
        for (seat, &(_, s)) in self.strength.iter().enumerate() {
            out[seat] = s;
        }
    }

    fn decision_kind(&self) -> u8 {
        0
    }

    fn scores(&self) -> Vec<f32> {
        self.strength.iter().map(|&(_, s)| s).collect()
    }

    fn aux(&self, _seat: u8, _out: &mut [f32]) {}

    /// A world consistent with what `observer` has seen
    /// (`DraftState::resample_hidden`): unseen and unopened packs are redrawn
    /// from the set's booster generator, packs seen earlier this round are
    /// cut at random to their size now. Other seats' pools are kept.
    fn determinize(&self, observer: u8, rng: &mut SmallRng) -> Self {
        use rand08::Rng;
        let mut g = self.clone();
        let seats = self.state.seats as u8;
        let fresh = ctx().format.open_packs(rng.gen(), seats).unwrap_or_else(|e| panic!("opening packs: {e}"));
        g.state.resample_hidden(observer as usize, &fresh, &mut |n| rng.gen_range(0..n));
        if hide_pools() {
            // No-leak mode: the other seats' pools (and what they saw) come
            // from a shadow draft of fresh packs by the heuristic bot, played
            // to the same pick, instead of the real ones.
            let c = ctx();
            let packs = c.format.open_packs(rng.gen(), seats).unwrap_or_else(|e| panic!("opening packs: {e}"));
            let mut sh = DraftState::new(packs);
            let target = (self.state.round, self.state.pick_number, observer as usize);
            while let Some(seat) = sh.to_move() {
                if (sh.round, sh.pick_number, seat) == target {
                    break;
                }
                let w = mtg_room::heuristic::pick_weights(&c.cards, &sh.obs(seat, &c.format.card_list));
                let i = (0..w.len()).max_by(|&a, &b| w[a].total_cmp(&w[b])).unwrap_or(0);
                sh.pick(i, &[]);
            }
            for j in (0..seats as usize).filter(|&j| j != observer as usize) {
                g.state.pools[j] = sh.pools[j].clone();
                g.state.memories[j] = sh.memories[j].clone();
                g.state.picks[j] = sh.picks[j].clone();
            }
            g.strength.clear();
        }
        g.refresh();
        g
    }

    fn action_name(&self, action: u16) -> String {
        ctx().vocab.names.get(action as usize).cloned().unwrap_or_default()
    }

    fn phase(&self) -> u32 {
        self.state.round as u32 * 32 + u32::from(self.state.pick_number)
    }

    /// Per seat: picks in order (names) and the number of picks in each
    /// pack (so pick k's pack and pick-in-pack follow), the deck the reward scored (the deck model's greedy deck
    /// from the pool: its spells; the rest of the 40 is basic filler), its
    /// colours and the seat's score S*(pool).
    fn stats(&self) -> Option<serde_json::Value> {
        let model = &ctx().model;
        let seats: Vec<serde_json::Value> = (0..self.state.seats)
            .map(|seat| {
                let picks = &self.state.picks[seat];
                let pool = &self.state.pools[seat];
                let deck: Vec<&str> = model
                    .greedy(pool.iter().map(|c| c.name.as_str()))
                    .into_iter()
                    .filter(|c| !mtg_room::vocab::BASICS.contains(c))
                    .collect();
                let mask = deck.iter().fold(0u8, |m, c| m | model.colors(c));
                serde_json::json!({
                    "picks": picks.iter().map(|p| p.card.as_str()).collect::<Vec<_>>(),
                    "packs": (0..self.state.pack_count).map(|k| picks.iter().filter(|p| p.pack as usize == k).count()).collect::<Vec<_>>(),
                    "deck": deck,
                    "colors": crate::ctx::color_letters(mask),
                    "score": self.strength[seat].1,
                })
            })
            .collect();
        Some(serde_json::json!({ "seats": seats }))
    }

    fn bot(name: &str) -> Option<BotFn<Self>> {
        match name {
            "heuristic" => Some(heuristic_bot),
            _ => None,
        }
    }
}

fn heuristic_bot(g: &DraftGame, legal: &[u16], _rng: &mut SmallRng) -> usize {
    let c = ctx();
    let seat = g.state.to_move().expect("bot asked with no pick pending");
    let obs = g.state.obs(seat, &c.format.card_list);
    let w = mtg_room::heuristic::pick_weights(&c.cards, &obs);
    let v = g.view();
    legal
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| {
            let wa = v.ids.iter().position(|x| x == *a).map_or(f32::MIN, |j| w[v.index_of[j]]);
            let wb = v.ids.iter().position(|x| x == *b).map_or(f32::MIN, |j| w[v.index_of[j]]);
            wa.total_cmp(&wb)
        })
        .map_or(0, |(i, _)| i)
}

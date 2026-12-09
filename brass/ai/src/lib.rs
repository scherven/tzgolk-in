//! The Brass layer: implements `selfplay::Game` on the `brass` rules engine.
//!
//! - [`actions`]: the fixed action table (engine steps <-> ids).
//! - [`encode`]: the observation and the critic's hidden-information input.
//! - [`dealer`]: chance from a deal seed (paired deals, exact replay).
//! - [`greedy`]: a scripted bot, the fixed evaluation anchor.
//!
//! Nothing game-agnostic lives here; nothing Brass-specific lives in
//! `selfplay`.

pub mod actions;
pub mod dealer;
pub mod encode;
pub mod greedy;
pub mod gui;

use brass::engine::{self, Node};
use brass::state::*;
use dealer::Dealer;
use rand::rngs::SmallRng;
use selfplay::{BotFn, Game, Spec};

/// Final-score units per network unit.
pub const SCORE_SCALE: f32 = 50.0;

/// Per-seat auxiliary targets (score units).
pub const AUX_NAMES: [&str; 11] = [
    "vp_cotton", "vp_coal", "vp_iron", "vp_manu", "vp_pottery", "vp_brewery", "vp_links", "vp_other",
    "vp_at_canal_end", "income_end", "money_end",
];

#[derive(Clone, Copy, Debug)]
pub struct BrassGame {
    pub s: GameState,
    pub dealer: Dealer,
    /// VP per seat when the Canal Era ended (set once it has).
    pub canal_vp: [i16; 4],
    pub canal_done: bool,
}

impl BrassGame {
    fn mover(&self) -> u8 {
        self.s.current()
    }
    fn note_era(&mut self) {
        if !self.canal_done && (self.s.era == 1 || self.s.over) {
            self.canal_done = true;
            for p in 0..self.s.n as usize {
                self.canal_vp[p] = self.s.players[p].vp as i16;
            }
        }
    }
}

/// VP each seat would have if the current era ended now (score_era on a copy).
pub fn vp_if_era_ended(s: &GameState) -> [i32; 4] {
    let mut t = *s;
    engine::score_era(&mut t);
    let mut out = [0; 4];
    for p in 0..s.n as usize {
        out[p] = t.players[p].vp;
    }
    out
}

impl Game for BrassGame {
    fn spec() -> Spec {
        let (_, obs_scale) = encode::obs_layout();
        let (_, hidden_scale) = encode::hidden_layout();
        Spec {
            game: "brass".into(),
            rules_version: brass::RULES_VERSION,
            encoder_version: encode::ENCODER_VERSION,
            max_players: encode::MAXP,
            d_obs: obs_scale.len(),
            obs_scale,
            d_hidden: hidden_scale.len(),
            hidden_scale,
            n_actions: actions::N_ACTIONS,
            score_scale: SCORE_SCALE,
            aux_names: AUX_NAMES.iter().map(|s| s.to_string()).collect(),
            kind_names: encode::KIND_NAMES.iter().map(|s| s.to_string()).collect(),
            action_groups: actions::groups(),
            eval_opponent: "bot:greedy".into(),
            ..Spec::default()
        }
    }

    fn new(n_players: u8, deal: u64) -> Self {
        let s = engine::new_game(Config::new(n_players));
        let dealer = Dealer::new(&s, deal);
        BrassGame { s, dealer, canal_vp: [0; 4], canal_done: false }
    }

    fn n_players(&self) -> u8 {
        self.s.n
    }

    fn to_move(&mut self) -> Option<u8> {
        self.dealer.settle(&mut self.s);
        self.note_era();
        match engine::node(&self.s) {
            Node::Decision(p) => Some(p),
            Node::Terminal => None,
            Node::Chance => unreachable!("dealer settled every chance node"),
        }
    }

    fn legal(&self, out: &mut Vec<u16>) {
        out.clear();
        out.extend(engine::legal_steps(&self.s).into_iter().map(actions::encode));
    }

    fn apply(&mut self, action: u16) {
        engine::apply_step(&mut self.s, actions::decode(action));
        self.note_era();
    }

    fn encode(&self, obs: &mut [u8]) {
        let mut l = encode::Layout { out: obs, k: 0, names: None };
        encode::encode_into(&self.s, self.mover(), &mut l);
        debug_assert_eq!(l.k, obs.len());
    }

    fn encode_hidden(&self, out: &mut [u8]) {
        let mut l = encode::Layout { out, k: 0, names: None };
        encode::encode_hidden_into(&self.s, self.mover(), &mut l);
    }

    fn baseline(&self, out: &mut [f32]) {
        let v = vp_if_era_ended(&self.s);
        for p in 0..self.s.n as usize {
            out[p] = v[p] as f32;
        }
    }

    fn decision_kind(&self) -> u8 {
        encode::decision_kind(&self.s)
    }

    fn scores(&self) -> Vec<f32> {
        (0..self.s.n as usize).map(|p| self.s.players[p].vp as f32).collect()
    }

    fn aux(&self, seat: u8, out: &mut [f32]) {
        let pl = &self.s.players[seat as usize];
        for k in 0..N_VP_SRC {
            out[k] = pl.vp_src[k] as f32;
        }
        out[8] = self.canal_vp[seat as usize] as f32;
        out[9] = pl.income() as f32;
        out[10] = pl.money as f32;
    }

    fn determinize(&self, observer: u8, rng: &mut SmallRng) -> Self {
        let mut g = *self;
        g.s = brass::determinize::determinize(&self.s, observer, rng);
        g.dealer.reshuffle_future(&g.s, rng);
        g
    }

    /// Plan 1, "cotton": at a turn-level decision, while the seat has taken
    /// fewer than 2 Cotton Mills from its mat, it must build a Cotton Mill
    /// whenever it can. (Self-play had stopped trying cotton at all; this
    /// makes the net see, and learn to use, positions with cotton in play.)
    ///
    /// Plan 2, "fast opener": no Scout and no Develop in Canal rounds 1-2
    /// (tests whether the net's scout-then-develop opening can be punished).
    ///
    /// Plan 3, "pottery": the develop route to Pottery III. From Canal round
    /// 2 on (the opening is left alone), take the seat's next Pottery step
    /// whenever it is legal: build Pottery I, then develop Pottery II away
    /// (also as the second half of a double develop, or a Gloucester bonus),
    /// then build Pottery III. Building Pottery II is never forced.
    fn plan_moves(&self, plan: u8, legal: &[u16], out: &mut Vec<usize>) {
        if plan == 3 {
            let s = &self.s;
            let gone = s.players[s.current() as usize].mat[brass::data::POTTERY as usize];
            if gone >= 3 || (s.era == 0 && s.round < 2) {
                return;
            }
            for (i, &a) in legal.iter().enumerate() {
                let hit = match actions::decode(a) {
                    brass::Step::Build { ind, .. } => ind == brass::data::POTTERY && gone != 1,
                    brass::Step::Develop { ind } => ind == brass::data::POTTERY && gone == 1,
                    _ => false,
                };
                if hit {
                    out.push(i);
                }
            }
            return;
        }
        if self.decision_kind() != 0 {
            return;
        }
        if plan == 2 {
            if self.s.era != 0 || self.s.round > 2 {
                return;
            }
            out.extend((0..legal.len()).filter(|&i| !matches!(actions::decode(legal[i]), brass::Step::Scout | brass::Step::Develop { .. })));
            if out.len() == legal.len() {
                out.clear();
            }
            return;
        }
        if plan != 1 {
            return;
        }
        let p = self.s.current() as usize;
        if self.s.players[p].mat[brass::data::COTTON as usize] >= 2 {
            return;
        }
        for (i, &a) in legal.iter().enumerate() {
            if matches!(actions::decode(a), brass::Step::Build { ind, .. } if ind == brass::data::COTTON) {
                out.push(i);
            }
        }
    }

    /// Era x 16 + round: Canal rounds 1-8 are phases 1-8, Rail rounds 17-24.
    fn phase(&self) -> u32 {
        self.s.era as u32 * 16 + self.s.round as u32
    }

    fn action_name(&self, action: u16) -> String {
        brass::describe::describe(&self.s, actions::decode(action))
    }

    fn bot(name: &str) -> Option<BotFn<Self>> {
        match name {
            "greedy" => Some(greedy::choose),
            _ => None,
        }
    }
}

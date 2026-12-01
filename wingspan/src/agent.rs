//! Agents, named by a spec string (TRAINING.md §4):
//!
//! ```text
//! random                         uniform over legal steps
//! greedy[:EPS]                   the I4 heuristic (`mcts::greedy_step`), EPS default 0
//! greedy2[:EPS]                  the food-aware heuristic (`mcts::greedy2_step`)
//! greedy3[:EPS]                  greedy2 with its full-row stall fixed (`mcts::greedy3_step`)
//! policy:PATH.safetensors        the network's argmax prior, no search
//! mcts:SIMS:rollout[,opts]       search, uniform priors, random-playout values
//! mcts:SIMS:uniform[,opts]       search, uniform priors, no value (terminals only)
//! mcts:SIMS:PATH.safetensors[,opts]   search with the network
//!   opts: c=1.0  fpu=0.05  mix=0.0 (net value blended with a playout)
//!         greedy=EPS  playouts use the I4 heuristic instead of uniform steps
//!         greedy2=EPS playouts use the food-aware heuristic
//!         greedy3=EPS playouts use greedy3
//! ```

use crate::engine;
use crate::frame::Step;
use crate::ids::*;
use crate::mcts::{NetEval, Playout, RolloutEval, Search, SearchConfig, SearchResult, UniformEval, Utility};
use crate::nn::{Net, Scratch};
use crate::state::GameState;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::sync::Arc;

#[derive(Clone)]
pub enum Kind {
    Random,
    /// The I4 heuristic with this exploration rate.
    Greedy(f32),
    /// The food-aware heuristic with this exploration rate.
    Greedy2(f32),
    /// `greedy2` with the full-row stall fixed.
    Greedy3(f32),
    Policy(Arc<Net>),
    MctsRollout,
    MctsUniform,
    MctsNet(Arc<Net>),
}

/// A parsed spec: shareable across threads (the net is behind an `Arc`).
#[derive(Clone)]
pub struct AgentSpec {
    pub spec: String,
    pub kind: Kind,
    pub cfg: SearchConfig,
    /// Weight of a random playout in the net's leaf value (`mix=`).
    pub mix: f32,
    /// How playouts (rollout leaves and the `mix` blend) pick steps (`greedy=`).
    pub playout: Playout,
}

impl AgentSpec {
    pub fn parse(spec: &str, util: Utility) -> Result<AgentSpec, String> {
        let mut cfg = SearchConfig { util, ..SearchConfig::default() };
        let mut mix = 0.0;
        let mut playout = Playout::Random;
        let (head, opts) = match spec.split_once(',') {
            Some((h, o)) => (h, o),
            None => (spec, ""),
        };
        for kv in opts.split(',').filter(|s| !s.is_empty()) {
            let (k, v) = kv.split_once('=').ok_or(format!("bad option {kv:?} in {spec:?}"))?;
            let x: f32 = v.parse().map_err(|_| format!("bad value {kv:?}"))?;
            match k {
                "c" => cfg.c_puct = x,
                "fpu" => cfg.fpu = x,
                "mix" => mix = x,
                "greedy" => playout = Playout::Greedy(x),
                "greedy2" => playout = Playout::Greedy2(x),
                "greedy3" => playout = Playout::Greedy3(x),
                _ => return Err(format!("unknown option {k:?} in {spec:?}")),
            }
        }
        let load = |p: &str| -> Result<Arc<Net>, String> { Net::load(p).map(Arc::new).map_err(|e| format!("{p}: {e}")) };
        let kind = if head == "random" {
            Kind::Random
        } else if head == "greedy3" || head.starts_with("greedy3:") {
            let eps = match head.strip_prefix("greedy3:") {
                Some(e) => e.parse().map_err(|_| format!("bad greedy3 epsilon in {spec:?}"))?,
                None => 0.0,
            };
            Kind::Greedy3(eps)
        } else if head == "greedy2" || head.starts_with("greedy2:") {
            let eps = match head.strip_prefix("greedy2:") {
                Some(e) => e.parse().map_err(|_| format!("bad greedy2 epsilon in {spec:?}"))?,
                None => 0.0,
            };
            Kind::Greedy2(eps)
        } else if head == "greedy" || head.starts_with("greedy:") {
            let eps = match head.strip_prefix("greedy:") {
                Some(e) => e.parse().map_err(|_| format!("bad greedy epsilon in {spec:?}"))?,
                None => 0.0,
            };
            Kind::Greedy(eps)
        } else if let Some(p) = head.strip_prefix("policy:") {
            Kind::Policy(load(p)?)
        } else if let Some(rest) = head.strip_prefix("mcts:") {
            let (sims, ev) = rest.split_once(':').ok_or(format!("mcts spec needs mcts:SIMS:EVAL, got {spec:?}"))?;
            cfg.sims = sims.parse().map_err(|_| format!("bad sims in {spec:?}"))?;
            if ev == "rollout" {
                Kind::MctsRollout
            } else if ev == "uniform" {
                Kind::MctsUniform
            } else {
                Kind::MctsNet(load(ev)?)
            }
        } else {
            return Err(format!("unknown agent spec {spec:?}"));
        };
        Ok(AgentSpec { spec: spec.to_string(), kind, cfg, mix, playout })
    }

    pub fn player(&self, seed: u64) -> Player {
        Player { spec: self.clone(), rng: SmallRng::seed_from_u64(seed), scratch: Scratch::default() }
    }
}

/// One seat's agent, owned by one thread.
pub struct Player {
    pub spec: AgentSpec,
    pub rng: SmallRng,
    scratch: Scratch,
}

impl Player {
    /// Search the position (a decision for its mover) with `sims` simulations.
    /// `None` for agents that do not search.
    pub fn search(&mut self, s: &GameState, sims: u32, noise: bool) -> Option<SearchResult> {
        let mut cfg = self.spec.cfg;
        cfg.sims = sims;
        cfg.root_noise = noise;
        let seed = self.rng.gen();
        let mut rng = SmallRng::seed_from_u64(seed);
        match &self.spec.kind {
            Kind::Random | Kind::Greedy(_) | Kind::Greedy2(_) | Kind::Greedy3(_) | Kind::Policy(_) => None,
            Kind::MctsRollout => {
                let mut ev =
                    RolloutEval { rng: SmallRng::seed_from_u64(self.rng.gen()), util: cfg.util, policy: self.spec.playout };
                Some(Search::new(cfg, &mut ev, &mut rng).run(s))
            }
            Kind::MctsUniform => Some(Search::new(cfg, &mut UniformEval, &mut rng).run(s)),
            Kind::MctsNet(net) => {
                let mut ev = NetEval::new(net.clone());
                ev.mix = self.spec.mix;
                ev.policy = self.spec.playout;
                ev.util = cfg.util;
                ev.rng = SmallRng::seed_from_u64(self.rng.gen());
                Some(Search::new(cfg, &mut ev, &mut rng).run(s))
            }
        }
    }

    pub fn default_sims(&self) -> u32 {
        self.spec.cfg.sims
    }

    /// Pick a step greedily (arena play).
    pub fn act(&mut self, s: &GameState) -> Step {
        let legal = engine::legal_steps(s);
        if legal.len() == 1 {
            return legal[0];
        }
        let mover = match engine::node(s) {
            engine::Node::Decision(m) => m,
            _ => panic!("act at a non-decision node"),
        };
        match &self.spec.kind {
            Kind::Random => legal[self.rng.gen_range(0..legal.len())],
            Kind::Greedy(eps) => crate::mcts::greedy_step(s, &legal, *eps, &mut self.rng),
            Kind::Greedy2(eps) => crate::mcts::greedy2_step(s, &legal, *eps, &mut self.rng),
            Kind::Greedy3(eps) => crate::mcts::greedy3_step(s, &legal, *eps, &mut self.rng),
            Kind::Policy(net) => {
                let e = net.evaluate(s, mover, &legal, &mut self.scratch);
                let i = (0..legal.len()).max_by(|&a, &b| e.priors[a].partial_cmp(&e.priors[b]).unwrap()).unwrap();
                legal[i]
            }
            Kind::MctsRollout | Kind::MctsUniform | Kind::MctsNet(_) => {
                let sims = self.spec.cfg.sims;
                self.search(s, sims, false).unwrap().best()
            }
        }
    }
}

/// Play one game with one `Player` per seat; returns the final state.
pub fn play_game(players: &mut [Player], cfg: crate::Config, rng: &mut SmallRng) -> GameState {
    let mut s = engine::new_game(cfg);
    loop {
        match engine::node(&s) {
            engine::Node::Terminal => return s,
            engine::Node::Chance => {
                let o = engine::sample_chance(&s, rng);
                engine::apply_chance(&mut s, o);
            }
            engine::Node::Decision(m) => {
                let st = players[m.idx()].act(&s);
                engine::apply_step(&mut s, st);
            }
        }
    }
}

/// Every `data::Set` with its `--sets` name.
pub const SET_NAMES: [(&str, crate::data::Set); 11] = {
    use crate::data::Set;
    [
        ("core", Set::Core),
        ("european", Set::European),
        ("oceania", Set::Oceania),
        ("asia", Set::Asia),
        ("americas", Set::Americas),
        ("promo-us", Set::PromoUs),
        ("promo-ca", Set::PromoCa),
        ("promo-uk", Set::PromoUk),
        ("promo-nz", Set::PromoNz),
        ("promo-europe", Set::PromoEurope),
        ("promo-asia", Set::PromoAsia),
    ]
};

/// Is the set playable: core, or a set whose birds' powers are encoded? The
/// card data already lists every set, but a set whose powers are all
/// `Power::None` would train on a different game, so it is refused.
pub fn set_implemented(set: crate::data::Set) -> bool {
    use crate::data::{Set, BIRDS};
    set == Set::Core
        || BIRDS
            .iter()
            .enumerate()
            .any(|(i, b)| b.set == set && crate::power::power_of(CardId(i as u16)) != crate::data::powers::Power::None)
}

/// Mask (bit = `Set`) of every implemented set.
pub fn implemented_sets() -> u16 {
    SET_NAMES.iter().filter(|(_, s)| set_implemented(*s)).fold(0, |m, (_, s)| m | 1 << *s as u16)
}

/// Parse a `--sets` value: `core`, or `core+european+oceania` (`,` also
/// separates), or `all` (every implemented set). Unimplemented sets are refused.
pub fn parse_sets(v: &str) -> Result<u16, String> {
    if v == "all" {
        return Ok(implemented_sets());
    }
    let mut m = 0u16;
    for part in v.split(|c| c == '+' || c == ',') {
        let s = SET_NAMES.iter().find(|(n, _)| *n == part).ok_or(format!("unknown set {part:?}"))?.1;
        if !set_implemented(s) {
            return Err(format!("set {part:?} is not implemented in the engine yet"));
        }
        m |= 1 << s as u16;
    }
    if m & 1 << crate::data::Set::Core as u16 == 0 {
        return Err("the core set is required".into());
    }
    Ok(m)
}

/// `--sets` name of a mask, e.g. `core+european+oceania`.
pub fn sets_name(mask: u16) -> String {
    SET_NAMES.iter().filter(|(_, s)| mask >> *s as u16 & 1 == 1).map(|(n, _)| *n).collect::<Vec<_>>().join("+")
}

pub fn game_config(players: u8, sets: u16) -> crate::Config {
    let mut c = crate::Config::core(players);
    c.sets = sets;
    c
}

pub fn n_seats_ok(n: u8) -> bool {
    (2..=MAX_PLAYERS as u8).contains(&n)
}

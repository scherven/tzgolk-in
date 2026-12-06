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
//!         xp=E xpr=R  (with greedy3) explore early: before round R (default 2)
//!                     uniform steps with prob E, uniform bird choice
//!         qnorm=1     min-max normalised child values in PUCT (I5)
//!         gumbel=M    Gumbel top-M root with sequential halving (I5);
//!                     cvisit=50 cscale=1.0 set its σ
//!                     gnoise=1 scales its root noise (0 for play)
//!         forced=K    KataGo forced playouts + target pruning (root, self-play's
//!                     noisy full searches only; K = 2 in KataGo)
//!         plan=K      strategy plan K (src/plan.rs: 1 engine, 2 eggs, 3 birds,
//!                     4 brown, 5 theirs) tilts our own priors; plank=S strength (0.7)
//!         planner=1   plan-conditioned net: each round commit to the plan whose
//!                     value (net, plan as input) is highest; the search tilts
//!                     the plan-free prior by it (self-play: --plan-eps explores)
//!         f6=1        renormalise priors when a determinization adds steps (F6)
//!         reuse=1     keep the tree between the player's own decisions (I7)
//!         fastdet=1   cheaper determinization, same distribution (a
//!                     different random stream)
//!         blas=1      network layers through Accelerate (sgemm, one row):
//!                     ~2.5x faster evals, same net to float rounding (~1e-7);
//!                     deterministic (a function of the position alone)
//! ```

use crate::engine;
use crate::frame::Step;
use crate::ids::*;
use crate::mcts::{Evaluator, Event, NetEval, Playout, RolloutEval, Search, SearchConfig, SearchResult, Tree, UniformEval, Utility};
use crate::nn::{BatchScratch, Net, Scratch};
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
    /// `blas=1`: evaluate through `Net::evaluate_batch` (Accelerate GEMMs).
    pub blas: bool,
}

impl AgentSpec {
    pub fn parse(spec: &str, util: Utility) -> Result<AgentSpec, String> {
        let mut cfg = SearchConfig { util, ..SearchConfig::default() };
        let mut mix = 0.0;
        let mut playout = Playout::Random;
        let mut blas = false;
        let (mut xp, mut xpr): (Option<f32>, u8) = (None, 2);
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
                "xp" => xp = Some(x),
                "xpr" => xpr = x as u8,
                "qnorm" => cfg.qnorm = x != 0.0,
                "gumbel" => {
                    if x < 0.0 || x.fract() != 0.0 {
                        return Err(format!("gumbel=M needs a whole M >= 0, got {kv:?}"));
                    }
                    cfg.gumbel_m = x as u32
                }
                "cvisit" => cfg.c_visit = x,
                "cscale" => cfg.c_scale = x,
                "gnoise" => cfg.gumbel_noise = x,
                "forced" => cfg.forced_k = x,
                "plan" => {
                    if crate::plan::plan(x as u8).is_none() && x != 0.0 {
                        return Err(format!("plan=K: K in 1..={} ({kv:?})", crate::plan::PLANS.len()));
                    }
                    cfg.plan = x as u8
                }
                "plank" => cfg.plan_k = x,
                "planner" => cfg.planner = x != 0.0,
                "f6" => cfg.f6 = x != 0.0,
                "reuse" => cfg.reuse = x != 0.0,
                "blas" => blas = x != 0.0,
                "fastdet" => cfg.fastdet = x != 0.0,
                _ => return Err(format!("unknown option {k:?} in {spec:?}")),
            }
        }
        if let Some(early) = xp {
            match playout {
                Playout::Greedy3(eps) => playout = Playout::Greedy3X { eps, early, rounds: xpr },
                _ => return Err(format!("xp= needs greedy3= playouts in {spec:?}")),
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
        if blas {
            // Accelerate reads this once, at its first call: keep each GEMM on
            // the calling thread (the callers are already one per core).
            if std::env::var_os("VECLIB_MAXIMUM_THREADS").is_none() {
                std::env::set_var("VECLIB_MAXIMUM_THREADS", "1");
            }
        }
        Ok(AgentSpec { spec: spec.to_string(), kind, cfg, mix, playout, blas })
    }

    pub fn player(&self, seed: u64) -> Player {
        Player {
            spec: self.clone(),
            rng: SmallRng::seed_from_u64(seed),
            scratch: Scratch::default(),
            bscratch: BatchScratch::default(),
            tree: Default::default(),
            log: Default::default(),
            reuse_hits: 0,
            plan: [0; MAX_PLAYERS],
            plan_round: [u8::MAX; MAX_PLAYERS],
            plan_eps: 0.0,
            plan_counts: [0; 8],
        }
    }
}

/// One seat's agent, owned by one thread.
pub struct Player {
    pub spec: AgentSpec,
    pub rng: SmallRng,
    scratch: Scratch,
    /// `blas=1`: buffers for the one-row GEMM path.
    bscratch: BatchScratch,
    /// `reuse=1`, per seat this player plays (one in an arena, every seat in
    /// self-play): the tree of the seat's last search, and every event since
    /// (fed by `observe`; `play_game` and self-play do it). A seat only ever
    /// continues its own tree.
    tree: [Option<Tree>; MAX_PLAYERS],
    log: [Vec<Event>; MAX_PLAYERS],
    /// `reuse=1`: searches that continued the previous tree.
    pub reuse_hits: u32,
    /// `planner=1`: each seat's committed plan and the round it was chosen in.
    pub plan: [u8; MAX_PLAYERS],
    plan_round: [u8; MAX_PLAYERS],
    /// `planner=1`: probability of a uniformly random plan (self-play's
    /// `--plan-eps`; 0 in arenas).
    pub plan_eps: f32,
    /// Plans chosen so far, by plan (0 = none), for the run's log.
    pub plan_counts: [u32; 8],
}

/// One search; with `reuse=1`, continuing `tree` along `log` when it matches.
fn go<E: Evaluator>(
    cfg: SearchConfig,
    ev: &mut E,
    rng: &mut SmallRng,
    s: &GameState,
    trees: &mut [Option<Tree>; MAX_PLAYERS],
    logs: &mut [Vec<Event>; MAX_PLAYERS],
    hits: &mut u32,
) -> SearchResult {
    if !cfg.reuse {
        return Search::new(cfg, ev, rng).run(s);
    }
    let me = match engine::node(s) {
        engine::Node::Decision(m) => m,
        _ => panic!("search at a non-decision node"),
    };
    let (tree, log) = (&mut trees[me.idx()], &mut logs[me.idx()]);
    let mut search = Search::new(cfg, ev, rng);
    let res = search.run_from(s, tree.take().map(|t| (t, &log[..])));
    *hits += (res.reused > 0) as u32;
    *tree = Some(search.take_tree(me));
    log.clear();
    res
}

impl Player {
    /// Search the position (a decision for its mover) with `sims` simulations.
    /// `None` for agents that do not search.
    /// `s` with the mover's committed plan (`planner=1`; choosing it at the
    /// mover's first decision of each round). Without a planner, `s` itself.
    pub fn planned(&mut self, s: &GameState) -> GameState {
        let mut t = *s;
        if !self.spec.cfg.planner {
            return t;
        }
        let m = match engine::node(s) {
            engine::Node::Decision(m) => m,
            _ => return t,
        };
        let i = m.idx();
        if self.plan_round[i] != s.round {
            self.plan_round[i] = s.round;
            self.plan[i] = self.choose_plan(s, m);
            self.plan_counts[self.plan[i] as usize] += 1;
        }
        t.plan[i] = self.plan[i];
        t
    }

    fn choose_plan(&mut self, s: &GameState, m: Seat) -> u8 {
        let k = crate::plan::PLANS.len() as u8;
        if self.plan_eps > 0.0 && self.rng.gen::<f32>() < self.plan_eps {
            return self.rng.gen_range(0..=k);
        }
        let Kind::MctsNet(net) = &self.spec.kind else { return 0 };
        let legal = engine::legal_steps(s);
        let (mut best, mut bv) = (0u8, f32::NEG_INFINITY);
        for p in 0..=k {
            let mut t = *s;
            t.plan[m.idx()] = p;
            let v = net.evaluate(&t, m, &legal, &mut self.scratch).value[m.idx()];
            if v > bv {
                bv = v;
                best = p;
            }
        }
        best
    }

    /// The raw net's value (utility share) and predicted final score per
    /// absolute seat at a decision node, from the mover's encoding (with its
    /// plan, `planner=1`). `None` without a net or at a non-decision node.
    pub fn net_value(&mut self, s: &GameState) -> Option<([f32; MAX_PLAYERS], [f32; MAX_PLAYERS])> {
        let engine::Node::Decision(m) = engine::node(s) else { return None };
        let t = self.planned(s);
        let Kind::MctsNet(net) = &self.spec.kind else { return None };
        let legal = engine::legal_steps(&t);
        let e = net.evaluate(&t, m, &legal, &mut self.scratch);
        Some((e.value, e.score))
    }

    pub fn search(&mut self, s: &GameState, sims: u32, noise: bool) -> Option<SearchResult> {
        let planned;
        let s = if self.spec.cfg.planner {
            planned = self.planned(s);
            &planned
        } else {
            s
        };
        let mut cfg = self.spec.cfg;
        cfg.sims = sims;
        cfg.root_noise = noise;
        let seed = self.rng.gen();
        let mut rng = SmallRng::seed_from_u64(seed);
        let (tree, log, hits) = (&mut self.tree, &mut self.log, &mut self.reuse_hits);
        match &self.spec.kind {
            Kind::Random | Kind::Greedy(_) | Kind::Greedy2(_) | Kind::Greedy3(_) | Kind::Policy(_) => None,
            Kind::MctsRollout => {
                let mut ev =
                    RolloutEval { rng: SmallRng::seed_from_u64(self.rng.gen()), util: cfg.util, policy: self.spec.playout };
                Some(go(cfg, &mut ev, &mut rng, s, tree, log, hits))
            }
            Kind::MctsUniform => Some(go(cfg, &mut UniformEval, &mut rng, s, tree, log, hits)),
            Kind::MctsNet(net) => {
                let mut ev = NetEval::new(net.clone());
                ev.mix = self.spec.mix;
                ev.policy = self.spec.playout;
                ev.util = cfg.util;
                ev.rng = SmallRng::seed_from_u64(self.rng.gen());
                if self.spec.blas {
                    ev.batch = Some(std::mem::take(&mut self.bscratch));
                }
                let res = go(cfg, &mut ev, &mut rng, s, tree, log, hits);
                if let Some(b) = ev.batch.take() {
                    self.bscratch = b;
                }
                Some(res)
            }
        }
    }

    /// Record an event of the game (every decision, by any seat, and every
    /// chance outcome, in order) for `reuse=1`; a no-op otherwise. A player
    /// that is never told never reuses.
    pub fn observe(&mut self, e: Event) {
        if self.spec.cfg.reuse {
            for (tree, log) in self.tree.iter().zip(self.log.iter_mut()) {
                // Seats with no tree have nothing to continue.
                if tree.is_some() {
                    log.push(e);
                }
            }
        }
    }

    /// Drop the kept trees and event logs (`reuse=1`), e.g. between games.
    pub fn reset_tree(&mut self) {
        self.tree.iter_mut().for_each(|t| *t = None);
        self.log.iter_mut().for_each(|l| l.clear());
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
                let e = if self.spec.blas {
                    net.evaluate_batch(&[(s, mover, &legal[..])], &mut self.bscratch).pop().unwrap()
                } else {
                    net.evaluate(s, mover, &legal, &mut self.scratch)
                };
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
    // reuse=1 players are told every event (`observe` is a no-op for others).
    let tell = players.iter().any(|p| p.spec.cfg.reuse);
    loop {
        match engine::node(&s) {
            engine::Node::Terminal => return s,
            engine::Node::Chance => {
                let o = engine::sample_chance(&s, rng);
                if tell {
                    let frame = *s.stack.top().unwrap();
                    players.iter_mut().for_each(|p| p.observe(Event::Chance { frame, outcome: o }));
                }
                engine::apply_chance(&mut s, o);
            }
            engine::Node::Decision(m) => {
                let st = players[m.idx()].act(&s);
                if tell {
                    let sig = crate::mcts::state_signature(&s);
                    players.iter_mut().for_each(|p| p.observe(Event::Decision { sig, step: st }));
                }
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

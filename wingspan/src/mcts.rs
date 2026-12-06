//! Tree search for a stochastic, imperfect-information, multi-player game
//! (TRAINING.md §2 explains the choices).
//!
//! - **PUCT** with the network's priors over the legal steps, max^n backup: a
//!   value is a vector with one entry per seat, and each decision node selects
//!   by the entry of the seat that moves there.
//! - **Determinization per simulation** (single-observer information-set MCTS):
//!   every simulation starts from a fresh `determinize(root, searcher)`, so the
//!   searcher's statistics average over the opponents' hands and the deck
//!   instead of over-fitting one guess. The root's legal steps depend only on
//!   what the searcher sees, so they are the same in every determinization.
//! - **Chance nodes are sampled**: each simulation samples the outcome from the
//!   current (determinized) state. The tree branches on outcomes the searcher
//!   can observe (dice, tray refills, its own draws); outcomes it cannot (an
//!   opponent's private draw, a face-down tuck) do not branch, so the searcher's
//!   own later nodes are keyed only on what it would actually know.
//! - Nodes keep no state: a simulation re-applies the path's steps to its own
//!   determinization. A node's children are keyed by (step, observed chance
//!   outcomes, next mover and frame kind). Opponent nodes can see different
//!   legal steps in different determinizations; a step met for the first time
//!   after expansion gets a uniform prior.
//! - Forced decisions never reach the search (`Config::auto_forced`).
//!
//! Options (`SearchConfig`, agent-spec flags; every default is the search
//! above, unchanged):
//! - `qnorm`: at every node the mover's visited child means are min-max
//!   normalised to [0, 1] before the PUCT term (unvisited: the fpu value,
//!   normalised and clamped); fewer than two distinct means: raw values.
//! - `gumbel_m = M`: root only. g ~ Gumbel(0,1) per root step (no Dirichlet
//!   noise); the top M by g + log prior enter sequential halving
//!   (`halving_plan`) over the sims; the chosen step is the best survivor by
//!   g + log prior + σ(completed Q), σ(q) = (c_visit + max N) · c_scale · q
//!   with q on the utility's [0, 1] scale. Interior nodes stay PUCT (not the
//!   paper's deterministic non-root selection). `SearchResult::improved_policy`
//!   is softmax(log prior + σ(completed Q)).
//! - `f6`: a step first seen after expansion still gets 1/k, then the node's
//!   priors are all divided by their sum (mass back to 1).
//! - `reuse` (`agent::Player`): `run_from` continues the previous tree when
//!   the events since its root lead, by the same child keys as a simulation,
//!   to an expanded node with exactly the new root's steps; else a fresh tree.

use crate::determinize::determinize;
use crate::engine::{self, Node};
use crate::frame::{DrawDest, Frame, Outcome, Step};
use crate::ids::*;
use crate::nn::{Net, Scratch};
use crate::score;
use crate::state::GameState;
use rand::Rng;
use smallvec::SmallVec;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

pub type Values = [f32; MAX_PLAYERS];

// ---------------------------------------------------------------------------
// Utility
// ---------------------------------------------------------------------------

/// What a seat is playing for, in [0, 1] and summing to 1 over the seats:
/// `(1 - beta) * win_share + beta * softmax(score / temp)`. `beta = 0` is the
/// pure win objective; a small `beta` gives early generations a denser signal
/// (more points is better even when not winning).
#[derive(Clone, Copy, Debug)]
pub struct Utility {
    pub beta: f32,
    pub temp: f32,
}

impl Default for Utility {
    fn default() -> Self {
        Utility { beta: 0.3, temp: 8.0 }
    }
}

impl Utility {
    pub fn of_scores(&self, n: u8, scores: &[u32; MAX_PLAYERS], win: &[f32; MAX_PLAYERS]) -> Values {
        let n = n as usize;
        let mut out = [0.0; MAX_PLAYERS];
        let m = (0..n).map(|p| scores[p]).max().unwrap_or(0) as f32;
        let mut z = 0.0;
        let mut soft = [0.0f32; MAX_PLAYERS];
        for p in 0..n {
            soft[p] = ((scores[p] as f32 - m) / self.temp).exp();
            z += soft[p];
        }
        for p in 0..n {
            out[p] = (1.0 - self.beta) * win[p] + self.beta * soft[p] / z;
        }
        out
    }
    pub fn terminal(&self, s: &GameState) -> Values {
        self.of_scores(s.n(), &score::scores(s), &score::win_share(s))
    }
}

// ---------------------------------------------------------------------------
// Evaluators
// ---------------------------------------------------------------------------

pub trait Evaluator {
    /// Priors over `legal` (same order, summing to 1) written to `priors`, and
    /// the utility per absolute seat.
    fn evaluate(&mut self, s: &GameState, mover: Seat, legal: &[Step], priors: &mut Vec<f32>) -> Values;
    fn name(&self) -> String;
}

/// Uniform priors; the value is the utility of one uniformly random playout.
/// The generation-0 evaluator, before any network exists.
pub struct RolloutEval<R: Rng> {
    pub rng: R,
    pub util: Utility,
    pub policy: Playout,
}

pub fn random_playout<R: Rng>(s: &mut GameState, rng: &mut R) {
    loop {
        match engine::node(s) {
            Node::Terminal => return,
            Node::Chance => {
                let o = engine::sample_chance(s, rng);
                engine::apply_chance(s, o);
            }
            Node::Decision(_) => {
                let ls = engine::legal_steps(s);
                // An engine bug, never a legal position: say where (self-play
                // catches the panic and logs the game, `selfplay --replay`).
                assert!(!ls.is_empty(), "no legal step at a decision: stack {:?}", s.stack);
                engine::apply_step(s, ls[rng.gen_range(0..ls.len())]);
            }
        }
    }
}

/// How a playout picks its steps (IMPROVEMENT-PLAN.md I4).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Playout {
    /// Uniform over the legal steps (the original rollout).
    #[default]
    Random,
    /// `greedy_step` with this exploration rate.
    Greedy(f32),
    /// `greedy2_step` (food-aware) with this exploration rate.
    Greedy2(f32),
    /// `greedy3_step` (food-aware, row-aware) with this exploration rate.
    Greedy3(f32),
    /// greedy3 that explores early (`xp=`, `xpr=`): before round `rounds`
    /// each step is uniform with probability `early`, and the bird to play is
    /// uniform over the playable ones instead of the most printed points (so
    /// low-point engine birds get played in playouts). From round `rounds` on,
    /// greedy3 with `eps`.
    Greedy3X { eps: f32, early: f32, rounds: u8 },
}

/// The I4 heuristic, exactly as IMPROVEMENT-PLAN.md states it. With
/// probability `eps` a uniform step. Otherwise, choosing the turn's action
/// (`ChooseAction`): play the playable bird with the most points; else, with
/// any bird in hand (none affordable), gain food; else from round 3 on, lay
/// eggs if any bird has room; else draw cards. Choosing which bird to play
/// (`PlayPick`): the one with the most points. Every other decision: uniform.
/// Ties are broken uniformly.
pub fn greedy_step<R: Rng>(s: &GameState, legal: &[Step], eps: f32, rng: &mut R) -> Step {
    use crate::frame::ActionKind;
    let uniform = |rng: &mut R| legal[rng.gen_range(0..legal.len())];
    if legal.len() == 1 || rng.gen::<f32>() < eps {
        return uniform(rng);
    }
    let best_card = |rng: &mut R| -> Option<Step> {
        let mut best: SmallVec<[Step; 8]> = SmallVec::new();
        let mut top = -1i32;
        for &st in legal {
            if let Step::Card(c) = st {
                let pts = crate::data::BIRDS[c.0 as usize].points as i32;
                if pts > top {
                    top = pts;
                    best.clear();
                }
                if pts == top {
                    best.push(st);
                }
            }
        }
        (!best.is_empty()).then(|| best[rng.gen_range(0..best.len())])
    };
    match s.stack.top() {
        Some(Frame::ChooseAction) => {
            if let Some(st) = best_card(rng) {
                return st;
            }
            let act = |k: ActionKind| Step::Action(k as u8);
            let pl = s.player(s.active);
            let want = if !pl.hand.is_empty() {
                act(ActionKind::GainFood)
            } else if s.round >= 2 && pl.birds().any(|(_, _, sl)| sl.eggs < crate::data::BIRDS[sl.bird as usize].egg_limit) {
                act(ActionKind::LayEggs)
            } else {
                act(ActionKind::DrawCards)
            };
            if legal.contains(&want) {
                want
            } else {
                uniform(rng)
            }
        }
        Some(Frame::PlayPick { .. }) => best_card(rng).unwrap_or_else(|| uniform(rng)),
        _ => uniform(rng),
    }
}

/// Uniform among the legal steps with the highest `score`.
fn argmax_by<R: Rng>(legal: &[Step], rng: &mut R, mut score: impl FnMut(Step) -> i32) -> Step {
    let mut best: SmallVec<[Step; 16]> = SmallVec::new();
    let mut top = i32::MIN;
    for &st in legal {
        let v = score(st);
        if v > top {
            top = v;
            best.clear();
        }
        if v == top {
            best.push(st);
        }
    }
    best[rng.gen_range(0..best.len())]
}

/// The food the mover still lacks for its target bird: the highest-point
/// bird in hand that it cannot play now (or, if it can play every bird, the
/// highest-point one). `either` costs ("/") count each of their foods as
/// needed; wild icons are returned separately.
pub fn food_need(s: &GameState, p: Seat) -> ([u8; N_FOOD], u8) {
    food_need_of(s, p, false)
}

/// Can `c` go into some row of `p`'s mat that is not full (ignoring cost)?
pub fn placeable(s: &GameState, p: Seat, c: CardId) -> bool {
    let pl = s.player(p);
    let b = &crate::data::BIRDS[c.0 as usize];
    HABITATS.iter().any(|&h| b.lives_in(h) && pl.spaces_in(h) < crate::state::ROW_LEN)
}

/// `food_need`, optionally choosing the target only among birds that still
/// have an open row (`greedy3`).
pub fn food_need_of(s: &GameState, p: Seat, placeable_only: bool) -> ([u8; N_FOOD], u8) {
    let pl = s.player(p);
    let mut target: Option<(u8, bool, CardId)> = None;
    for c in pl.hand.iter() {
        if placeable_only && !placeable(s, p, c) {
            continue;
        }
        let b = &crate::data::BIRDS[c.0 as usize];
        let missing = (0..N_FOOD).any(|f| b.cost.food[f] > pl.food[f]) || b.cost.wild > 0;
        let key = (missing, b.points);
        if target.map_or(true, |(pts, m, _)| key > (m, pts)) {
            target = Some((b.points, missing, c));
        }
    }
    let mut need = [0u8; N_FOOD];
    let Some((_, _, c)) = target else {
        return (need, 0);
    };
    let cost = &crate::data::BIRDS[c.0 as usize].cost;
    for f in 0..N_FOOD {
        need[f] = if cost.either { (cost.food[f] > 0 && pl.food[f] == 0) as u8 } else { cost.food[f].saturating_sub(pl.food[f]) };
    }
    (need, cost.wild)
}

/// The food-aware heuristic (`greedy2`, IMPROVEMENT-PLAN.md I4, second
/// version). With probability `eps` a uniform step. Otherwise:
/// - choosing the action: as `greedy_step` (best playable bird, else gain
///   food with birds in hand, else lay eggs from round 3, else draw);
/// - choosing which bird to play: the most points;
/// - taking food (birdfeeder dice): a food the target bird still needs, else
///   any food over resetting or stopping (the target is the highest-point bird
///   in hand that cannot be played yet);
/// - paying food for a bird: the food held in the largest surplus over what
///   the next target needs;
/// - choosing a habitat to play into: the row with the fewest birds;
/// - drawing: the face-up bird with the most points if it has 4 or more,
///   else the deck; laying eggs: any slot, never stopping early;
/// - every other decision: uniform.
/// Ties are broken uniformly.
pub fn greedy2_step<R: Rng>(s: &GameState, legal: &[Step], eps: f32, rng: &mut R) -> Step {
    if legal.len() == 1 || rng.gen::<f32>() < eps {
        return legal[rng.gen_range(0..legal.len())];
    }
    let pts = |c: CardId| crate::data::BIRDS[c.0 as usize].points as i32;
    let mover = match engine::node(s) {
        Node::Decision(m) => m,
        _ => s.active,
    };
    match s.stack.top() {
        Some(Frame::ChooseAction) | Some(Frame::PlayPick { .. }) => greedy_step(s, legal, 0.0, rng),
        Some(Frame::TakeDice { .. }) => {
            let (need, wild) = food_need(s, mover);
            argmax_by(legal, rng, |st| match st {
                Step::Die(_, f) => 1 + (need[f as usize] > 0) as i32 * 2 + (wild > 0) as i32,
                _ => 0,
            })
        }
        Some(Frame::PlayFood { p, .. }) => {
            let pl = s.player(*p);
            let (need, _) = food_need(s, *p);
            argmax_by(legal, rng, |st| match st {
                Step::Food(f) => pl.food[f as usize] as i32 - need[f as usize] as i32,
                _ => i32::MIN + 1,
            })
        }
        Some(Frame::PlayHabitat { p, .. }) => {
            let pl = s.player(*p);
            argmax_by(legal, rng, |st| match st {
                Step::Habitat(h) => -(pl.birds_in(h) as i32),
                _ => -100,
            })
        }
        Some(Frame::DrawCards { .. }) => {
            let best_tray = legal.iter().filter_map(|st| if let Step::Card(c) = st { Some(pts(*c)) } else { None }).max();
            let take_tray = best_tray.map_or(false, |b| b >= 4) || !legal.contains(&Step::Deck);
            argmax_by(legal, rng, |st| match st {
                Step::Card(c) if take_tray => 100 + pts(c),
                Step::Deck => 50,
                Step::Stop => 0,
                _ => 10,
            })
        }
        Some(Frame::LayEggs { .. }) | Some(Frame::EggBonus { .. }) => {
            argmax_by(legal, rng, |st| if st == Step::Stop { 0 } else { 1 })
        }
        _ => legal[rng.gen_range(0..legal.len())],
    }
}

/// `greedy2` with the stall fixed (`heurdiag` found pure `greedy2` spending a
/// quarter of its turns gaining food for birds whose habitat rows were full).
/// Choosing the action: play the playable bird with the most points; else if a
/// bird in hand has an open row and lacks food, gain food; else (every bird in
/// hand is blocked by full rows, or has its food but not the eggs) lay eggs if
/// any bird has room, else draw cards. Food choices target only birds with an
/// open row. Every other decision as `greedy2_step`.
pub fn greedy3_step<R: Rng>(s: &GameState, legal: &[Step], eps: f32, rng: &mut R) -> Step {
    use crate::frame::ActionKind;
    if legal.len() == 1 || rng.gen::<f32>() < eps {
        return legal[rng.gen_range(0..legal.len())];
    }
    let mover = match engine::node(s) {
        Node::Decision(m) => m,
        _ => s.active,
    };
    match s.stack.top() {
        Some(Frame::ChooseAction) => {
            if legal.iter().any(|x| matches!(x, Step::Card(_))) {
                return greedy_step(s, legal, 0.0, rng);
            }
            let pl = s.player(s.active);
            let open: SmallVec<[CardId; 16]> = pl.hand.iter().filter(|&c| placeable(s, s.active, c)).collect();
            let lacks_food = open.iter().any(|&c| {
                let b = &crate::data::BIRDS[c.0 as usize];
                let spare: u32 = pl.food.iter().map(|&x| x as u32).sum();
                let need: u32 = if b.cost.either {
                    (0..N_FOOD).all(|f| b.cost.food[f] == 0 || pl.food[f] == 0) as u32
                } else {
                    (0..N_FOOD).map(|f| b.cost.food[f].saturating_sub(pl.food[f]) as u32).sum()
                };
                let printed: u32 = if b.cost.either { 1 } else { b.cost.food.iter().map(|&x| x as u32).sum() };
                need > 0 || printed + b.cost.wild as u32 > spare
            });
            let room = pl.birds().any(|(_, _, sl)| sl.eggs < crate::data::BIRDS[sl.bird as usize].egg_limit);
            let act = |k: ActionKind| Step::Action(k as u8);
            let want = if lacks_food {
                act(ActionKind::GainFood)
            } else if room && (s.round >= 2 || !open.is_empty()) {
                act(ActionKind::LayEggs)
            } else {
                act(ActionKind::DrawCards)
            };
            if legal.contains(&want) {
                want
            } else {
                legal[rng.gen_range(0..legal.len())]
            }
        }
        Some(Frame::TakeDice { .. }) => {
            let (need, wild) = food_need_of(s, mover, true);
            argmax_by(legal, rng, |st| match st {
                Step::Die(_, f) => 1 + (need[f as usize] > 0) as i32 * 2 + (wild > 0) as i32,
                _ => 0,
            })
        }
        Some(Frame::PlayFood { p, .. }) => {
            let pl = s.player(*p);
            let (need, _) = food_need_of(s, *p, true);
            argmax_by(legal, rng, |st| match st {
                Step::Food(f) => pl.food[f as usize] as i32 - need[f as usize] as i32,
                _ => i32::MIN + 1,
            })
        }
        _ => greedy2_step(s, legal, 0.0, rng),
    }
}

/// `Playout::Greedy3X`: exploratory greedy3 in the first `rounds` rounds.
fn explore_playout<R: Rng>(s: &mut GameState, rng: &mut R, eps: f32, early: f32, rounds: u8) {
    loop {
        match engine::node(s) {
            Node::Terminal => return,
            Node::Chance => {
                let o = engine::sample_chance(s, rng);
                engine::apply_chance(s, o);
            }
            Node::Decision(_) => {
                let ls = engine::legal_steps(s);
                assert!(!ls.is_empty(), "no legal step at a decision: stack {:?}", s.stack);
                let st = if s.round < rounds {
                    let cards = ls.iter().filter(|x| matches!(x, Step::Card(_))).count();
                    let bird_pick = matches!(s.stack.top(), Some(Frame::ChooseAction) | Some(Frame::PlayPick { .. }));
                    if ls.len() > 1 && rng.gen::<f32>() < early {
                        ls[rng.gen_range(0..ls.len())]
                    } else if bird_pick && cards > 0 {
                        // Any playable bird, not the most points.
                        let k = rng.gen_range(0..cards);
                        *ls.iter().filter(|x| matches!(x, Step::Card(_))).nth(k).unwrap()
                    } else {
                        greedy3_step(s, &ls, 0.0, rng)
                    }
                } else {
                    greedy3_step(s, &ls, eps, rng)
                };
                engine::apply_step(s, st);
            }
        }
    }
}

/// Play to the end with `policy` at every decision.
pub fn playout<R: Rng>(s: &mut GameState, rng: &mut R, policy: Playout) {
    let (eps, v2) = match policy {
        Playout::Random => return random_playout(s, rng),
        Playout::Greedy(e) => (e, 1u8),
        Playout::Greedy2(e) => (e, 2u8),
        Playout::Greedy3(e) => (e, 3u8),
        Playout::Greedy3X { eps, early, rounds } => return explore_playout(s, rng, eps, early, rounds),
    };
    loop {
        match engine::node(s) {
            Node::Terminal => return,
            Node::Chance => {
                let o = engine::sample_chance(s, rng);
                engine::apply_chance(s, o);
            }
            Node::Decision(_) => {
                let ls = engine::legal_steps(s);
                assert!(!ls.is_empty(), "no legal step at a decision: stack {:?}", s.stack);
                let st = match v2 {
                    1 => greedy_step(s, &ls, eps, rng),
                    2 => greedy2_step(s, &ls, eps, rng),
                    _ => greedy3_step(s, &ls, eps, rng),
                };
                engine::apply_step(s, st);
            }
        }
    }
}

impl<R: Rng> Evaluator for RolloutEval<R> {
    fn evaluate(&mut self, s: &GameState, _mover: Seat, legal: &[Step], priors: &mut Vec<f32>) -> Values {
        priors.clear();
        priors.resize(legal.len(), 1.0 / legal.len() as f32);
        let mut t = *s;
        playout(&mut t, &mut self.rng, self.policy);
        self.util.terminal(&t)
    }
    fn name(&self) -> String {
        "rollout".into()
    }
}

/// Uniform priors and an uninformative value (an equal share per seat): the
/// search sees only terminal nodes. A floor baseline for the arena.
pub struct UniformEval;

impl Evaluator for UniformEval {
    fn evaluate(&mut self, s: &GameState, _mover: Seat, legal: &[Step], priors: &mut Vec<f32>) -> Values {
        priors.clear();
        priors.resize(legal.len(), 1.0 / legal.len() as f32);
        let mut v = [0.0; MAX_PLAYERS];
        for p in 0..s.n() as usize {
            v[p] = 1.0 / s.n() as f32;
        }
        v
    }
    fn name(&self) -> String {
        "uniform".into()
    }
}

/// The network's priors and value head. With `mix > 0` the value is
/// `(1 - mix) * net + mix * one random playout` (AlphaGo's lambda): early
/// generations, whose value head has seen little data, keep the rollout's
/// signal while their policy prior already sharpens the search.
pub struct NetEval {
    pub net: Arc<Net>,
    pub scratch: Scratch,
    pub mix: f32,
    pub rng: rand::rngs::SmallRng,
    pub util: Utility,
    /// The policy of the `mix` playout.
    pub policy: Playout,
    /// `blas=1`: evaluate through `Net::evaluate_batch` with these buffers.
    pub batch: Option<crate::nn::BatchScratch>,
}

impl NetEval {
    pub fn new(net: Arc<Net>) -> NetEval {
        use rand::SeedableRng;
        NetEval { net, scratch: Scratch::default(), mix: 0.0, rng: rand::rngs::SmallRng::seed_from_u64(0), util: Utility::default(), policy: Playout::Random, batch: None }
    }
}

impl Evaluator for NetEval {
    fn evaluate(&mut self, s: &GameState, mover: Seat, legal: &[Step], priors: &mut Vec<f32>) -> Values {
        let e = match self.batch.as_mut() {
            Some(b) => self.net.evaluate_batch(&[(s, mover, legal)], b).pop().unwrap(),
            None => self.net.evaluate(s, mover, legal, &mut self.scratch),
        };
        priors.clear();
        priors.extend_from_slice(&e.priors);
        if self.mix <= 0.0 {
            return e.value;
        }
        let mut t = *s;
        playout(&mut t, &mut self.rng, self.policy);
        let r = self.util.terminal(&t);
        let mut v = e.value;
        for p in 0..MAX_PLAYERS {
            v[p] = (1.0 - self.mix) * v[p] + self.mix * r[p];
        }
        v
    }
    fn name(&self) -> String {
        format!("net:{}", self.net.label)
    }
}

// ---------------------------------------------------------------------------
// Tree
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct SearchConfig {
    pub sims: u32,
    pub c_puct: f32,
    /// Unvisited children are valued at the parent's mean minus this.
    pub fpu: f32,
    pub dirichlet_alpha: f32,
    pub dirichlet_eps: f32,
    pub root_noise: bool,
    /// Scores terminal nodes. Keep it equal to the evaluator's (`RolloutEval`)
    /// and to the training target (`train.py --beta/--temp`).
    pub util: Utility,
    /// I5 (`qnorm=1`): min-max normalise the mover's child means at each
    /// node before adding the exploration term (MuZero). Off: raw means.
    pub qnorm: bool,
    /// I5 (`gumbel=M`): Gumbel top-M root with sequential halving
    /// (Danihelka et al. 2022). 0 = off (PUCT root).
    pub gumbel_m: u32,
    /// σ(q) = (c_visit + max_b N(b)) · c_scale · q for the Gumbel root and
    /// `SearchResult::improved_policy` (`cvisit=`, `cscale=`).
    pub c_visit: f32,
    pub c_scale: f32,
    /// Scale of the Gumbel root's noise (`gnoise=`): 1 samples the root move,
    /// as self-play wants; 0 for play (the paper's evaluation setting).
    pub gumbel_noise: f32,
    /// F6 (`f6=1`): renormalise a node's priors when a later determinization
    /// adds steps (off: the new steps' 1/k is appended on top of mass 1).
    pub f6: bool,
    /// I7 (`reuse=1`): `agent::Player` keeps its tree between its own
    /// decisions (`Search::run_from`). Read by the player, not by `run`.
    pub reuse: bool,
    /// `fastdet=1`: `determinize_fast` (same distribution, cheaper).
    pub fastdet: bool,
    /// `forced=K` (KataGo forced playouts), only with root noise (self-play's
    /// full searches): a root child with fewer than sqrt(K · prior · N)
    /// visits is visited next; the result's visits are then pruned of those
    /// forced visits wherever the child would not have earned them by PUCT,
    /// and children left with one visit drop to 0. 0 = off.
    pub forced_k: f32,
    /// `plan=K` (crate::plan): tilt the searcher's own priors by strategy K
    /// with strength `plank=S`. 0 = off.
    pub plan: u8,
    pub plan_k: f32,
    /// `planner=1` (agent::Player): commit to a plan per seat per round, the
    /// one the net values most (plan-conditioned nets), and search with it.
    pub planner: bool,
}

impl Default for SearchConfig {
    fn default() -> Self {
        SearchConfig {
            sims: 200,
            c_puct: 1.0,
            fpu: 0.05,
            dirichlet_alpha: 0.5,
            dirichlet_eps: 0.25,
            root_noise: false,
            util: Utility::default(),
            qnorm: false,
            gumbel_m: 0,
            c_visit: 50.0,
            c_scale: 1.0,
            gumbel_noise: 1.0,
            f6: false,
            reuse: false,
            forced_k: 0.0,
            plan: 0,
            plan_k: 0.7,
            planner: false,
            fastdet: false,
        }
    }
}

struct Edge {
    step: Step,
    prior: f32,
    n: u32,
    w: Values,
    kids: SmallVec<[(u64, u32); 2]>,
}

struct TNode {
    terminal: bool,
    expanded: bool,
    n: u32,
    wsum: Values,
    edges: Vec<Edge>,
    /// The evaluator's value when the node was expanded (v̂ of the Gumbel
    /// mixed value; never read by the default search).
    v0: Values,
}

impl TNode {
    fn empty() -> TNode {
        TNode { terminal: false, expanded: false, n: 0, wsum: [0.0; MAX_PLAYERS], edges: Vec::new(), v0: [0.0; MAX_PLAYERS] }
    }
}

/// The result of one search.
pub struct SearchResult {
    /// Root steps with their visit counts and mean value for the searcher.
    pub steps: Vec<(Step, u32, f32)>,
    /// Mean root value (searcher's entry).
    pub root_value: f32,
    /// Root priors, aligned with `steps` (after Dirichlet noise, if any).
    pub priors: Vec<f32>,
    /// The evaluator's value of the root for the searcher (v̂ of the mixed
    /// value approximation).
    pub prior_value: f32,
    /// The Gumbel root's chosen step (`gumbel=M`), else `None`.
    pub gumbel: Option<Step>,
    pub c_visit: f32,
    pub c_scale: f32,
    /// Root visits carried over from the previous tree (`reuse=1`); 0 if fresh.
    pub reused: u32,
}

/// Completed Q over the root's steps (Danihelka et al. 2022, eq. 33): a
/// visited step's mean value; an unvisited one gets the mixed value
/// `(v̂ + ΣN · Σ_{N>0} π q / Σ_{N>0} π) / (1 + ΣN)`.
pub fn completed_q(ns: &[u32], qs: &[f32], priors: &[f32], v_hat: f32) -> Vec<f32> {
    let sum_n: u32 = ns.iter().sum();
    let (mut pq, mut ps) = (0.0f32, 0.0f32);
    for i in 0..ns.len() {
        if ns[i] > 0 {
            pq += priors[i] * qs[i];
            ps += priors[i];
        }
    }
    let vmix = if sum_n > 0 && ps > 0.0 { (v_hat + sum_n as f32 * pq / ps) / (1.0 + sum_n as f32) } else { v_hat };
    (0..ns.len()).map(|i| if ns[i] > 0 { qs[i] } else { vmix }).collect()
}

/// σ(q) = (c_visit + max N) · c_scale · q, with q on the utility's [0, 1] scale.
pub fn sigma(q: f32, max_n: u32, c_visit: f32, c_scale: f32) -> f32 {
    (c_visit + max_n as f32) * c_scale * q
}

fn logit(p: f32) -> f32 {
    p.max(1e-30).ln()
}

/// Sequential halving's plan for `m` considered actions and a budget of `n`
/// simulations: one `(set size, visits in the phase)` per phase. Sizes go
/// m, ceil(m/2), ... down to 2 (P = ceil(log2 m) phases); phase k gives each
/// member max(1, floor(n / (P · size_k))) visits (round robin, best first),
/// and the last phase takes whatever budget remains, so the visits sum to
/// exactly `n` (phases are cut short when the one-visit minimum does not fit).
/// m ≤ 1: one phase, every visit to the single action.
pub fn halving_plan(m: usize, n: u32) -> Vec<(usize, u32)> {
    if m <= 1 {
        return vec![(1, n)];
    }
    let mut sizes = Vec::new();
    let mut k = m;
    while k > 1 {
        sizes.push(k);
        k = (k + 1) / 2;
    }
    let p = sizes.len() as u32;
    let mut left = n;
    let mut plan = Vec::with_capacity(sizes.len());
    for (i, &sz) in sizes.iter().enumerate() {
        let want = if i + 1 == sizes.len() { left } else { (n / (p * sz as u32)).max(1) * sz as u32 };
        let t = want.min(left);
        plan.push((sz, t));
        left -= t;
    }
    plan
}

/// The Gumbel root's state: g + logit per root edge, the current candidate
/// set (best first) and the position in the halving plan.
struct GumbelRoot {
    g_logit: Vec<f32>,
    cand: Vec<usize>,
    plan: Vec<(usize, u32)>,
    phase: usize,
    pos: u32,
}

/// MuZero's min-max bounds over the visited children's means; `None` with
/// fewer than two distinct values (then the raw means are used, as MuZero's
/// `MinMaxStats.normalize` does).
pub fn qnorm_bounds(qs: impl Iterator<Item = f32>) -> Option<(f32, f32)> {
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    for q in qs {
        lo = lo.min(q);
        hi = hi.max(q);
    }
    (hi - lo > 1e-6).then_some((lo, hi))
}

/// A value mapped through `qnorm_bounds`, clamped to [0, 1].
pub fn qnorm_map(b: Option<(f32, f32)>, x: f32) -> f32 {
    match b {
        Some((lo, hi)) => ((x - lo) / (hi - lo)).clamp(0.0, 1.0),
        None => x,
    }
}

/// The q each child is selected with under `qnorm=1`: visited children
/// (`Some(mean)`) min-max normalised; unvisited ones the parent's fpu value
/// normalised the same way and clamped.
pub fn normalise_q(qs: &[Option<f32>], fpu: f32) -> Vec<f32> {
    let b = qnorm_bounds(qs.iter().flatten().copied());
    qs.iter().map(|q| qnorm_map(b, q.unwrap_or(fpu))).collect()
}

/// One observed event between two of a player's decisions (`reuse=1`): a
/// decision (the signature of the state it was taken in, and the step), or a
/// chance outcome (with its frame, to decide what the searcher observes).
#[derive(Clone, Copy, Debug)]
pub enum Event {
    Decision { sig: u64, step: Step },
    Chance { frame: Frame, outcome: Outcome },
}

/// A search tree kept between decisions (`reuse=1`).
pub struct Tree {
    nodes: Vec<TNode>,
    me: Seat,
}

/// The node signature of a decision state (for `Event::Decision`).
pub fn state_signature(s: &GameState) -> u64 {
    signature(s)
}

impl SearchResult {
    /// softmax(logit(prior) + σ(completed Q)) over the root's steps.
    pub fn improved_policy(&self) -> Vec<f32> {
        let ns: Vec<u32> = self.steps.iter().map(|x| x.1).collect();
        let qs: Vec<f32> = self.steps.iter().map(|x| x.2).collect();
        let cq = completed_q(&ns, &qs, &self.priors, self.prior_value);
        let max_n = ns.iter().copied().max().unwrap_or(0);
        let z: Vec<f32> =
            (0..ns.len()).map(|i| logit(self.priors[i]) + sigma(cq[i], max_n, self.c_visit, self.c_scale)).collect();
        let m = z.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let e: Vec<f32> = z.iter().map(|x| (x - m).exp()).collect();
        let t: f32 = e.iter().sum();
        e.iter().map(|x| x / t).collect()
    }

    /// The most visited step (ties: higher mean); with `gumbel=M`, the
    /// Gumbel root's choice.
    pub fn best(&self) -> Step {
        if let Some(g) = self.gumbel {
            return g;
        }
        self.steps.iter().max_by(|a, b| a.1.cmp(&b.1).then(a.2.partial_cmp(&b.2).unwrap())).unwrap().0
    }
    /// Sample a step with probability proportional to visits^(1/temp).
    pub fn sample<R: Rng>(&self, temp: f32, rng: &mut R) -> Step {
        if temp <= 0.0 {
            return self.best();
        }
        let ws: Vec<f64> = self.steps.iter().map(|s| (s.1 as f64).powf(1.0 / temp as f64)).collect();
        let total: f64 = ws.iter().sum();
        if total <= 0.0 {
            return self.best();
        }
        let mut x = rng.gen::<f64>() * total;
        for (i, w) in ws.iter().enumerate() {
            if x < *w {
                return self.steps[i].0;
            }
            x -= w;
        }
        self.steps.last().unwrap().0
    }
}

/// FNV-1a, for hashing frame discriminants into child keys.
struct Fnv(u64);
impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }
}

fn mix(h: u64, x: u64) -> u64 {
    let mut z = (h ^ x).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn outcome_key(o: Outcome) -> u64 {
    match o {
        Outcome::Card(c) => 1 << 40 | c.0 as u64,
        Outcome::Bonus(b) => 2 << 40 | b.0 as u64,
        Outcome::Dice(d) => 3 << 40 | d.iter().fold(0u64, |a, &k| a << 4 | k as u64),
        Outcome::Goal(t, b) => 4 << 40 | (t as u64) << 1 | b as u64,
        Outcome::Seat(s) => 5 << 40 | s.0 as u64,
        Outcome::Flag(b) => 6 << 40 | b as u64,
        Outcome::Nothing => 7 << 40,
        Outcome::Count(k) => 8 << 40 | k as u64,
        Outcome::Hum(i) => 9 << 40 | i as u64,
    }
}

/// Can the searcher `me` observe this chance outcome? Exhaustive (no `_`
/// arm) so a new chance frame or draw destination must decide here.
fn observable(f: &Frame, me: Seat) -> bool {
    match *f {
        Frame::DrawDeck { dest } => match dest {
            // Private draws: only the drawer sees the card.
            DrawDest::Hand(q) | DrawDest::Deal(q) | DrawDest::Aside(q) | DrawDest::Drawn(q) => q == me,
            // Face-down tuck from the deck: nobody sees it.
            DrawDest::Tuck { .. } => false,
            // Face up: tray refills, revealed hunts, the shared pool, Little Penguin.
            DrawDest::Tray(_)
            | DrawDest::Hunt { .. }
            | DrawDest::Pool
            | DrawDest::HuntX { .. }
            | DrawDest::Penguin { .. } => true,
            // Revealed: Eurasian Eagle-Owl's cards ([DECISION] A4) and the
            // cards other players must show for Little Egret (RULES-ASIA §AS-5.4).
            DrawDest::Owl { .. } | DrawDest::KeepIf { .. } => true,
            // Revealed to sort it by its food cost (RULES-AMERICAS §AM-6.3).
            DrawDest::CostSort { .. } => true,
            // Shown by a promo power (RULES-PROMOS §PR-2.3).
            DrawDest::Reveal { .. } => true,
        },
        // Hummingbird cards are always face up, and track sides are public
        // (RULES-AMERICAS §AM-2).
        Frame::DrawHum { .. } | Frame::PickTrack { .. } => true,
        Frame::DrawBonus { p, .. } => p == me,
        // Dice, goals, the first player, and a card taken from the face-up
        // discard pile (Australian Ibis: public, §OC-8.1).
        Frame::PickGoal { .. }
        | Frame::PickFirst
        | Frame::RollFeeder
        | Frame::RollOutside { .. }
        | Frame::RollDice { .. }
        | Frame::DrawDiscard { .. }
        | Frame::RevealTop
        | Frame::DiscardToPool
        | Frame::BonusDiscardDraw { .. } => true,
        // Not chance frames (only reached if the caller misuses this).
        Frame::SetupDiscardBird { .. }
        | Frame::SetupDiscardFood { .. }
        | Frame::SetupKeepBonus { .. }
        | Frame::SetupDone
        | Frame::TurnStart
        | Frame::ChooseAction
        | Frame::PlayPick { .. }
        | Frame::PlayHabitat { .. }
        | Frame::PlayEggs { .. }
        | Frame::PlayCards { .. }
        | Frame::PlayFood { .. }
        | Frame::PlaceBird { .. }
        | Frame::PlaceOnTop { .. }
        | Frame::TakeDice { .. }
        | Frame::FoodBonus { .. }
        | Frame::LayEggs { .. }
        | Frame::EggBonus { .. }
        | Frame::DrawCards { .. }
        | Frame::CardBonus { .. }
        | Frame::MatReset { .. }
        | Frame::EggBonus2 { .. }
        | Frame::ActivateRow { .. }
        | Frame::OfferBrown { .. }
        | Frame::PinkAfterAction { .. }
        | Frame::PinkAfterPlay { .. }
        | Frame::AsideKeep { .. }
        | Frame::EndTurnDiscard { .. }
        | Frame::EndTurn
        | Frame::RoundEnd
        | Frame::TealPick { .. }
        | Frame::RoundEndScore
        | Frame::YellowPick { .. }
        | Frame::GameOver
        | Frame::PlaceReplace { .. }
        | Frame::PlayIgnore { .. }
        | Frame::Hum(_)
        | Frame::Power(_) => true,
    }
}

/// Identity of the node a state is at: mover and frame kind.
fn signature(s: &GameState) -> u64 {
    let mut h = Fnv(0xcbf29ce484222325);
    match engine::node(s) {
        Node::Terminal => return 0xFFFF,
        Node::Chance => unreachable!("signature at a chance node"),
        Node::Decision(m) => m.0.hash(&mut h),
    }
    if let Some(f) = s.stack.top() {
        std::mem::discriminant(f).hash(&mut h);
        if let Frame::Power(pf) = f {
            std::mem::discriminant(pf).hash(&mut h);
        }
        if let Frame::Hum(hf) = f {
            std::mem::discriminant(hf).hash(&mut h);
        }
    }
    h.finish()
}

fn sample_gamma<R: Rng>(alpha: f64, rng: &mut R) -> f64 {
    // Marsaglia-Tsang, with the alpha < 1 boost.
    if alpha < 1.0 {
        let u: f64 = rng.gen::<f64>().max(1e-300);
        return sample_gamma(alpha + 1.0, rng) * u.powf(1.0 / alpha);
    }
    let d = alpha - 1.0 / 3.0;
    let c = 1.0 / (9.0 * d).sqrt();
    loop {
        // Standard normal by Box-Muller.
        let u1: f64 = rng.gen::<f64>().max(1e-300);
        let u2: f64 = rng.gen();
        let x = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
        let v = (1.0 + c * x).powi(3);
        if v <= 0.0 {
            continue;
        }
        let u: f64 = rng.gen();
        if u.ln() < 0.5 * x * x + d - d * v + d * v.ln() {
            return d * v;
        }
    }
}

pub struct Search<'a, E: Evaluator, R: Rng> {
    pub cfg: SearchConfig,
    pub eval: &'a mut E,
    pub rng: &'a mut R,
    nodes: Vec<TNode>,
    priors: Vec<f32>,
    /// The searcher's seat (set by `run_from`; `plan=K` tilts its moves only).
    me: Seat,
}

impl<'a, E: Evaluator, R: Rng> Search<'a, E, R> {
    pub fn new(cfg: SearchConfig, eval: &'a mut E, rng: &'a mut R) -> Self {
        Search { cfg, eval, rng, nodes: Vec::new(), priors: Vec::new(), me: Seat(0) }
    }

    fn new_node(&mut self) -> u32 {
        self.nodes.push(TNode::empty());
        (self.nodes.len() - 1) as u32
    }

    /// Expand `ni` at state `s` (a decision for `mover`); returns its value.
    fn expand(&mut self, ni: u32, s: &GameState, mover: Seat, legal: &[Step]) -> Values {
        let v = self.eval.evaluate(s, mover, legal, &mut self.priors);
        // A fixed plan (`plan=K`, the searcher's moves) or the mover's committed
        // plan in the state (plan-conditioned self-play; determinization keeps
        // only the searcher's own).
        let k = if mover == self.me && self.cfg.plan > 0 { self.cfg.plan } else { s.plan[mover.idx()] };
        if let Some(p) = crate::plan::plan(k) {
            if s.plan[mover.idx()] > 0 {
                // Anchored tilt: tilt the plan-free prior, not the net's
                // plan-conditioned one (which learned last generation's tilt),
                // so plan behaviour does not compound across generations. The
                // value stays the plan-conditioned one.
                let mut t = *s;
                t.plan[mover.idx()] = 0;
                let mut pri = std::mem::take(&mut self.priors);
                let _ = self.eval.evaluate(&t, mover, legal, &mut pri);
                self.priors = pri;
            }
            crate::plan::tilt(p, self.cfg.plan_k, s, legal, &mut self.priors[..legal.len()]);
        }
        let node = &mut self.nodes[ni as usize];
        node.expanded = true;
        node.v0 = v;
        node.edges = legal
            .iter()
            .zip(self.priors.iter())
            .map(|(&step, &p)| Edge { step, prior: p, n: 0, w: [0.0; MAX_PLAYERS], kids: SmallVec::new() })
            .collect();
        v
    }

    fn select(&self, ni: u32, mover: Seat, legal: &[Step]) -> usize {
        let node = &self.nodes[ni as usize];
        let m = mover.idx();
        let parent_q = if node.n > 0 { node.wsum[m] / node.n as f32 } else { 0.0 };
        let fpu = (parent_q - self.cfg.fpu).max(0.0);
        let total: u32 = node.edges.iter().filter(|e| legal.contains(&e.step)).map(|e| e.n).sum();
        let sq = ((total + 1) as f32).sqrt();
        assert!(!legal.is_empty(), "search: no legal step at a decision");
        let mut best = usize::MAX;
        let mut best_score = f32::NEG_INFINITY;
        // qnorm=1: min-max bounds over the visited legal children's means.
        let bounds = if self.cfg.qnorm {
            qnorm_bounds(node.edges.iter().filter(|e| e.n > 0 && legal.contains(&e.step)).map(|e| e.w[m] / e.n as f32))
        } else {
            None
        };
        for (i, e) in node.edges.iter().enumerate() {
            if !legal.contains(&e.step) {
                continue;
            }
            let q = if e.n > 0 { e.w[m] / e.n as f32 } else { fpu };
            let q = if self.cfg.qnorm { qnorm_map(bounds, q) } else { q };
            let u = self.cfg.c_puct * e.prior * sq / (1.0 + e.n as f32);
            if q + u > best_score {
                best_score = q + u;
                best = i;
            }
        }
        best
    }

    /// Run the search from `root`, a decision for `me`.
    pub fn run(&mut self, root: &GameState) -> SearchResult {
        self.run_from(root, None)
    }

    /// Move the tree out (for `run_from` at the searcher's next decision).
    pub fn take_tree(&mut self, me: Seat) -> Tree {
        Tree { nodes: std::mem::take(&mut self.nodes), me }
    }

    /// Largest prior mass (sum of edge priors) over the expanded nodes; a
    /// diagnostic for F6.
    pub fn max_prior_mass(&self) -> f32 {
        self.nodes.iter().filter(|n| n.expanded).map(|n| n.edges.iter().map(|e| e.prior).sum::<f32>()).fold(0.0, f32::max)
    }

    /// Walk `prev` along the events since its root (`log`: the searcher's
    /// own step there first, then every chance outcome and decision up to
    /// `root`), keying children exactly as a simulation does (step, the
    /// outcomes `me` observes, the next state's signature). On an exact
    /// match to an expanded node whose steps are `root_legal`, that subtree
    /// becomes the tree (root edges in `root_legal` order); else `false`.
    fn adopt(&mut self, prev: Tree, log: &[Event], root: &GameState, me: Seat, root_legal: &[Step]) -> bool {
        let mut src = prev.nodes;
        if prev.me != me || src.is_empty() || log.is_empty() {
            return false;
        }
        let mut ni = 0usize;
        let mut i = 0;
        while i < log.len() {
            let Event::Decision { step, .. } = log[i] else { return false };
            let node = &src[ni];
            if !node.expanded || node.terminal {
                return false;
            }
            let Some(ei) = node.edges.iter().position(|e| e.step == step) else { return false };
            let mut key = mix(0, step.index() as u64);
            i += 1;
            while let Some(Event::Chance { frame, outcome }) = log.get(i) {
                if observable(frame, me) {
                    key = mix(key, outcome_key(*outcome));
                }
                i += 1;
            }
            let sig = match log.get(i) {
                Some(Event::Decision { sig, .. }) => *sig,
                _ => signature(root),
            };
            key = mix(key, sig);
            match node.edges[ei].kids.iter().find(|k| k.0 == key) {
                Some(k) => ni = k.1 as usize,
                None => return false,
            }
        }
        let node = &src[ni];
        if !node.expanded
            || node.terminal
            || node.n == 0
            || node.edges.len() != root_legal.len()
            || !root_legal.iter().all(|st| node.edges.iter().any(|e| e.step == *st))
        {
            return false;
        }
        // Copy the subtree out breadth first, renumbering from 0.
        let mut order = vec![ni];
        let mut map = std::collections::HashMap::new();
        map.insert(ni as u32, 0u32);
        let mut j = 0;
        while j < order.len() {
            for e in &src[order[j]].edges {
                for &(_, c) in &e.kids {
                    map.insert(c, order.len() as u32);
                    order.push(c as usize);
                }
            }
            j += 1;
        }
        self.nodes.clear();
        for &o in &order {
            let mut n = std::mem::replace(&mut src[o], TNode::empty());
            for e in n.edges.iter_mut() {
                for k in e.kids.iter_mut() {
                    k.1 = map[&k.1];
                }
            }
            self.nodes.push(n);
        }
        self.nodes[0].edges.sort_by_key(|e| root_legal.iter().position(|s| *s == e.step));
        true
    }

    /// `run`, optionally continuing `prev` (`reuse=1`; see `adopt`). With a
    /// reused root no root evaluation is made and `sims` simulations are
    /// added (a fresh search spends one of its `sims` on the root); with no
    /// match this is exactly `run`.
    pub fn run_from(&mut self, root: &GameState, prev: Option<(Tree, &[Event])>) -> SearchResult {
        let me = match engine::node(root) {
            Node::Decision(m) => m,
            n => panic!("search from a non-decision node {n:?}"),
        };
        let root_legal = engine::legal_steps(root);
        self.me = me;
        let reused = match prev {
            Some((t, log)) => self.adopt(t, log, root, me, &root_legal),
            None => false,
        };
        let n_sims;
        let carried;
        if reused {
            carried = self.nodes[0].n;
            n_sims = self.cfg.sims.max(1);
        } else {
            carried = 0;
            n_sims = self.cfg.sims.max(1) - 1;
            self.nodes.clear();
            let r = self.new_node();
            let det = self.det(root, me);
            let v = self.expand(r, &det, me, &root_legal);
            let node = &mut self.nodes[0];
            node.n = 1;
            node.wsum = v;
        }
        let gumbel_on = self.cfg.gumbel_m > 0;
        if self.cfg.root_noise && !gumbel_on && root_legal.len() > 1 {
            let k = root_legal.len();
            let mut g: Vec<f64> = (0..k).map(|_| sample_gamma(self.cfg.dirichlet_alpha as f64, self.rng)).collect();
            let sum: f64 = g.iter().sum::<f64>().max(1e-12);
            for x in g.iter_mut() {
                *x /= sum;
            }
            let eps = self.cfg.dirichlet_eps;
            for (e, &x) in self.nodes[0].edges.iter_mut().zip(g.iter()) {
                e.prior = (1.0 - eps) * e.prior + eps * x as f32;
            }
        }
        // gumbel=M: g(a) ~ Gumbel(0, 1) per root step replaces the Dirichlet
        // noise; the top M by g + logit(prior) enter sequential halving.
        let mut gumbel = if gumbel_on {
            let g_logit: Vec<f32> = self.nodes[0]
                .edges
                .iter()
                .map(|e| {
                    let u: f64 = self.rng.gen::<f64>().clamp(1e-12, 1.0 - 1e-12);
                    -(-u.ln()).ln() as f32 * self.cfg.gumbel_noise + logit(e.prior)
                })
                .collect();
            let mut cand: Vec<usize> = (0..g_logit.len()).collect();
            cand.sort_by(|&a, &b| g_logit[b].partial_cmp(&g_logit[a]).unwrap().then(a.cmp(&b)));
            let m = (self.cfg.gumbel_m as usize).min(cand.len());
            cand.truncate(m);
            let plan = halving_plan(m, n_sims);
            Some(GumbelRoot { g_logit, cand, plan, phase: 0, pos: 0 })
        } else {
            None
        };

        let mut path: Vec<(u32, usize)> = Vec::with_capacity(64);
        for _ in 0..n_sims {
            let mut s = self.det(root, me);
            let mut ni = 0u32;
            path.clear();
            let value: Values;
            // The Gumbel root's step for this simulation, by the plan.
            let mut forced_root = None;
            if let Some(gr) = gumbel.as_mut() {
                while gr.phase < gr.plan.len() && gr.pos >= gr.plan[gr.phase].1 {
                    gr.phase += 1;
                    gr.pos = 0;
                    if gr.phase < gr.plan.len() {
                        let keep = gr.plan[gr.phase].0;
                        self.gumbel_rank(gr, me);
                        gr.cand.truncate(keep);
                    }
                }
                if gr.phase < gr.plan.len() {
                    forced_root = Some(gr.cand[gr.pos as usize % gr.cand.len()]);
                    gr.pos += 1;
                }
            }
            loop {
                let node = &self.nodes[ni as usize];
                if node.terminal {
                    value = self.eval_terminal(&s);
                    break;
                }
                let mover = match engine::node(&s) {
                    Node::Decision(m) => m,
                    Node::Terminal => {
                        self.nodes[ni as usize].terminal = true;
                        value = self.eval_terminal(&s);
                        break;
                    }
                    Node::Chance => unreachable!(),
                };
                let legal = engine::legal_steps(&s);
                if !self.nodes[ni as usize].expanded {
                    value = self.expand(ni, &s, mover, &legal);
                    break;
                }
                // Steps legal here but not seen when the node was expanded
                // (another determinization): uniform prior.
                if ni != 0 {
                    let k = legal.len() as f32;
                    let node = &mut self.nodes[ni as usize];
                    let before = node.edges.len();
                    for &st in &legal {
                        if !node.edges.iter().any(|e| e.step == st) {
                            node.edges.push(Edge { step: st, prior: 1.0 / k, n: 0, w: [0.0; MAX_PLAYERS], kids: SmallVec::new() });
                        }
                    }
                    // f6=1: rescale every prior of the node so the mass is
                    // 1 again (old priors and the new 1/k shrink together).
                    if self.cfg.f6 && node.edges.len() > before {
                        let total: f32 = node.edges.iter().map(|e| e.prior).sum();
                        if total > 0.0 {
                            for e in node.edges.iter_mut() {
                                e.prior /= total;
                            }
                        }
                    }
                }
                let ei = match forced_root {
                    Some(r) if ni == 0 => r,
                    _ if ni == 0 && self.cfg.forced_k > 0.0 && self.cfg.root_noise => {
                        self.forced_root_child(&legal).unwrap_or_else(|| self.select(ni, mover, &legal))
                    }
                    _ => self.select(ni, mover, &legal),
                };
                path.push((ni, ei));
                let step = self.nodes[ni as usize].edges[ei].step;
                engine::apply_step(&mut s, step);
                let mut key = mix(0, step.index() as u64);
                while engine::node(&s) == Node::Chance {
                    let f = *s.stack.top().unwrap();
                    let o = engine::sample_chance(&s, self.rng);
                    if observable(&f, me) {
                        key = mix(key, outcome_key(o));
                    }
                    engine::apply_chance(&mut s, o);
                }
                key = mix(key, signature(&s));
                let found = self.nodes[ni as usize].edges[ei].kids.iter().find(|k| k.0 == key).map(|k| k.1);
                ni = match found {
                    Some(c) => c,
                    None => {
                        let c = self.new_node();
                        self.nodes[ni as usize].edges[ei].kids.push((key, c));
                        c
                    }
                };
            }
            // Backup.
            {
                let leaf = &mut self.nodes[ni as usize];
                leaf.n += 1;
                for p in 0..MAX_PLAYERS {
                    leaf.wsum[p] += value[p];
                }
            }
            for &(pn, ei) in path.iter() {
                let node = &mut self.nodes[pn as usize];
                node.n += 1;
                for p in 0..MAX_PLAYERS {
                    node.wsum[p] += value[p];
                }
                let e = &mut node.edges[ei];
                e.n += 1;
                for p in 0..MAX_PLAYERS {
                    e.w[p] += value[p];
                }
            }
        }

        // The Gumbel choice: the best of the last candidate set by
        // g + logit + σ(completed Q).
        let gumbel_step = gumbel.as_mut().map(|gr| {
            self.gumbel_rank(gr, me);
            self.nodes[0].edges[gr.cand[0]].step
        });
        let root_node = &self.nodes[0];
        let m = me.idx();
        let visits = if self.cfg.forced_k > 0.0 && self.cfg.root_noise {
            self.pruned_root_visits(me)
        } else {
            root_node.edges.iter().map(|e| e.n).collect()
        };
        SearchResult {
            steps: root_node
                .edges
                .iter()
                .zip(visits.iter())
                .map(|(e, &n)| (e.step, n, if e.n > 0 { e.w[m] / e.n as f32 } else { 0.0 }))
                .collect(),
            root_value: root_node.wsum[m] / root_node.n.max(1) as f32,
            priors: root_node.edges.iter().map(|e| e.prior).collect(),
            prior_value: root_node.v0[m],
            gumbel: gumbel_step,
            c_visit: self.cfg.c_visit,
            c_scale: self.cfg.c_scale,
            reused: carried,
        }
    }

    /// forced=K: the legal root child furthest below its forced-visit quota
    /// sqrt(K · prior · N), if any is below it.
    fn forced_root_child(&self, legal: &[Step]) -> Option<usize> {
        let edges = &self.nodes[0].edges;
        let total: u32 = edges.iter().filter(|e| legal.contains(&e.step)).map(|e| e.n).sum();
        let mut best = None;
        let mut gap = 0.0f32;
        for (i, e) in edges.iter().enumerate() {
            if !legal.contains(&e.step) {
                continue;
            }
            let quota = (self.cfg.forced_k * e.prior * total as f32).sqrt();
            let d = quota - e.n as f32;
            if d > gap {
                gap = d;
                best = Some(i);
            }
        }
        best
    }

    /// forced=K: root visits with forced playouts taken back (KataGo policy
    /// target pruning). The most visited child keeps its visits; another
    /// gives back up to its quota while its PUCT score stays below the best's.
    fn pruned_root_visits(&self, me: Seat) -> Vec<u32> {
        let m = me.idx();
        let edges = &self.nodes[0].edges;
        let total: u32 = edges.iter().map(|e| e.n).sum();
        let sq = ((total + 1) as f32).sqrt();
        let c = self.cfg.c_puct;
        let Some(bi) = (0..edges.len()).max_by_key(|&i| edges[i].n) else { return Vec::new() };
        let q = |e: &Edge| if e.n > 0 { e.w[m] / e.n as f32 } else { 0.0 };
        let bs = q(&edges[bi]) + c * edges[bi].prior * sq / (1.0 + edges[bi].n as f32);
        edges
            .iter()
            .enumerate()
            .map(|(i, e)| {
                if i == bi || e.n == 0 {
                    return e.n;
                }
                let quota = (self.cfg.forced_k * e.prior * total as f32).sqrt().floor() as u32;
                let mut n = e.n;
                while n > 0 && e.n - n < quota && q(e) + c * e.prior * sq / (1.0 + (n - 1) as f32) < bs {
                    n -= 1;
                }
                if n <= 1 { 0 } else { n }
            })
            .collect()
    }

    /// Sort the Gumbel candidates best first by g + logit + σ(completed Q).
    fn gumbel_rank(&self, gr: &mut GumbelRoot, me: Seat) {
        let m = me.idx();
        let edges = &self.nodes[0].edges;
        let ns: Vec<u32> = edges.iter().map(|e| e.n).collect();
        let qs: Vec<f32> = edges.iter().map(|e| if e.n > 0 { e.w[m] / e.n as f32 } else { 0.0 }).collect();
        let ps: Vec<f32> = edges.iter().map(|e| e.prior).collect();
        let cq = completed_q(&ns, &qs, &ps, self.nodes[0].v0[m]);
        let max_n = ns.iter().copied().max().unwrap_or(0);
        let score = |i: usize| gr.g_logit[i] + sigma(cq[i], max_n, self.cfg.c_visit, self.cfg.c_scale);
        let mut cand = std::mem::take(&mut gr.cand);
        cand.sort_by(|&a, &b| score(b).partial_cmp(&score(a)).unwrap().then(a.cmp(&b)));
        gr.cand = cand;
    }

    fn det(&mut self, root: &GameState, me: Seat) -> GameState {
        if self.cfg.fastdet {
            crate::determinize::determinize_fast(root, me, self.rng)
        } else {
            determinize(root, me, self.rng)
        }
    }

    fn eval_terminal(&mut self, s: &GameState) -> Values {
        self.cfg.util.terminal(s)
    }

    pub fn tree_size(&self) -> usize {
        self.nodes.len()
    }
}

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

/// Play to the end with `policy` at every decision.
pub fn playout<R: Rng>(s: &mut GameState, rng: &mut R, policy: Playout) {
    let (eps, v2) = match policy {
        Playout::Random => return random_playout(s, rng),
        Playout::Greedy(e) => (e, 1u8),
        Playout::Greedy2(e) => (e, 2u8),
        Playout::Greedy3(e) => (e, 3u8),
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
}

impl NetEval {
    pub fn new(net: Arc<Net>) -> NetEval {
        use rand::SeedableRng;
        NetEval { net, scratch: Scratch::default(), mix: 0.0, rng: rand::rngs::SmallRng::seed_from_u64(0), util: Utility::default(), policy: Playout::Random }
    }
}

impl Evaluator for NetEval {
    fn evaluate(&mut self, s: &GameState, mover: Seat, legal: &[Step], priors: &mut Vec<f32>) -> Values {
        let e = self.net.evaluate(s, mover, legal, &mut self.scratch);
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
}

impl Default for SearchConfig {
    fn default() -> Self {
        SearchConfig { sims: 200, c_puct: 1.0, fpu: 0.05, dirichlet_alpha: 0.5, dirichlet_eps: 0.25, root_noise: false, util: Utility::default() }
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
}

/// The result of one search.
pub struct SearchResult {
    /// Root steps with their visit counts and mean value for the searcher.
    pub steps: Vec<(Step, u32, f32)>,
    /// Mean root value (searcher's entry).
    pub root_value: f32,
}

impl SearchResult {
    pub fn best(&self) -> Step {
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
}

impl<'a, E: Evaluator, R: Rng> Search<'a, E, R> {
    pub fn new(cfg: SearchConfig, eval: &'a mut E, rng: &'a mut R) -> Self {
        Search { cfg, eval, rng, nodes: Vec::new(), priors: Vec::new() }
    }

    fn new_node(&mut self) -> u32 {
        self.nodes.push(TNode { terminal: false, expanded: false, n: 0, wsum: [0.0; MAX_PLAYERS], edges: Vec::new() });
        (self.nodes.len() - 1) as u32
    }

    /// Expand `ni` at state `s` (a decision for `mover`); returns its value.
    fn expand(&mut self, ni: u32, s: &GameState, mover: Seat, legal: &[Step]) -> Values {
        let v = self.eval.evaluate(s, mover, legal, &mut self.priors);
        let node = &mut self.nodes[ni as usize];
        node.expanded = true;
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
        for (i, e) in node.edges.iter().enumerate() {
            if !legal.contains(&e.step) {
                continue;
            }
            let q = if e.n > 0 { e.w[m] / e.n as f32 } else { fpu };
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
        let me = match engine::node(root) {
            Node::Decision(m) => m,
            n => panic!("search from a non-decision node {n:?}"),
        };
        self.nodes.clear();
        let root_legal = engine::legal_steps(root);
        let r = self.new_node();
        let det = determinize(root, me, self.rng);
        let v = self.expand(r, &det, me, &root_legal);
        {
            let node = &mut self.nodes[0];
            node.n = 1;
            node.wsum = v;
        }
        if self.cfg.root_noise && root_legal.len() > 1 {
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

        let mut path: Vec<(u32, usize)> = Vec::with_capacity(64);
        for _ in 1..self.cfg.sims.max(1) {
            let mut s = determinize(root, me, self.rng);
            let mut ni = 0u32;
            path.clear();
            let value: Values;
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
                    for &st in &legal {
                        if !node.edges.iter().any(|e| e.step == st) {
                            node.edges.push(Edge { step: st, prior: 1.0 / k, n: 0, w: [0.0; MAX_PLAYERS], kids: SmallVec::new() });
                        }
                    }
                }
                let ei = self.select(ni, mover, &legal);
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

        let root_node = &self.nodes[0];
        let m = me.idx();
        SearchResult {
            steps: root_node
                .edges
                .iter()
                .map(|e| (e.step, e.n, if e.n > 0 { e.w[m] / e.n as f32 } else { 0.0 }))
                .collect(),
            root_value: root_node.wsum[m] / root_node.n.max(1) as f32,
        }
    }

    fn eval_terminal(&mut self, s: &GameState) -> Values {
        self.cfg.util.terminal(s)
    }

    pub fn tree_size(&self) -> usize {
        self.nodes.len()
    }
}

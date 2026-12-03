//! Pluggable agents for the GUI (and anything else that wants one).
//!
//! An agent is asked one thing: given the state and the legal steps of a
//! decision that belongs to `seat`, which step? To add one (an MCTS agent,
//! say), implement [`Agent`] and add a line to [`make`]; the GUI's seat
//! dropdowns list [`SPECS`].
//!
//! Honesty contract: `choose` receives the *true* state, because
//! `determinize::determinize` needs it to keep every count right. An honest
//! agent looks at hidden information only through
//! `determinize::determinize(s, seat, rng)` (or `determinize::view`).

use crate::determinize;
use crate::engine::{self, Node};
use crate::frame::Step;
use crate::ids::Seat;
use crate::score;
use crate::state::GameState;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};

pub trait Agent: Send {
    /// A short name for the GUI and the log.
    fn name(&self) -> String;
    /// An index into `legal` (never empty) for the decision of `seat` at `s`.
    fn choose(&mut self, s: &GameState, seat: Seat, legal: &[Step]) -> usize;
    /// The search behind the last `choose`, for agents that search (taken:
    /// a second call returns None).
    fn take_search(&mut self) -> Option<crate::mcts::SearchResult> {
        None
    }
}

/// Agent specs the GUI offers, with a one-line description. "human" is a
/// person at the page, not an agent. Trained nets found at start-up are
/// added by [`offered`].
pub const SPECS: [(&str, &str); 7] = [
    ("human", "you, clicking"),
    ("random", "uniformly random legal step"),
    ("flatmc:8", "flat Monte Carlo: 8 determinized random playouts per step"),
    ("flatmc:32", "flat Monte Carlo: 32 determinized random playouts per step"),
    ("greedy3", "the greedy3 heuristic (food-aware, no stalls)"),
    ("mcts:200:rollout,fastdet=1", "search, 200 simulations, random playouts (the benchmark agent)"),
    ("mcts:200:rollout,greedy3=0,fastdet=1", "search, 200 simulations, greedy3 playouts"),
];

/// Trained nets the GUI offers: (label, path to .safetensors).
static NETS: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();

/// Register the nets found at start-up (once).
pub fn set_nets(nets: Vec<(String, String)>) {
    let _ = NETS.set(nets);
}

/// Every spec the page lists: (spec, short label, description). Per net: a
/// search agent and the raw policy.
pub fn offered() -> Vec<(String, String, String)> {
    let mut v: Vec<(String, String, String)> = SPECS.iter().map(|&(k, d)| (k.to_string(), k.to_string(), d.to_string())).collect();
    for (label, path) in NETS.get().map(|v| v.as_slice()).unwrap_or(&[]) {
        v.push((
            format!("mcts:200:{path},mix=0.5,blas=1,fastdet=1"),
            format!("net search · {label}"),
            format!("search, 200 simulations, guided by the net {path} (value mixed 50/50 with a random playout)"),
        ));
        v.push((format!("policy:{path},blas=1"), format!("net policy · {label}"), format!("the net's raw policy, no search ({path})")));
    }
    v
}

/// A short name for a spec: its label when the page offers it, else the spec.
pub fn label_of(spec: &str) -> String {
    offered().into_iter().find(|(k, _, _)| k == spec).map(|(_, l, _)| l).unwrap_or_else(|| spec.to_string())
}

/// `crate::agent` specs (search, nets, heuristics), parsed once per spec: a
/// net is read from disk only the first time.
pub fn parse_spec(spec: &str) -> Result<crate::agent::AgentSpec, String> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static CACHE: std::sync::OnceLock<Mutex<HashMap<String, crate::agent::AgentSpec>>> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(a) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(spec) {
        return Ok(a.clone());
    }
    let a = crate::agent::AgentSpec::parse(spec, crate::mcts::Utility::default())?;
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(spec.to_string(), a.clone());
    Ok(a)
}

fn is_engine_spec(spec: &str) -> bool {
    spec.starts_with("mcts:") || spec.starts_with("policy:") || spec.starts_with("greedy")
}

/// Any `crate::agent` spec (MCTS with rollouts or a net, a net's raw policy,
/// the greedy heuristics) as a GUI agent. Search determinizes from the
/// mover's view; the net encodes only what the mover can see.
pub struct SpecAgent {
    player: crate::agent::Player,
    name: String,
    last: Option<crate::mcts::SearchResult>,
}

impl Agent for SpecAgent {
    fn name(&self) -> String {
        self.name.clone()
    }
    fn choose(&mut self, s: &GameState, _seat: Seat, legal: &[Step]) -> usize {
        self.last = None;
        if legal.len() == 1 {
            return 0;
        }
        use crate::agent::Kind;
        // Search agents: the same search `Player::act` runs (greedy, no root
        // noise), kept so the GUI can show it. Others: `act` unchanged.
        if matches!(self.player.spec.kind, Kind::MctsRollout | Kind::MctsUniform | Kind::MctsNet(_)) {
            let sims = self.player.default_sims();
            if let Some(r) = self.player.search(s, sims, false) {
                let st = r.best();
                self.last = Some(r);
                return legal.iter().position(|&x| x == st).unwrap_or(0);
            }
        }
        let st = self.player.act(s);
        legal.iter().position(|&x| x == st).unwrap_or(0)
    }
    fn take_search(&mut self) -> Option<crate::mcts::SearchResult> {
        self.last.take()
    }
}

/// Build the agent named by `spec`. `Ok(None)` is a human seat.
pub fn make(spec: &str, seed: u64) -> Result<Option<Box<dyn Agent>>, String> {
    let spec = spec.trim();
    if is_engine_spec(spec) {
        let a = parse_spec(spec)?;
        return Ok(Some(Box::new(SpecAgent { player: a.player(seed), name: label_of(spec), last: None })));
    }
    let (kind, arg) = match spec.split_once(':') {
        Some((k, a)) => (k, Some(a)),
        None => (spec, None),
    };
    let num = |d: usize| -> Result<usize, String> {
        arg.map_or(Ok(d), |a| a.parse().map_err(|_| format!("bad number in agent spec {spec:?}")))
    };
    Ok(match kind {
        "" | "human" | "you" => None,
        "random" => Some(Box::new(RandomAgent::new(seed))),
        "flatmc" => Some(Box::new(FlatMc::new(num(16)?.max(1), seed))),
        _ => return Err(format!("unknown agent {spec:?} (try: human, random, flatmc:N, greedy3, mcts:SIMS:rollout, mcts:SIMS:NET.safetensors, policy:NET.safetensors)")),
    })
}

/// Uniformly random legal step.
pub struct RandomAgent {
    rng: SmallRng,
}

impl RandomAgent {
    pub fn new(seed: u64) -> RandomAgent {
        RandomAgent { rng: SmallRng::seed_from_u64(seed) }
    }
}

impl Agent for RandomAgent {
    fn name(&self) -> String {
        "random".into()
    }
    fn choose(&mut self, _s: &GameState, _seat: Seat, legal: &[Step]) -> usize {
        self.rng.gen_range(0..legal.len())
    }
}

/// Flat Monte Carlo: for each legal step, `playouts` random games from a fresh
/// determinization of what `seat` can see; pick the step with the best mean
/// margin (own score minus the best other score, plus a bonus for winning).
/// A baseline that beats random and shows the agent plumbing; not strong.
pub struct FlatMc {
    playouts: usize,
    rng: SmallRng,
}

impl FlatMc {
    pub fn new(playouts: usize, seed: u64) -> FlatMc {
        FlatMc { playouts, rng: SmallRng::seed_from_u64(seed ^ 0x9e37_79b9_7f4a_7c15) }
    }
}

/// Play `s` to the end with uniformly random steps and chance.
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
                let st = ls[rng.gen_range(0..ls.len())];
                engine::apply_step(s, st);
            }
        }
    }
}

impl Agent for FlatMc {
    fn name(&self) -> String {
        format!("flatmc:{}", self.playouts)
    }
    fn choose(&mut self, s: &GameState, seat: Seat, legal: &[Step]) -> usize {
        if legal.len() == 1 {
            return 0;
        }
        let mut best = (f64::NEG_INFINITY, 0);
        for (i, &step) in legal.iter().enumerate() {
            let mut total = 0.0;
            for _ in 0..self.playouts {
                let mut t = determinize::determinize(s, seat, &mut self.rng);
                // The mover's own options do not depend on hidden cards, but
                // be defensive: skip a determinization where this step is gone.
                if !engine::legal_steps(&t).contains(&step) {
                    t = *s;
                }
                engine::apply_step(&mut t, step);
                random_playout(&mut t, &mut self.rng);
                let sc = score::scores(&t);
                let me = sc[seat.idx()] as f64;
                let other = t.seats().filter(|&q| q != seat).map(|q| sc[q.idx()]).max().unwrap_or(0) as f64;
                total += me - other + 10.0 * score::win_share(&t)[seat.idx()] as f64;
            }
            let mean = total / self.playouts as f64;
            if mean > best.0 {
                best = (mean, i);
            }
        }
        best.1
    }
}

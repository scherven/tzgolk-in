//! "What would the model do here, and why?" for the GUI's advice panel.
//!
//! For the pending decision of `seat`, an advisor (any `crate::agent` spec:
//! a net with search, a net's raw policy, rollout search, a heuristic)
//! reports, per legal step (indices match `engine::legal_steps`, as the
//! page's step buttons do):
//! - `prior`: the net's first instinct (policy head), if there is a net;
//! - `visits`, `share`, `q`: how much of the search went to the step and the
//!   expected utility it found there (0.7 win share + 0.3 soft score share;
//!   an even game is 1/n), if the advisor searches;
//! - `after_value`, `after_score`: the net's prediction for this seat right
//!   after taking the step (utility, final points), averaged over
//!   determinizations and chance, if there is a net.
//! And for the position: the net's predicted utility and final score per
//! seat. Everything is computed from what `seat` can see: search and the
//! after-step predictions start from `determinize(state, seat)`.

use crate::agent::{AgentSpec, Kind};
use crate::determinize::determinize;
use crate::engine::{self, Node};
use crate::ids::*;
use crate::mcts::Utility;
use crate::nn::{Net, Scratch};
use crate::state::GameState;
use crate::ui::json::J;
use rand::rngs::SmallRng;
use rand::SeedableRng;
use std::sync::Arc;

/// Determinizations averaged for the net's position and after-step numbers.
const SAMPLES: usize = 8;
/// After-step predictions for at most this many steps (the most searched,
/// else the highest prior).
const AFTER_STEPS: usize = 12;

fn net_of(a: &AgentSpec) -> Option<Arc<Net>> {
    match &a.kind {
        Kind::MctsNet(n) | Kind::Policy(n) => Some(n.clone()),
        _ => None,
    }
}

/// Play chance (sampled) until a decision or the end.
fn settle_chance(t: &mut GameState, rng: &mut SmallRng) {
    while engine::node(t) == Node::Chance {
        let o = engine::sample_chance(t, rng);
        engine::apply_chance(t, o);
    }
}

/// The net's (utility, score) per seat at `t` (a decision or the end).
fn predict(net: &Net, t: &GameState, sc: &mut Scratch) -> ([f32; MAX_PLAYERS], [f32; MAX_PLAYERS]) {
    match engine::node(t) {
        Node::Decision(m) => {
            let ls = engine::legal_steps(t);
            let e = net.evaluate(t, m, &ls, sc);
            (e.value, e.score)
        }
        _ => {
            let u = Utility::default().terminal(t);
            let sc = crate::score::scores(t);
            let mut s = [0.0f32; MAX_PLAYERS];
            for p in 0..MAX_PLAYERS {
                s[p] = sc[p] as f32;
            }
            (u, s)
        }
    }
}

pub fn advise(s: &GameState, seat: Seat, a: &AgentSpec, label: &str, sims: u32, seed: u64) -> J {
    let legal = engine::legal_steps(s);
    let n = s.n() as usize;
    let k = legal.len();
    let mut rng = SmallRng::seed_from_u64(seed ^ 0xAD71_CE00);
    let net = net_of(a);
    let mut sc = Scratch::default();

    // The net on the position, averaged over what `seat` cannot see.
    let mut prior = vec![0.0f32; k];
    let mut value = [0.0f32; MAX_PLAYERS];
    let mut score = [0.0f32; MAX_PLAYERS];
    if let Some(net) = &net {
        for _ in 0..SAMPLES {
            let t = determinize(s, seat, &mut rng);
            let e = net.evaluate(&t, seat, &legal, &mut sc);
            for i in 0..k {
                prior[i] += e.priors[i] / SAMPLES as f32;
            }
            for p in 0..MAX_PLAYERS {
                value[p] += e.value[p] / SAMPLES as f32;
                score[p] += e.score[p] / SAMPLES as f32;
            }
        }
    }

    // The search (or the agent's own pick when it does not search).
    let mut player = a.player(seed);
    let res = if k > 1 { player.search(s, sims.max(1), false) } else { None };
    let mut visits = vec![0u32; k];
    let mut q = vec![None; k];
    if let Some(r) = &res {
        for &(st, v, qq) in &r.steps {
            if let Some(i) = legal.iter().position(|&x| x == st) {
                visits[i] = v;
                q[i] = if v > 0 { Some(qq) } else { None };
            }
        }
    }
    let total: u32 = visits.iter().sum();
    let best: usize = match &res {
        Some(r) => legal.iter().position(|&x| x == r.best()).unwrap_or(0),
        None if k > 1 => {
            let st = player.act(s);
            legal.iter().position(|&x| x == st).unwrap_or(0)
        }
        None => 0,
    };
    let how = if res.is_some() {
        "search"
    } else if matches!(a.kind, Kind::Policy(_)) {
        "policy"
    } else {
        "heuristic"
    };

    // After-step predictions for the steps that matter most.
    let mut order: Vec<usize> = (0..k).collect();
    order.sort_by(|&x, &y| visits[y].cmp(&visits[x]).then(prior[y].partial_cmp(&prior[x]).unwrap()).then(x.cmp(&y)));
    let mut after: Vec<Option<(f32, f32)>> = vec![None; k];
    if let Some(net) = &net {
        for &i in order.iter().take(AFTER_STEPS) {
            let (mut av, mut asc) = (0.0f32, 0.0f32);
            for _ in 0..SAMPLES {
                let mut t = determinize(s, seat, &mut rng);
                engine::apply_step(&mut t, legal[i]);
                settle_chance(&mut t, &mut rng);
                let (v, sco) = predict(net, &t, &mut sc);
                av += v[seat.idx()] / SAMPLES as f32;
                asc += sco[seat.idx()] / SAMPLES as f32;
            }
            after[i] = Some((av, asc));
        }
    }

    let steps: Vec<J> = (0..k)
        .map(|i| {
            let mut o = J::obj().set("i", i).set("visits", visits[i]);
            if total > 0 {
                o.push("share", visits[i] as f64 / total as f64);
            }
            if let Some(qq) = q[i] {
                o.push("q", qq as f64);
            }
            if net.is_some() {
                o.push("prior", prior[i] as f64);
            }
            if let Some((v, sco)) = after[i] {
                o.push("after_value", v as f64);
                o.push("after_score", sco as f64);
            }
            o
        })
        .collect();
    let mut out = J::obj()
        .set("seat", seat.0)
        .set("advisor", label)
        .set("how", how)
        .set("sims", if res.is_some() { total } else { 0 })
        .set("best", best)
        .set("even", 1.0 / n as f64)
        .set("steps", steps);
    if net.is_some() {
        out.push("value", (0..n).map(|p| J::from(value[p] as f64)).collect::<Vec<J>>());
        out.push("score", (0..n).map(|p| J::from(score[p] as f64)).collect::<Vec<J>>());
    }
    if let Some(r) = &res {
        out.push("root_value", r.root_value as f64);
    }
    out
}

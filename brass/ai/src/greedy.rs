//! A one-ply greedy bot: the fixed evaluation anchor (never a teacher).
//!
//! For each legal step, it applies the step, finishes its own sub-decisions
//! by taking the first legal option, stops at the next chance event, the
//! next action or another player's decision, then scores the position as
//! own value minus the best opponent's value. A seat's value is:
//! - VP if the era ended now;
//! - plus half the VP of its unflipped tiles;
//! - plus income level x 0.15 x rounds left;
//! - plus money / 10.
//!
//! Ties are broken at random. It is a floor to check that learning works,
//! not a serious player.

use crate::actions;
use crate::{vp_if_era_ended, BrassGame};
use brass::engine::{self, Node};
use brass::state::{Frame, GameState};
use rand::rngs::SmallRng;
use rand::Rng;

fn rounds_per_era(n: u8) -> i32 {
    match n {
        2 => 10,
        3 => 9,
        _ => 8,
    }
}

fn value(s: &GameState) -> [f64; 4] {
    let proj = vp_if_era_ended(s);
    let total = rounds_per_era(s.n);
    let left = (total - s.round as i32).max(0) + if s.era == 0 { total } else { 0 };
    let mut v = [0.0; 4];
    for p in 0..s.n as usize {
        let unflipped: i32 = s.slots.iter().filter(|sl| sl.owner == p as u8 && !sl.flipped).map(|sl| sl.tile().vp as i32).sum();
        let pl = &s.players[p];
        v[p] = proj[p] as f64 + 0.5 * unflipped as f64 + 0.15 * left as f64 * pl.income() as f64 + pl.money as f64 / 10.0;
    }
    v
}

fn eval_after(s: &GameState, p: u8, id: u16) -> f64 {
    let mut t = *s;
    engine::apply_step(&mut t, actions::decode(id));
    // Finish this action's own sub-decisions (first option each).
    let mut guard = 0;
    while let Node::Decision(q) = engine::node(&t) {
        if q != p || matches!(t.stack.top(), Some(Frame::Act)) || guard > 50 {
            break;
        }
        let ls = engine::legal_steps(&t);
        engine::apply_step(&mut t, ls[0]);
        guard += 1;
    }
    let v = value(&t);
    let best_other = (0..s.n as usize).filter(|&q| q != p as usize).map(|q| v[q]).fold(f64::MIN, f64::max);
    v[p as usize] - best_other
}

pub fn choose(g: &BrassGame, legal: &[u16], rng: &mut SmallRng) -> usize {
    let p = g.s.current();
    let mut best = f64::MIN;
    let mut picks: Vec<usize> = Vec::new();
    for (i, &id) in legal.iter().enumerate() {
        let v = eval_after(&g.s, p, id);
        if v > best + 1e-9 {
            best = v;
            picks.clear();
        }
        if (v - best).abs() <= 1e-9 {
            picks.push(i);
        }
    }
    picks[rng.gen_range(0..picks.len())]
}

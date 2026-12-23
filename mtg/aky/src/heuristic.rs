//! The heuristic agent's score of an option, an input of the net (row 66) and
//! the player `bot:heuristic`: `mtg_room::heuristic::score_actions` on a [`View`].
//! The formulas with all their quirks (marked damage and keywords ignored, all
//! sums in f32 in list order) are in inputs.md 7; they are copied, not
//! improved, since nets were trained on them.

use mtg_ai::combat::{Declaration, To};
use smallvec::SmallVec;

use crate::act::{Act, Tgt};
use crate::steps::id;
use crate::view::{Id, View};

/// One score per option of `view.options`.
pub fn score(view: &View) -> Vec<f32> {
    let board = Board::new(view);
    view.options.iter().map(|a| board.score(a)).collect()
}

/// One score per option of the open step: the whole declaration so far with the
/// option, less the same with the creature staying out (option 0), so that
/// option 0 scores 0 (`PlayDecision::step_to`).
pub fn score_step(view: &View, d: &Declaration) -> Vec<f32> {
    let board = Board::new(view);
    let asked = d.asked().map(id);
    let so_far: f32 = if d.is_block() {
        d.blocks().iter().map(|b| board.block(id(b.0), id(b.1))).sum()
    } else {
        d.attacks().iter().map(|a| board.attack(id(a.0))).sum()
    };
    // phase takes the sums apart after rounding, so this does too.
    let with = |to: &To| match (to, asked) {
        (To::Attack(_), Some(x)) => so_far + board.attack(x),
        (To::Block(a), Some(x)) => so_far + board.block(x, id(*a)),
        _ => so_far,
    };
    d.options().iter().map(|to| with(to) - so_far).collect()
}

/// What the heuristic reads off the view.
struct Board<'a> {
    view: &'a View,
    /// The opponent's untapped creatures: (power, toughness).
    blockers: SmallVec<[(i32, i32); 16]>,
    /// Power of the opponent's tapped creatures: what comes at me.
    incoming: i32,
}

impl<'a> Board<'a> {
    fn new(view: &'a View) -> Board<'a> {
        let (mut blockers, mut incoming) = (SmallVec::new(), 0);
        for o in view.creatures(view.opp()) {
            if o.tapped {
                incoming += o.power.max(0);
            } else {
                blockers.push((o.power, o.toughness));
            }
        }
        Board { view, blockers, incoming }
    }

    fn score(&self, act: &Act) -> f32 {
        match act {
            Act::PlayLand(_) => 10.0,
            Act::Cast(id) => {
                let o = self.view.obj(*id);
                4.0 + 0.5 * o.map_or(0, |o| o.mana_value) as f32 + if o.is_some_and(|o| o.is_creature()) { 0.5 } else { 0.0 }
            }
            Act::Activate { .. } => 0.5,
            Act::Mulligan { again: false } => {
                if (2..=5).contains(&self.view.lands_in_hand()) { 1.0 } else { -1.0 }
            }
            Act::Target(Some(t)) => self.target(t),
            Act::Targets(t) => t.iter().map(|t| self.target(t)).sum(),
            Act::Cancel => -5.0,
            _ => 0.0,
        }
    }

    /// Without knowing whether a spell helps or hurts its target, targets are taken
    /// for hostile: rather the opponent and their biggest creature.
    fn target(&self, t: &Tgt) -> f32 {
        let v = self.view;
        match t {
            Tgt::Player(p) if *p == v.me => -1.0,
            Tgt::Player(_) => 1.0 + if v.players[v.opp() as usize].life <= 5 { 1.0 } else { 0.0 },
            Tgt::Card(id) => match v.obj(*id) {
                Some(o) if o.controller != v.me => 1.0 + 0.3 * o.power.max(0) as f32,
                Some(_) => -0.5,
                None => 0.0,
            },
        }
    }

    fn attack(&self, x: Id) -> f32 {
        let Some(o) = self.view.obj(x) else { return 0.0 };
        let p = o.power as f32;
        if self.blockers.is_empty() {
            return p + 0.5;
        }
        let dies = self.blockers.iter().any(|b| b.0 >= o.toughness);
        let kills = self.blockers.iter().all(|b| o.power >= b.1);
        match (dies, kills) {
            (false, _) => 0.8 * p,
            (true, true) => 0.3 * p,
            (true, false) => -1.0,
        }
    }

    fn block(&self, x: Id, attacker: Id) -> f32 {
        let (Some(b), Some(a)) = (self.view.obj(x), self.view.obj(attacker)) else { return 0.0 };
        match (b.toughness > a.power, b.power >= a.toughness) {
            (true, true) => 3.0,
            (true, false) => 1.0,
            (false, true) => 0.5 * a.power as f32 + 0.3 * (a.mana_value as f32 - b.mana_value as f32),
            (false, false) if self.view.players[self.view.me as usize].life <= self.incoming => 2.0,
            (false, false) => -2.0,
        }
    }
}

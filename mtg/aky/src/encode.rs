//! One decision as the net sees it: the bytes, ids and rows of
//! `mtg_ai::play::PlayDecision` from a [`View`]. inputs.md is the byte by byte
//! recipe; `tests/encoder.rs` compares every byte with phase's on real games.
//!
//! What to reuse from `mtg_ai`: all sizes and places (`play::*`), `Encoder`,
//! `Spec` and entity table (`PlayDecision::spec`, `entities`), `combat::encode_fights`,
//! `Declaration::facts`, `split_facts`, `target_facts`, `ctx().vocab`. Names
//! carry their vocabulary id and features (`names.rs`). No hash maps, no
//! `format!`, one pass over `view.objs` per call.

use std::sync::Arc;

use mtg_ai::combat::{self, Declaration};
use mtg_ai::encoder::Encoder;
use mtg_ai::floor::{Verdict, Why};
use mtg_ai::play::PlayDecision;
use selfplay::game::{Entities, Spec};

use crate::view::View;

/// `Spec::rules_version` of this engine (phase's is 1): a run can't be resumed
/// on the other engine, but nets load in both.
pub const RULES_VERSION: u32 = 1001;

/// One decision of one seat: a question, or one creature of an attack or block.
#[derive(Clone)]
pub struct Decision {
    pub view: Arc<View>,
    /// The declaration this is a step of; then its options are the options, and
    /// `view.options` is empty.
    pub step: Option<Declaration>,
    /// Action id per option; `u16::MAX`: not offered (struck by the floor, or
    /// more options than places: counted in `unnamed`).
    pub ids: Vec<u16>,
    /// Options that got no place among the ids. The game counts them in its notes.
    pub unnamed: usize,
    pub heuristic: Vec<f32>,
    /// `combat::STEPS` or `combat::FLOOR`.
    pub mode: u8,
    /// Per option the floor's reason against it (mode FLOOR; else empty).
    pub advice: Vec<Option<Why>>,
    /// Tests against phase only: rows leave out a number that happens to equal the
    /// id of a card the option names (`answers::answer`). Always false in a game.
    pub like_phase: bool,
}

/// What the floor did to a decision, for the game's counts (`FloorCount`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Judged {
    /// It plays the one option left, for this reason.
    pub forced: Option<&'static str>,
    /// Reasons of the options it took off.
    pub struck: Vec<&'static str>,
    /// Two or more are left.
    pub open: bool,
}

impl Decision {
    /// The decision at a question. At an attack or block `step` is
    /// `steps::start(view)`; where that is None (no creature has two options, though
    /// the layer asks) there is no decision: the caller calls
    /// `Layer::declare_nothing` instead.
    pub fn new(view: Arc<View>, mode: u8, step: Option<Declaration>) -> Decision {
        let mut d = Decision { view, step, ids: Vec::new(), unnamed: 0, heuristic: Vec::new(), mode, advice: Vec::new(), like_phase: false };
        d.refresh();
        d
    }

    /// Ask about the next creature of the same declaration.
    pub fn step_to(&mut self, d: Declaration) {
        self.step = Some(d);
        self.advice.clear();
        self.refresh();
    }

    fn refresh(&mut self) {
        self.heuristic = match &self.step {
            None => crate::heuristic::score(&self.view),
            Some(d) => crate::heuristic::score_step(&self.view, d),
        };
        self.ids = self.assign_ids();
        self.unnamed = self.len() - self.live();
    }

    /// Puts the floor's verdict on the decision, as `PlayGame::floor_check` does: the
    /// advice is written down, then every option but the forced one is taken off,
    /// or the struck ones unless none would be left.
    pub fn judged(&mut self, v: &Verdict) -> Judged {
        self.advice = v.advice(self.len());
        if let Some((i, why)) = v.forced.filter(|f| self.ids[f.0] != u16::MAX) {
            self.ids.iter_mut().enumerate().filter(|(k, _)| *k != i).for_each(|(_, id)| *id = u16::MAX);
            return Judged { forced: Some(why.name()), ..Judged::default() };
        }
        let (before, mut out) = (self.ids.clone(), Judged::default());
        for &(i, why) in &v.struck {
            if std::mem::replace(&mut self.ids[i], u16::MAX) != u16::MAX {
                out.struck.push(why.name());
            }
        }
        if self.live() == 0 {
            self.ids = before;
        }
        out.open = self.live() >= 2;
        out
    }

    /// How many options there are.
    pub fn len(&self) -> usize {
        self.step.as_ref().map_or(self.view.options.len(), |d| d.options().len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Ids in the order of the options (inputs.md 6.1): 0 for the first pass; a
    /// semantic id `N_POS + vocab*N_SEM + kind` the first time a (card, kind)
    /// comes up, if the card is in the vocabulary; else the lowest free place
    /// from 1; `u16::MAX` when the 63 places are used up.
    fn assign_ids(&self) -> Vec<u16> {
        todo!("W2")
    }

    pub fn index_of(&self, id: u16) -> Option<usize> {
        self.ids.iter().position(|&x| x == id)
    }

    /// Options still offered.
    pub fn live(&self) -> usize {
        self.ids.iter().filter(|&&x| x != u16::MAX).count()
    }

    /// `PlayDecision::kind`: 1 attack, 2 block, 3 mulligan, 4 target, else 0.
    pub fn kind(&self) -> u8 {
        todo!("W2")
    }
}

impl Encoder for Decision {
    fn entities() -> Option<Arc<Entities>> {
        PlayDecision::entities()
    }

    fn spec() -> Spec {
        Spec { rules_version: RULES_VERSION, ..PlayDecision::spec() }
    }

    fn legal(&self, out: &mut Vec<u16>) {
        out.extend(self.ids.iter().copied().filter(|&id| id != u16::MAX));
    }

    /// inputs.md 4. `obs[2]` is always 1; `obs[436..442]` only with
    /// MTG_COMBAT_OBS=1 (`mtg_ai::play::combat_obs`); the last 128 bytes from
    /// `combat::encode_fights` (both our modes are in steps).
    fn encode(&self, obs: &mut [u8]) {
        debug_assert!(combat::in_steps(self.mode));
        let _ = obs;
        todo!("W2")
    }

    /// inputs.md 5. The ids are summed, so their order means nothing, but it
    /// must be the same every time (rounding, and equal record files): in the order of
    /// `view.objs`, then the stack, then the deck. phase's own order is a hash
    /// map's, different in every run: compare with it sorted, never raw.
    fn encode_sparse(&self, out: &mut Vec<u32>) {
        let _ = out;
        todo!("W2")
    }

    fn encode_hidden(&self, out: &mut [u8]) {
        let _ = out;
        todo!("W2: from view.opp_hand")
    }

    /// In the order of `view.opp_hand`.
    fn encode_hidden_sparse(&self, out: &mut Vec<u32>) {
        let _ = out;
        todo!("W2: from view.opp_hand")
    }

    /// inputs.md 6.3; advice and answer bytes only in mode FLOOR.
    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        let _ = (legal, out);
        todo!("W2")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A question with `n` options, each with a place. Built by hand: the bodies
    /// above aren't needed for what the floor does to it.
    fn decision(n: usize) -> Decision {
        let view = View { options: vec![crate::act::Act::Pass; n], ..crate::view::tests::empty() };
        let ids = (0..n as u16).collect();
        Decision { view: Arc::new(view), step: None, ids, unnamed: 0, heuristic: vec![0.0; n], mode: combat::FLOOR, advice: vec![], like_phase: false }
    }

    #[test]
    fn a_verdict_is_put_on_as_on_phase() {
        const GONE: u16 = u16::MAX;
        // Advice changes no id.
        let (mut d, mut v) = (decision(3), Verdict::default());
        v.lean(1, Why::Idle);
        assert_eq!(d.judged(&v), Judged { open: true, ..Judged::default() });
        assert_eq!((d.ids.as_slice(), d.advice.as_slice()), (&[0, 1, 2][..], &[None, Some(Why::Idle), None][..]));
        // Struck ones go; the reason counts once per option.
        v.strike(0, Why::Loses);
        v.strike(0, Why::Harmful);
        assert_eq!(d.judged(&v), Judged { struck: vec!["loses_now"], open: true, forced: None });
        assert_eq!(d.ids, [GONE, 1, 2]);
        // All struck: nothing is, though it is counted (as on phase).
        let mut d = decision(2);
        v.strike(1, Why::Loses);
        assert!(d.judged(&v).open && d.ids == [0, 1]);
        // A forced option is the only one left; one already gone forces nothing.
        let mut d = decision(3);
        v.force(2, Why::Wins);
        assert_eq!((d.judged(&v).forced, d.ids.as_slice(), d.live()), (Some("wins_now"), &[GONE, GONE, 2][..], 1));
        let mut d = decision(3);
        d.ids[2] = GONE;
        assert_eq!(d.judged(&v).forced, None);
    }
}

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
use mtg_ai::floor::Why;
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
    /// more options than places: counted by [`Decision::unnamed`]).
    pub ids: Vec<u16>,
    pub heuristic: Vec<f32>,
    /// `combat::STEPS` or `combat::FLOOR`.
    pub mode: u8,
    /// Per option the floor's reason against it (mode FLOOR; else empty).
    pub advice: Vec<Option<Why>>,
}

impl Decision {
    /// The decision at a question. At an attack or block `step` is
    /// `steps::start(view)`, never None there (the layer doesn't stop where
    /// there is nothing to choose).
    pub fn new(view: Arc<View>, mode: u8, step: Option<Declaration>) -> Decision {
        let mut d = Decision { view, step, ids: Vec::new(), heuristic: Vec::new(), mode, advice: Vec::new() };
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

    /// Options without a place among the ids. The game counts them in its notes.
    pub fn unnamed(&self) -> usize {
        self.assign_ids().iter().filter(|&&x| x == u16::MAX).count()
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

    /// inputs.md 5. The order of the ids doesn't matter (they are summed);
    /// tests sort them.
    fn encode_sparse(&self, out: &mut Vec<u32>) {
        let _ = out;
        todo!("W2")
    }

    fn encode_hidden(&self, out: &mut [u8]) {
        let _ = out;
        todo!("W2: from view.opp_hand")
    }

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

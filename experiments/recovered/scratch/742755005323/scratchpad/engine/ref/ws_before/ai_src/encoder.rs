//! What the three layers share: an `Encoder` is one decision's inputs (dense
//! bytes, sparse ids, legal ids, action features). The selfplay games
//! delegate to it, and `Detached` wraps one decision as a `Game` so the
//! room's net agent can call `selfplay::nn::Net::evaluate` on it.

use rand08::rngs::SmallRng;
use selfplay::game::{Game, Spec};

pub trait Encoder: Clone + Send + Sync + 'static {
    fn spec() -> Spec;
    /// The card table its ids refer to (see `Ctx::entities`).
    fn entities() -> Option<std::sync::Arc<selfplay::game::Entities>> {
        None
    }
    fn legal(&self, out: &mut Vec<u16>);
    fn encode(&self, obs: &mut [u8]);
    fn encode_sparse(&self, out: &mut Vec<u32>);
    fn action_features(&self, legal: &[u16], out: &mut [u8]);
    fn encode_hidden(&self, out: &mut [u8]) {
        out.fill(0);
    }
    fn encode_hidden_sparse(&self, _out: &mut Vec<u32>) {}
}

/// Saturating count → byte.
pub fn bytes(n: usize) -> u8 {
    n.min(255) as u8
}

/// One decision as a `Game`, for evaluation only: the game dynamics
/// (`new`, `to_move`, `apply`, ...) are never called on it.
#[derive(Clone)]
pub struct Detached<E: Encoder>(pub E);

impl<E: Encoder> Game for Detached<E> {
    fn spec() -> Spec {
        E::spec()
    }
    fn entities() -> Option<std::sync::Arc<selfplay::game::Entities>> {
        E::entities()
    }
    fn new(_n: u8, _deal: u64) -> Self {
        unreachable!("Detached is an evaluation wrapper")
    }
    fn n_players(&self) -> u8 {
        E::spec().max_players as u8
    }
    fn to_move(&mut self) -> Option<u8> {
        unreachable!("Detached is an evaluation wrapper")
    }
    fn legal(&self, out: &mut Vec<u16>) {
        self.0.legal(out)
    }
    fn apply(&mut self, _action: u16) {
        unreachable!("Detached is an evaluation wrapper")
    }
    fn encode(&self, obs: &mut [u8]) {
        self.0.encode(obs)
    }
    fn encode_hidden(&self, out: &mut [u8]) {
        self.0.encode_hidden(out)
    }
    fn encode_sparse(&self, out: &mut Vec<u32>) {
        self.0.encode_sparse(out)
    }
    fn encode_hidden_sparse(&self, out: &mut Vec<u32>) {
        self.0.encode_hidden_sparse(out)
    }
    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        self.0.action_features(legal, out)
    }
    fn baseline(&self, out: &mut [f32]) {
        out.fill(0.0)
    }
    fn decision_kind(&self) -> u8 {
        0
    }
    fn scores(&self) -> Vec<f32> {
        unreachable!("Detached is an evaluation wrapper")
    }
    fn aux(&self, _seat: u8, _out: &mut [f32]) {}
    fn determinize(&self, _observer: u8, _rng: &mut SmallRng) -> Self {
        self.clone()
    }
    fn action_name(&self, action: u16) -> String {
        action.to_string()
    }
}

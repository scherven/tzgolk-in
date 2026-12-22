//! The contract between this crate and a game layer.
//!
//! A game layer (e.g. `brass/ai`) wraps a rules engine and implements
//! [`Game`]. Everything in this crate (the batched runner, PPO collection, the
//! arena, records, search) works through this trait only, and the Python
//! trainer through [`Spec`] only, so a layer for another game can be swapped
//! in without touching either.
//!
//! Conventions:
//! - Actions are fixed ids `0..spec.n_actions`. The layer maps them to and
//!   from engine steps. At a decision, every legal step has a distinct id.
//! - Seats are absolute (`0..n`) in this API. Observations are written from
//!   the mover's point of view, with seats relative to the mover
//!   (`(abs - mover) mod n`). Records convert scores to relative seats.
//! - Chance is the layer's business. A game created with `new(n, deal)` must
//!   play every chance event from `deal` alone (`chance.rs` has helpers). Two games with the same deal
//!   in which the same actions are taken are identical, which gives exact
//!   replay from (deal, actions) and paired (common-random-number) deals for
//!   evaluation.
//! - `to_move` advances through chance events and forced steps (one legal
//!   option), so every decision the caller sees has at least 2 legal actions.

use rand::rngs::SmallRng;

/// Sizes and names the runner and the trainer need. Serialised to JSON by
/// the `spec` command so Python never imports game code.
#[derive(Clone, Debug)]
pub struct Spec {
    pub game: String,
    /// Version of the rules engine; stored with every record.
    pub rules_version: u32,
    /// Version of `encode` / `encode_hidden` / the action table / aux targets.
    pub encoder_version: u32,
    pub max_players: usize,
    /// Observation length (bytes, one feature per byte).
    pub d_obs: usize,
    /// Multiplier per observation feature (feature value = byte * scale).
    pub obs_scale: Vec<f32>,
    /// Hidden-information features for the critic only (never the policy).
    pub d_hidden: usize,
    pub hidden_scale: Vec<f32>,
    pub n_actions: usize,
    /// Score units per network unit (scores are divided by this for training).
    pub score_scale: f32,
    /// Names of the per-seat auxiliary targets (see [`Game::aux`]).
    pub aux_names: Vec<String>,
    /// Names of decision kinds (see [`Game::decision_kind`]); kind 0 must be
    /// the turn-level decision (where search acts).
    pub kind_names: Vec<String>,
    /// Named groups of action ids. The trainer logs the share of turn-level
    /// decisions in each group every iteration (a diagnostic, and a cheap
    /// record of how the policy's preferences change).
    pub action_groups: Vec<(String, Vec<u16>)>,
    /// The fixed opponent the trainer evaluates against by default (an arena
    /// policy spec, e.g. "bot:greedy"); "random" if the game has no bot.
    pub eval_opponent: String,
    /// Optional sparse input: the size of a vocabulary of ids (e.g. one per
    /// card, or per (card, zone)). 0 = none. Each state may list any number of
    /// ids (`Game::encode_sparse`, `Game::encode_hidden_sparse`); the net
    /// adds up one learned vector per id (an embedding bag), so a large card
    /// pool costs only the ids present rather than a multi-hot block.
    pub n_sparse: usize,
    /// Optional per-action features: bytes describing each legal action
    /// (`Game::action_features`). 0 = none. The policy then scores an action
    /// as `policy[id] + q(state) · a(features)`, which lets a game whose
    /// options are variable lists of compound choices (a pointer-style
    /// policy) use ids by list position and still generalise across options.
    pub d_action: usize,
    pub action_scale: Vec<f32>,
    /// Named per-action bytes that are yes or no (name, index). The trainer
    /// logs how often each is set and how often the option taken has it.
    pub action_flags: Vec<(String, usize)>,
}

impl Default for Spec {
    /// For struct-update syntax in layers: `Spec { game: ..., ..Spec::default() }`.
    fn default() -> Spec {
        Spec {
            game: String::new(),
            rules_version: 0,
            encoder_version: 0,
            max_players: 0,
            d_obs: 0,
            obs_scale: vec![],
            d_hidden: 0,
            hidden_scale: vec![],
            n_actions: 0,
            score_scale: 1.0,
            aux_names: vec![],
            kind_names: vec!["turn".into()],
            action_groups: vec![],
            eval_opponent: "random".into(),
            n_sparse: 0,
            d_action: 0,
            action_scale: vec![],
            action_flags: vec![],
        }
    }
}

impl Spec {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "game": self.game,
            "rules_version": self.rules_version,
            "encoder_version": self.encoder_version,
            "max_players": self.max_players,
            "d_obs": self.d_obs,
            "obs_scale": self.obs_scale,
            "d_hidden": self.d_hidden,
            "hidden_scale": self.hidden_scale,
            "n_actions": self.n_actions,
            "score_scale": self.score_scale,
            "aux_names": self.aux_names,
            "kind_names": self.kind_names,
            "eval_opponent": self.eval_opponent,
            "n_sparse": self.n_sparse,
            "d_action": self.d_action,
            "action_scale": self.action_scale,
            "action_flags": self.action_flags,
            "action_groups": self.action_groups.iter().map(|(k, v)| (k.clone(), serde_json::json!(v))).collect::<serde_json::Map<_, _>>(),
        })
    }
}

/// An optional table of entity descriptions (e.g. one row per card, built
/// from the card's rules), shared by sparse ids and action ids. The net learns
/// an entity encoder over the rows instead of (or as well as) one free vector
/// per id, so it can read entities it never trained on: a new card list is a
/// new table, and the same net applies. Rows are f32, already scaled.
///
/// - sparse id `s` describes row `s / sparse_div` (its slot is `s % sparse_div`);
/// - action id `a >= action_offset` describes row `(a - action_offset) / action_div`;
/// - row `context_row` describes the whole setting (e.g. the format's card
///   list) and is added to every state.
///
/// Ids whose row is past the table, or 0 when row 0 is all zeros, carry no
/// description.
#[derive(Debug, Clone)]
pub struct Entities {
    pub dim: usize,
    pub n_rows: usize,
    pub rows: Vec<f32>,
    pub sparse_div: u32,
    pub action_offset: u32,
    pub action_div: u32,
    pub context_row: usize,
}

impl Entities {
    pub fn header_json(&self) -> serde_json::Value {
        serde_json::json!({
            "dim": self.dim, "n_rows": self.n_rows, "sparse_div": self.sparse_div,
            "action_offset": self.action_offset, "action_div": self.action_div, "context_row": self.context_row,
        })
    }

    /// The rows as little-endian f32 (`<bin> entities OUT` writes this).
    pub fn write(&self, path: &std::path::Path) -> std::io::Result<()> {
        let mut b = Vec::with_capacity(self.rows.len() * 4);
        for x in &self.rows {
            b.extend_from_slice(&x.to_le_bytes());
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, b)?;
        std::fs::rename(tmp, path)
    }
}

pub trait Game: Clone + Send + Sync + 'static {
    fn spec() -> Spec;

    /// The entity table, if the game describes its ids (see [`Entities`]).
    fn entities() -> Option<std::sync::Arc<Entities>> {
        None
    }

    /// A new game for `n` players whose chance events all follow from `deal`.
    fn new(n_players: u8, deal: u64) -> Self;

    fn n_players(&self) -> u8;

    /// Ask `seat` for its decisions in way `mode` from its next decision on.
    /// A game that changes how it asks (say, one creature at a time instead of
    /// a list of whole attacks) keeps the old way under its old number, so nets
    /// trained on either can still meet. A net's file names its mode
    /// (`Net::mode`); 0, the default, is the game's original way.
    fn set_mode(&mut self, _seat: u8, _mode: u8) {}

    /// Advance through chance events and forced steps, then return the seat
    /// to decide, or None when the game is over.
    fn to_move(&mut self) -> Option<u8>;

    /// Legal action ids at the current decision (after `to_move`).
    fn legal(&self, out: &mut Vec<u16>);

    /// The seat at the current decision (after `to_move` returned one),
    /// without advancing anything. The default asks a copy of the game;
    /// override it where the game knows, since copies can be costly.
    fn mover(&self) -> Option<u8> {
        self.clone().to_move()
    }

    fn apply(&mut self, action: u16);

    /// The mover's public view, `spec.d_obs` bytes.
    fn encode(&self, obs: &mut [u8]);

    /// Information hidden from the mover, for the critic only:
    /// `spec.d_hidden` bytes. Seats are relative to the mover.
    fn encode_hidden(&self, out: &mut [u8]);

    /// Sparse public ids (each `< spec.n_sparse`, repeats allowed) for the
    /// mover's view; appended to `out`. Only called when `spec.n_sparse > 0`.
    fn encode_sparse(&self, _out: &mut Vec<u32>) {}

    /// Sparse hidden ids (critic only), as `encode_sparse`.
    fn encode_hidden_sparse(&self, _out: &mut Vec<u32>) {}

    /// Features of each legal action, `spec.d_action` bytes per action, in
    /// the order of `legal`. Only called when `spec.d_action > 0`.
    fn action_features(&self, _legal: &[u16], _out: &mut [u8]) {}

    /// A cheap exact estimate of each absolute seat's final score from here
    /// (e.g. "VP if the era ended now"), used as the critic's baseline.
    /// Score units. All zeros means no baseline.
    fn baseline(&self, out: &mut [f32]);

    /// Small integer classifying the current decision. 0 = turn-level.
    fn decision_kind(&self) -> u8;

    /// Final score per absolute seat (call when `to_move` is None).
    fn scores(&self) -> Vec<f32>;

    /// Final auxiliary targets of one absolute seat, `spec.aux_names.len()`
    /// values in score units.
    fn aux(&self, seat: u8, out: &mut [f32]);

    /// A copy consistent with what `observer` knows, with everything hidden
    /// from them (other hands, future chance) resampled. For search.
    fn determinize(&self, observer: u8, rng: &mut SmallRng) -> Self;

    fn action_name(&self, action: u16) -> String;

    /// A forced plan, for exploration in training data (`collect --plan`):
    /// push the indices into `legal` that a seat on plan `plan` must choose
    /// from at this decision; push nothing when the plan doesn't apply here.
    /// The seat still picks among them by its own policy.
    fn plan_moves(&self, _plan: u8, _legal: &[u16], _out: &mut Vec<usize>) {}

    /// A non-decreasing game phase (e.g. era x 16 + round), for agents that
    /// hand over to another policy at a phase (`arena --a-until`).
    fn phase(&self) -> u32 {
        0
    }

    /// True if the last `apply` was refused: the game struck that action from
    /// the current decision and nothing else changed, so the same seat decides
    /// again with one fewer legal action. The runner keeps the action in the
    /// game's action list (replaying it is refused again, deterministically)
    /// but drops its training record, since the choice had no effect.
    fn last_refused(&self) -> bool {
        false
    }

    /// What this program was built from (engine and source versions), as JSON
    /// that `spec` adds under "sources", so that a run can record it and the
    /// tools can tell two builds apart. None (the default): it doesn't say.
    fn built_from() -> Option<serde_json::Value> {
        None
    }

    /// Diagnostic lines (one JSON object each) gathered since the last call,
    /// e.g. actions the game refused. `collect` appends them to DIR/notes.jsonl.
    fn take_notes(&mut self) -> Vec<String> {
        Vec::new()
    }

    /// Domain facts about a finished game (e.g. what each seat drafted, how
    /// the game ended), for dashboards: `<bin> stats` prints one per logged
    /// game. None (the default) when the game has none.
    fn stats(&self) -> Option<serde_json::Value> {
        None
    }

    /// Named scripted policies this game offers (e.g. a greedy bot), for the
    /// arena and as evaluation anchors. Returns the index into `legal`.
    fn bot(_name: &str) -> Option<BotFn<Self>> {
        None
    }

    /// How the game asks a seat that bot plays for its decisions (`set_mode`);
    /// also asked for "random", the policy every game has.
    fn bot_mode(_name: &str) -> u8 {
        0
    }
}

/// A scripted policy: game, legal ids, rng -> index into the legal ids.
pub type BotFn<G> = fn(&G, &[u16], &mut SmallRng) -> usize;

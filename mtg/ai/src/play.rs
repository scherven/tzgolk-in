//! Play layer: the game encoder, and one game of Magic as a selfplay game.
//!
//! The policy's inputs are built from phase's `filter_state_for_viewer` for
//! the deciding seat, so they hold exactly what a human in the seat sees. Only
//! the critic's hidden inputs (`encode_hidden*`) read the opponent's hand.
//!
//! Dense (`D_OBS` bytes): turn, phase, the pending decision kind; per side
//! life, zone sizes, lands and mana by colour, creature totals; up to 12
//! creatures per side (P/T, tapped, damage, summoning sickness, keywords);
//! the stack; with MTG_COMBAT_OBS=1, attackers and blockers per side. Seats
//! that declare combat in steps also see the combat itself (`combat::encode`).
//! Sparse ids: vocabulary × zone slot (my hand, battlefields tapped and
//! untapped, graveyards, exiles, stack, my library by deduction from my own
//! decklist, opponent cards seen earlier in the match).
//!
//! Actions: an action naming one card gets a semantic id, card × kind
//! (play land, cast, activate, target mine/theirs, attack with, block with,
//! select), so the id head learns per-card values; anything else gets a
//! positional id (0 = pass, then list order). Action features describe the
//! action generically (kind, the card's features, attack/block totals, the
//! target) plus the heuristic agent's score for it.
//!
//! Combat is a choice from phase's short list, or for seats in mode
//! `combat::STEPS` one choice per creature (see [`crate::combat`]).

use std::collections::HashMap;
use std::sync::Arc;

use engine::ai_support::{
    ai_decision_state, apply_ai_action_proposal_undisplayed, candidate_actions, ActionMetadata, AiDecisionContract, AiProposalApplication, BasicLegalityFilter,
    CandidateAction, CandidateFilter, TacticalClass,
};
use engine::game::combat::AttackTarget;
use engine::game::filter_state_for_viewer;
use engine::game::game_object::GameObject;
use engine::game::object_reads::Reader;
use engine::types::ability::TargetRef;
use engine::types::actions::{GameAction, MulliganChoice};
use engine::types::card_type::CoreType;
use engine::types::game_state::{GameRng, GameState, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use mtg_room::guard::CastGuard;
use mtg_room::vocab::{card_scale, BASICS, CARD_F};
use phase_ai::auto_play::eligible_ai_decision;
use phase_ai::config::{create_config, AiConfig, AiDifficulty, Platform};
use phase_ai::contest::settle_headless_contest;
use phase_ai::determinize::determinize_opponents;
use phase_ai::session::AiSession;
use rand::{Rng, SeedableRng};
use rand08::rngs::SmallRng;
use rand_chacha::ChaCha8Rng;
use selfplay::game::{BotFn, Game, Spec};

use crate::combat::{self, Declaration, To};
use crate::ctx::ctx;
use crate::answers;
use crate::encoder::{bytes, Encoder};
use crate::floor::Why;

/// MTG_COMBAT_OBS=1: fill the combat bytes of the dense observation.
pub fn combat_obs() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("MTG_COMBAT_OBS").is_ok_and(|v| v == "1"))
}

pub const N_POS: usize = 64;
pub const N_SEM: usize = 8;
pub const SLOTS: u32 = 14;
pub const HIDDEN_SLOT: u32 = 13;
/// Inputs of a seat that chooses from phase's list; the rest are combat's.
pub const LISTED_OBS: usize = 448;
pub const LISTED_ACT: usize = 72;
pub const D_OBS: usize = LISTED_OBS + combat::OBS;
/// Per reason of the floor (`floor::Why`, room for more): it advises against
/// this option. Filled for seats in mode `combat::FLOOR`.
const ADVICE: usize = 24;
const _: () = assert!(Why::ALL.len() <= ADVICE);
pub const ADVICE_AT: usize = LISTED_ACT + combat::FACTS;
/// What the option says (`answers.rs`), for the same seats.
pub const ANSWER_AT: usize = ADVICE_AT + ADVICE;
pub const D_ACT: usize = ANSWER_AT + answers::ANSWER;
pub const D_HIDDEN: usize = 4;
pub const MAX_DECISIONS: usize = mtg_room::game::MAX_DECISIONS;
/// Engine calls slower than this are recorded in the game's notes.
const SLOW_CALL_SECS: f64 = 2.0;

const PHASES: [&str; 13] = [
    "Untap", "Upkeep", "Draw", "PreCombatMain", "BeginCombat", "DeclareAttackers", "DeclareBlockers",
    "FirstStrikeDamage", "CombatDamage", "EndCombat", "PostCombatMain", "End", "Cleanup",
];
const CREATURE_KW: [&str; 8] = ["Flying", "FirstStrike", "DoubleStrike", "Deathtouch", "Lifelink", "Vigilance", "Trample", "Reach"];
pub const SIDE: usize = 24;
pub const CRE: usize = 14;
pub const CRE_SLOTS: usize = 12;

/// One decision of one seat, encoded from its filtered view.
#[derive(Clone)]
pub struct PlayDecision {
    /// Shared, since search copies decisions and a state is large.
    pub view: Arc<GameState>,
    pub me: PlayerId,
    pub candidates: Vec<CandidateAction>,
    /// Action id per candidate (`u16::MAX`: not offered to the net).
    pub ids: Vec<u16>,
    pub deck: Arc<Vec<String>>,
    pub opp_seen: Vec<String>,
    /// Opponent's hand names, for the critic only (empty outside selfplay).
    pub hidden_opp_hand: Vec<String>,
    pub heuristic: Vec<f32>,
    /// How the seat is asked (`combat::STEPS` fills the combat inputs).
    pub mode: u8,
    /// The declaration this decision is a step of: the candidates are its options.
    pub step: Option<Declaration>,
    /// A world the seat may play forward in (`mtg_room::obs::sample_world`),
    /// for the floor; set where the floor judges.
    pub world: Option<Arc<GameState>>,
    /// Per candidate, the floor's reason against it, if it only advises
    /// (`floor::Verdict::leans`; empty: none, or the floor isn't on).
    pub advice: Vec<Option<Why>>,
}

pub(crate) fn kw_head(k: &impl std::fmt::Debug) -> String {
    let d = format!("{k:?}");
    d.split(['(', ' ', '{']).next().unwrap_or("").to_string()
}

fn is_type(o: &GameObject, t: CoreType) -> bool {
    o.card_types.core_types.contains(&t)
}

impl PlayDecision {
    pub fn new(
        view: GameState,
        me: PlayerId,
        candidates: Vec<CandidateAction>,
        deck: Arc<Vec<String>>,
        opp_seen: Vec<String>,
        hidden_opp_hand: Vec<String>,
    ) -> PlayDecision {
        let heuristic = mtg_room::heuristic::score_actions(&view, me, &candidates);
        let mut d = PlayDecision { view: Arc::new(view), me, candidates, ids: Vec::new(), deck, opp_seen, hidden_opp_hand, heuristic, mode: combat::LISTED, step: None, world: None, advice: Vec::new() };
        d.ids = d.assign_ids();
        d
    }

    /// Ask about the next creature of declaration `d` instead.
    pub fn step_to(&mut self, d: Declaration) {
        self.candidates = d.candidates();
        self.heuristic = mtg_room::heuristic::score_actions(&self.view, self.me, &self.candidates);
        // The options hold the whole declaration so far: score this creature only.
        let without = self.heuristic[0];
        self.heuristic.iter_mut().for_each(|h| *h -= without);
        self.step = Some(d);
        self.ids = self.assign_ids();
        self.advice.clear();
    }

    /// A decision with one candidate left: no view or scores (it is applied
    /// without asking anyone). Every candidate gets a placeholder id; struck
    /// ones are then set to `u16::MAX` by the caller.
    pub fn forced(me: PlayerId, candidates: Vec<CandidateAction>, deck: Arc<Vec<String>>) -> PlayDecision {
        static EMPTY: std::sync::OnceLock<Arc<GameState>> = std::sync::OnceLock::new();
        let n = candidates.len();
        PlayDecision { view: Arc::clone(EMPTY.get_or_init(Default::default)), me, candidates, ids: (0..n as u16).collect(), deck, opp_seen: Vec::new(),
            hidden_opp_hand: Vec::new(), heuristic: vec![0.0; n], mode: combat::LISTED, step: None, world: None, advice: Vec::new() }
    }

    fn obj(&self, id: ObjectId) -> Option<&GameObject> {
        self.view.objects.get(&id)
    }

    fn name(&self, id: ObjectId) -> Option<&str> {
        self.obj(id).map(|o| o.name.as_str())
    }

    /// (card name, semantic kind) for actions about exactly one card.
    fn semantic(&self, action: &GameAction) -> Option<(&str, usize)> {
        let target_obj = |t: &TargetRef| match t {
            TargetRef::Object(id) => self.obj(*id).map(|o| (o.name.as_str(), if o.controller == self.me { 3 } else { 4 })),
            TargetRef::Player(_) => None,
        };
        match action {
            GameAction::PlayLand { object_id, .. } => self.name(*object_id).map(|n| (n, 0)),
            GameAction::CastSpell { object_id, .. } => self.name(*object_id).map(|n| (n, 1)),
            GameAction::ActivateAbility { source_id, .. } => self.name(*source_id).map(|n| (n, 2)),
            GameAction::ChooseTarget { target: Some(t) } => target_obj(t),
            GameAction::SelectTargets { targets } if targets.len() == 1 => target_obj(&targets[0]),
            GameAction::DeclareAttackers { attacks, .. } if attacks.len() == 1 => self.name(attacks[0].0).map(|n| (n, 5)),
            GameAction::DeclareBlockers { assignments } if assignments.len() == 1 => self.name(assignments[0].0).map(|n| (n, 6)),
            GameAction::SelectCards { cards } if cards.len() == 1 => self.name(cards[0]).map(|n| (n, 7)),
            _ => None,
        }
    }

    fn assign_ids(&self) -> Vec<u16> {
        let vocab = &ctx().vocab;
        let mut used = vec![false; N_POS];
        let mut sem_used = std::collections::HashSet::new();
        let mut ids = Vec::with_capacity(self.candidates.len());
        let steps = self.step.as_ref().map(|d| (d.asked(), d.options()));
        for (i, c) in self.candidates.iter().enumerate() {
            let mut id = None;
            let semantic = match &steps {
                None => self.semantic(&c.action),
                // An attack names the creature asked about, a block the attacker.
                Some((asked, to)) => match to[i] {
                    To::Stay | To::Steps | To::Set(_) => None,
                    To::Attack(_) => asked.and_then(|x| self.name(x)).map(|n| (n, 5)),
                    To::Block(a) => self.name(a).map(|n| (n, 6)),
                },
            };
            if matches!(c.action, GameAction::PassPriority) && !used[0] {
                used[0] = true;
                id = Some(0u16);
            } else if let Some((name, kind)) = semantic {
                let v = vocab.id(name) as usize;
                let sid = N_POS + v * N_SEM + kind;
                if v != 0 && sem_used.insert(sid) {
                    id = Some(sid as u16);
                }
            }
            if id.is_none() {
                if let Some(p) = (1..N_POS).find(|&p| !used[p]) {
                    used[p] = true;
                    id = Some(p as u16);
                }
            }
            ids.push(id.unwrap_or(u16::MAX));
        }
        ids
    }

    /// Options that got no action id: more of them than there are places.
    pub(crate) fn unnamed(&self) -> usize {
        self.assign_ids().iter().filter(|&&x| x == u16::MAX).count()
    }

    pub fn index_of(&self, id: u16) -> Option<usize> {
        self.ids.iter().position(|&x| x == id)
    }

    fn side(&self, p: PlayerId, out: &mut [u8]) {
        let Some(player) = self.view.players.iter().find(|pl| pl.id == p) else { return };
        out[0] = (player.life + 20).clamp(0, 255) as u8;
        out[1] = bytes(player.library.len());
        out[2] = bytes(player.hand.len());
        out[3] = bytes(player.graveyard.len());
        let mut exile = 0;
        for o in self.view.objects.values() {
            if o.owner == p && o.zone == Zone::Exile {
                exile += 1;
            }
            if o.zone != Zone::Battlefield || o.controller != p {
                continue;
            }
            if is_type(o, CoreType::Land) {
                out[5] = out[5].saturating_add(1);
                if !o.tapped {
                    out[6] = out[6].saturating_add(1);
                    for (k, b) in BASICS.iter().enumerate() {
                        if o.name == *b || o.card_types.subtypes.iter().any(|s| s == &BASIC_TYPES[k]) {
                            out[12 + k] = out[12 + k].saturating_add(1);
                        }
                    }
                }
            }
            if is_type(o, CoreType::Creature) {
                let (pw, t) = (o.power(Reader::Outside).unwrap_or(0).max(0) as usize, o.toughness(Reader::Outside).unwrap_or(0).max(0) as usize);
                out[7] = out[7].saturating_add(1);
                out[9] = out[9].saturating_add(bytes(pw));
                out[10] = out[10].saturating_add(bytes(t));
                if !o.tapped {
                    out[8] = out[8].saturating_add(1);
                    out[11] = out[11].saturating_add(bytes(pw));
                }
                if o.summoning_sick {
                    out[23] = out[23].saturating_add(1);
                }
            }
            if is_type(o, CoreType::Artifact) {
                out[17] = out[17].saturating_add(1);
            }
            if is_type(o, CoreType::Enchantment) {
                out[18] = out[18].saturating_add(1);
            }
            if is_type(o, CoreType::Planeswalker) {
                out[19] = out[19].saturating_add(1);
                out[20] = out[20].saturating_add(bytes(o.loyalty(Reader::Outside).unwrap_or(0) as usize));
            }
        }
        out[4] = bytes(exile);
        out[21] = bytes(self.view.stack.iter().filter(|e| e.controller == p).count());
    }

    fn creatures(&self, p: PlayerId, out: &mut [u8]) {
        for (slot, o) in combat::creatures(&self.view, p).into_iter().take(CRE_SLOTS).enumerate() {
            let r = &mut out[slot * CRE..(slot + 1) * CRE];
            r[0] = (o.power(Reader::Outside).unwrap_or(0) + 1).clamp(0, 255) as u8;
            r[1] = (o.toughness(Reader::Outside).unwrap_or(0) + 1).clamp(0, 255) as u8;
            r[2] = u8::from(o.tapped);
            r[3] = bytes(o.damage_marked(Reader::Outside) as usize);
            r[4] = u8::from(o.summoning_sick);
            for k in &o.keywords {
                if let Some(i) = CREATURE_KW.iter().position(|w| *w == kw_head(k)) {
                    r[5 + i] = 1;
                }
            }
            r[13] = bytes(o.mana_cost.mana_value() as usize);
        }
    }

    fn opp(&self) -> PlayerId {
        PlayerId(1 - self.me.0.min(1))
    }

    fn lands_in_hand(&self) -> usize {
        self.view
            .players
            .iter()
            .find(|p| p.id == self.me)
            .map_or(0, |p| p.hand.iter().filter_map(|id| self.obj(*id)).filter(|o| is_type(o, CoreType::Land)).count())
    }

    fn group(action: &GameAction) -> usize {
        match action {
            GameAction::PassPriority => 0,
            GameAction::PlayLand { .. } => 1,
            GameAction::CastSpell { .. } => 2,
            GameAction::ActivateAbility { .. } => 3,
            GameAction::DeclareAttackers { .. } => 4,
            GameAction::DeclareBlockers { .. } => 5,
            GameAction::ChooseTarget { .. } | GameAction::SelectTargets { .. } => 6,
            GameAction::SelectCards { .. } => 7,
            GameAction::MulliganDecision { choice: MulliganChoice::Keep } => 8,
            GameAction::MulliganDecision { .. } => 9,
            GameAction::TapLandForMana { .. }
            | GameAction::ActivateManaSource { .. }
            | GameAction::SpendPoolMana { .. }
            | GameAction::UntapLandForMana { .. }
            | GameAction::UnspendPoolMana { .. }
            | GameAction::BackToManaPayment => 10,
            GameAction::CancelCast => 11,
            GameAction::ChooseOption { .. } | GameAction::SelectModes { .. } | GameAction::ChooseBranch { .. } => 12,
            _ => 13,
        }
    }

    pub(crate) fn primary(&self, action: &GameAction) -> Option<ObjectId> {
        match action {
            GameAction::PlayLand { object_id, .. } | GameAction::CastSpell { object_id, .. } => Some(*object_id),
            GameAction::ActivateAbility { source_id, .. } => Some(*source_id),
            GameAction::DeclareAttackers { attacks, .. } => attacks.first().map(|a| a.0),
            GameAction::DeclareBlockers { assignments } => assignments.first().map(|a| a.0),
            GameAction::ChooseTarget { target: Some(TargetRef::Object(id)) } => Some(*id),
            GameAction::SelectTargets { targets } => targets.iter().find_map(|t| match t {
                TargetRef::Object(id) => Some(*id),
                _ => None,
            }),
            GameAction::SelectCards { cards } => cards.first().copied(),
            _ => None,
        }
    }

    pub fn kind(&self) -> u8 {
        let mut kind = 0;
        for c in &self.candidates {
            kind = match &c.action {
                GameAction::DeclareAttackers { .. } => 1,
                GameAction::DeclareBlockers { .. } => 2,
                GameAction::MulliganDecision { .. } => 3,
                GameAction::ChooseTarget { .. } | GameAction::SelectTargets { .. } => 4,
                _ => continue,
            };
            break;
        }
        kind
    }
}

const BASIC_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// FNV-1a, 32 bits: the place of a question's name among the inputs.
pub const fn fnv(text: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    let (b, mut i) = (text.as_bytes(), 0);
    while i < b.len() {
        h = (h ^ b[i] as u32).wrapping_mul(0x0100_0193);
        i += 1;
    }
    h
}

impl Encoder for PlayDecision {
    fn entities() -> Option<std::sync::Arc<selfplay::game::Entities>> {
        static E: std::sync::OnceLock<std::sync::Arc<selfplay::game::Entities>> = std::sync::OnceLock::new();
        Some(E.get_or_init(|| ctx().entities(SLOTS, N_POS as u32, N_SEM as u32)).clone())
    }

    fn spec() -> Spec {
        let v = ctx().vocab.len();
        let mut obs_scale = vec![1.0 / 4.0; D_OBS];
        obs_scale[0] = 1.0 / 10.0;
        for side in [48, 72] {
            obs_scale[side] = 1.0 / 20.0; // life + 20
            obs_scale[side + 1] = 1.0 / 20.0; // library
            for k in [9, 10, 11, 20] {
                obs_scale[side + k] = 1.0 / 10.0;
            }
        }
        let mut action_scale = vec![1.0f32; D_ACT];
        action_scale[16..16 + CARD_F].copy_from_slice(&card_scale());
        for k in [56, 57, 58, 59, 64, 65, 67, 70, 71] {
            action_scale[k] = 1.0 / 6.0;
        }
        action_scale[66] = 1.0 / 16.0;
        obs_scale[LISTED_OBS..].copy_from_slice(&combat::encode_scale());
        action_scale[LISTED_ACT..ADVICE_AT].copy_from_slice(&combat::facts_scale());
        action_scale[ANSWER_AT..].copy_from_slice(&answers::scale());
        Spec {
            game: format!("mtg-play:{}", ctx().format.spec.label()),
            rules_version: 1,
            encoder_version: 1,
            max_players: 2,
            d_obs: D_OBS,
            obs_scale,
            d_hidden: D_HIDDEN,
            hidden_scale: vec![1.0 / 4.0; D_HIDDEN],
            n_actions: N_POS + v * N_SEM,
            score_scale: 1.0,
            aux_names: vec![],
            kind_names: ["priority", "attack", "block", "mulligan", "target"].map(String::from).to_vec(),
            action_groups: vec![],
            eval_opponent: "bot:heuristic".into(),
            n_sparse: v * SLOTS as usize,
            d_action: D_ACT,
            action_scale,
            action_flags: std::iter::once(("pass".to_string(), 0))
                .chain(Why::ALL.iter().map(|w| (format!("against_{}", w.name()), ADVICE_AT + *w as usize)))
                .collect(),
        }
    }

    fn legal(&self, out: &mut Vec<u16>) {
        out.extend(self.ids.iter().copied().filter(|&id| id != u16::MAX));
    }

    fn encode(&self, obs: &mut [u8]) {
        obs.fill(0);
        let v = &self.view;
        obs[0] = bytes(v.turn_number as usize);
        obs[1] = u8::from(v.active_player == self.me);
        obs[2] = u8::from(v.priority_player == self.me);
        let phase = format!("{:?}", v.phase);
        obs[3 + PHASES.iter().position(|p| *p == phase).unwrap_or(12)] = 1;
        let waiting = format!("{:?}", v.waiting_for);
        let head = waiting.split(['(', ' ', '{']).next().unwrap_or("");
        obs[16 + (fnv(head) % 32) as usize] = 1;
        self.side(self.me, &mut obs[48..48 + SIDE]);
        self.side(self.opp(), &mut obs[72..72 + SIDE]);
        self.creatures(self.me, &mut obs[96..96 + CRE * CRE_SLOTS]);
        self.creatures(self.opp(), &mut obs[264..264 + CRE * CRE_SLOTS]);
        obs[432] = bytes(v.stack.len());
        obs[433] = u8::from(v.stack.last().is_some_and(|e| e.controller == self.me));
        obs[434] = bytes(self.candidates.len());
        obs[435] = self.view.players.iter().find(|p| p.id == self.me).map_or(0, |p| bytes(p.library.len()));
        // Combat (bytes 436–441): who is attacking with how much, and blocks.
        // CR 508.1: creatures are attacking once declared; CR 509.1: blocking.
        // Opt-in (MTG_COMBAT_OBS=1): nets trained before these bytes existed
        // saw zeros here and have untrained weights on them.
        if let Some(c) = v.combat.as_ref().filter(|_| combat_obs()) {
            let mut att = [(0usize, 0i32); 2];
            for a in &c.attackers {
                if let Some(o) = self.obj(a.object_id) {
                    let side = usize::from(o.controller != self.me);
                    att[side].0 += 1;
                    att[side].1 += o.power(Reader::Outside).unwrap_or(0).max(0);
                }
            }
            obs[436] = bytes(att[0].0);
            obs[437] = bytes(att[0].1 as usize);
            obs[438] = bytes(att[1].0);
            obs[439] = bytes(att[1].1 as usize);
            let blocks = |mine: bool| c.blocker_to_attacker.keys().filter(|b| self.obj(**b).is_some_and(|o| (o.controller == self.me) == mine)).count();
            obs[440] = bytes(blocks(true));
            obs[441] = bytes(blocks(false));
        }
        if combat::in_steps(self.mode) {
            combat::encode(v, self.me, self.step.as_ref(), &mut obs[LISTED_OBS..]);
        }
    }

    fn encode_sparse(&self, out: &mut Vec<u32>) {
        let vocab = &ctx().vocab;
        let id = |name: &str, slot: u32| vocab.id(name) * SLOTS + slot;
        let me = self.me;
        let mut mine_outside_library: HashMap<&str, usize> = HashMap::new();
        if let Some(player) = self.view.players.iter().find(|p| p.id == me) {
            for oid in &player.hand {
                if let Some(o) = self.obj(*oid) {
                    out.push(id(&o.name, 0));
                }
            }
        }
        for o in self.view.objects.values() {
            if o.owner == me && o.zone != Zone::Library && !o.is_token {
                *mine_outside_library.entry(o.name.as_str()).or_default() += 1;
            }
            let mine = o.controller == me;
            let slot = match o.zone {
                Zone::Battlefield => match (mine, o.tapped) {
                    (true, false) => 1,
                    (true, true) => 2,
                    (false, false) => 5,
                    (false, true) => 6,
                },
                Zone::Graveyard => if o.owner == me { 3 } else { 7 },
                Zone::Exile => if o.owner == me { 4 } else { 8 },
                _ => continue,
            };
            out.push(id(&o.name, slot));
        }
        for e in &self.view.stack {
            if let Some(name) = self.name(e.source_id) {
                out.push(id(name, if e.controller == me { 9 } else { 10 }));
            }
        }
        // My library by deduction: my decklist minus my cards seen elsewhere.
        let mut left: HashMap<&str, usize> = HashMap::new();
        for c in self.deck.iter() {
            *left.entry(c.as_str()).or_default() += 1;
        }
        for (name, n) in left {
            let k = n.saturating_sub(mine_outside_library.get(name).copied().unwrap_or(0));
            out.extend(std::iter::repeat_n(id(name, 11), k));
        }
        out.extend(self.opp_seen.iter().map(|c| id(c, 12)));
    }

    fn encode_hidden(&self, out: &mut [u8]) {
        let vocab = &ctx().vocab;
        out.fill(0);
        out[0] = bytes(self.hidden_opp_hand.len());
        for c in &self.hidden_opp_hand {
            let f = vocab.feat(c);
            if f[13] > 0 {
                out[1] = out[1].saturating_add(1);
            } else {
                out[2] = out[2].saturating_add(f[0]);
                if f[10] > 0 {
                    out[3] = out[3].saturating_add(1);
                }
            }
        }
    }

    fn encode_hidden_sparse(&self, out: &mut Vec<u32>) {
        let vocab = &ctx().vocab;
        out.extend(self.hidden_opp_hand.iter().map(|c| vocab.id(c) * SLOTS + HIDDEN_SLOT));
    }

    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        let vocab = &ctx().vocab;
        let steps = self.step.as_ref().map(|d| (d, d.options()));
        for (k, &id) in legal.iter().enumerate() {
            let row = &mut out[k * D_ACT..(k + 1) * D_ACT];
            row.fill(0);
            let Some(i) = self.index_of(id) else { continue };
            let action = &self.candidates[i].action;
            row[Self::group(action)] = 1;
            let primary = match &steps {
                None => {
                    if combat::in_steps(self.mode) {
                        row[LISTED_ACT..ADVICE_AT].copy_from_slice(&combat::other_facts(&self.view, action));
                    }
                    self.primary(action)
                }
                Some((d, to)) => {
                    row[LISTED_ACT..ADVICE_AT].copy_from_slice(&d.facts(to[i]));
                    d.asked().filter(|_| matches!(to[i], To::Attack(_) | To::Block(_)))
                }
            };
            if let Some(o) = primary.and_then(|p| self.obj(p)) {
                row[16..16 + CARD_F].copy_from_slice(vocab.feat(&o.name));
                row[68] = u8::from(o.zone == Zone::Battlefield);
                row[69] = u8::from(o.controller == self.me);
            }
            match action {
                GameAction::DeclareAttackers { attacks, .. } => {
                    row[56] = bytes(attacks.len());
                    row[57] = bytes(attacks.len());
                    row[58] = bytes(attacks.iter().filter_map(|a| self.obj(a.0)).map(|o| o.power(Reader::Outside).unwrap_or(0).max(0) as usize).sum());
                }
                GameAction::DeclareBlockers { assignments } => {
                    row[56] = bytes(assignments.len());
                    row[59] = bytes(assignments.len());
                }
                GameAction::SelectCards { cards } => {
                    row[56] = bytes(cards.len());
                    if combat::in_steps(self.mode) && cards.len() > 1 {
                        // Describe the whole set, not its first card.
                        let feats: Vec<&[u8; CARD_F]> = cards.iter().filter_map(|c| self.name(*c)).map(|n| vocab.feat(n)).collect();
                        for (k, r) in row[16..16 + CARD_F].iter_mut().enumerate() {
                            let sum: usize = feats.iter().map(|f| f[k] as usize).sum();
                            *r = bytes((sum + feats.len() / 2) / feats.len().max(1));
                        }
                    }
                }
                _ => {}
            }
            let target = match action {
                GameAction::ChooseTarget { target: Some(t) } => Some(t),
                GameAction::SelectTargets { targets } => targets.first(),
                _ => None,
            };
            match target {
                Some(TargetRef::Player(p)) => row[if *p == self.me { 61 } else { 60 }] = 1,
                Some(TargetRef::Object(o)) => {
                    if let Some(o) = self.obj(*o) {
                        row[if o.controller == self.me { 63 } else { 62 }] = 1;
                        row[64] = (o.power(Reader::Outside).unwrap_or(0) + 1).clamp(0, 255) as u8;
                        row[65] = (o.toughness(Reader::Outside).unwrap_or(0) + 1).clamp(0, 255) as u8;
                    }
                }
                None => {}
            }
            if self.mode == combat::FLOOR {
                let named = match &steps {
                    None => action.related_object_ids(),
                    Some((d, to)) => d.asked().into_iter().chain(if let To::Block(a) = to[i] { Some(a) } else { None }).collect(),
                };
                row[ANSWER_AT..].copy_from_slice(&answers::answer(&self.view, self.me, action, &named, steps.is_some()));
            }
            if let (combat::FLOOR, Some(why)) = (self.mode, self.advice.get(i).copied().flatten()) {
                row[ADVICE_AT + why as usize] = 1;
            }
            row[66] = ((self.heuristic.get(i).copied().unwrap_or(0.0) + 8.0) * 4.0).clamp(0.0, 255.0) as u8;
            row[67] = bytes(self.lands_in_hand());
            row[70] = bytes(i);
            row[71] = bytes(self.candidates.len());
        }
    }
}

// ── the game ────────────────────────────────────────────────────────────────

#[derive(Clone)]
struct Pending {
    decision: PlayDecision,
    contract: AiDecisionContract,
    actor: PlayerId,
}

/// One game between two decks from the event bank (`MTG_EVENTS`).
#[derive(Clone)]
pub struct PlayGame {
    full: GameState,
    decks: [Arc<Vec<String>>; 2],
    pending: Option<Pending>,
    steps: usize,
    host_rng: ChaCha8Rng,
    over: bool,
    /// Candidates the engine refused (retried); for diagnostics.
    pub refused: u32,
    /// The last `apply` was refused (see `Game::last_refused`).
    last_refused: bool,
    /// Refusals not yet handed to the collector, as JSON lines.
    notes: Vec<String>,
    seed: u64,
    /// Seconds this game's own engine work has taken (its to_move/apply
    /// calls; games on a thread take turns, so wall time would count the
    /// others): past `mtg_room::game::max_game_secs()` it is stopped (a
    /// draw) and recorded.
    busy: f64,
    /// Seconds the floor spent judging: a player's thinking, not in `busy`.
    thinking: f64,
    /// Forced decisions applied without building a view (diagnostics).
    forced_skips: usize,
    guard: mtg_room::guard::CastGuard,
    /// Why the game stopped, when not by the rules (a `mtg_room::game::EndReason`
    /// kind, or "time_cap"); "" while running or after a normal end.
    end: &'static str,
    /// The player who took the first turn (CR 103.1: set when the d20
    /// winner's choice is applied).
    first: u8,
    /// Mulligans taken by each player.
    mulligans: [u8; 2],
    /// Each player's combat decisions, for `stats` (game length checks).
    combat: [Combat; 2],
    /// Per seat, how it declares combat (`combat::LISTED`, ...).
    modes: [u8; 2],
    /// The engine refused the declaration made in steps: ask from its list.
    list_next: bool,
    /// phase's AI, once it has played for a seat (`combat::PHASE`).
    phase: Option<Arc<PhaseAi>>,
    /// What the floor did for each seat in mode `combat::FLOOR`.
    floor: [FloorCount; 2],
}

/// One seat's floor over a game: decisions it judged, those it left open (two
/// or more options: the seat was asked), and per reason the decisions it
/// played itself and the options it struck.
#[derive(Clone, Default)]
struct FloorCount {
    judged: u32,
    open: u32,
    forced: HashMap<&'static str, u32>,
    struck: HashMap<&'static str, u32>,
}

/// phase's own AI as a player: "hard", with the opponent's hidden cards
/// resampled before every decision, as the room's `phase:hard:play=1`. That
/// agent stops a search after 1.5 s; here it has a minute, so that a busy
/// computer doesn't make it weaker.
struct PhaseAi {
    config: AiConfig,
    /// What it reads off both decks at the start of a game.
    session: Arc<AiSession>,
}

impl PhaseAi {
    fn new(state: &GameState) -> PhaseAi {
        let mut config = create_config(AiDifficulty::Hard, Platform::Native);
        config.search.determinization_samples = 1;
        // Not None: without a limit phase also simulates whole turns ahead
        // (`can_afford_projection`), which it never does under its own 1.5 s.
        config.search.time_budget_ms = Some(60_000);
        config.search.projection_min_budget_ms = u128::MAX;
        PhaseAi { config, session: AiSession::arc_from_game(state) }
    }
}

/// One player's combat over a game: creatures sent to attack, creatures
/// assigned to block, block declarations with a real choice (more than one
/// candidate), and how many of those declared no blockers.
#[derive(Clone, Copy, Default)]
struct Combat {
    attackers: u32,
    blockers: u32,
    block_choices: u32,
    no_blocks: u32,
    /// Instant-speed casts (instants and flash creatures) by when: on the
    /// caster's own turn with an empty stack, on the opponent's turn, or in
    /// response to something on the stack (stats only).
    instant_own: u32,
    instant_opp: u32,
    instant_response: u32,
    flash_own: u32,
    flash_opp: u32,
}

/// The decision's legal actions. While a spell's or ability's targets are
/// chosen, phase's `issue` tries every target on a copy of the game first (a
/// fifth of all search time). Here targets are listed unchecked instead: one
/// the engine then refuses is struck and the seat asked again, as for any
/// refusal. `MTG_CHECK_TARGETS=1` brings the check back.
fn issue(state: &GameState, owner: PlayerId, actor: PlayerId) -> AiDecisionContract {
    if !lists_unchecked(state) {
        return AiDecisionContract::issue(state, owner);
    }
    let state = &*ai_decision_state(state);
    let mut candidates = candidate_actions(state);
    candidates.retain(|c| c.metadata.semantic_owner.is_none_or(|o| o == owner) && BasicLegalityFilter.accept(state, c));
    candidates.sort_by(|a, b| a.action.cmp_stable(&b.action));
    AiDecisionContract { semantic_owner: owner, authorized_actor: actor, state_revision: state.state_revision, candidates }
}

fn lists_unchecked(state: &GameState) -> bool {
    static CHECK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    matches!(state.waiting_for, WaitingFor::TargetSelection { .. })
        && !*CHECK.get_or_init(|| std::env::var("MTG_CHECK_TARGETS").is_ok_and(|v| v == "1"))
}

/// Where an engine call was made, for the slow-call notes.
struct Site {
    turn: u32,
    objects: usize,
    stack: usize,
}

impl Site {
    fn of(state: &GameState) -> Site {
        Site { turn: state.turn_number, objects: state.objects.len(), stack: state.stack.len() }
    }
}

/// When an instant or a flash creature is cast, for the stats: on the caster's
/// own turn, and in response to something on the stack.
struct CastTiming {
    flash: bool,
    own: bool,
    response: bool,
}

impl CastTiming {
    fn of(state: &GameState, action: &GameAction, actor: PlayerId) -> Option<CastTiming> {
        let GameAction::CastSpell { object_id, .. } = action else { return None };
        let o = state.objects.get(object_id)?;
        let flash = is_type(o, CoreType::Creature) && o.keywords.iter().any(|k| matches!(k, engine::types::keywords::Keyword::Flash));
        (flash || is_type(o, CoreType::Instant)).then(|| CastTiming { flash, own: state.active_player == actor, response: !state.stack.is_empty() })
    }
}

/// Seconds the floor may think in one game before the game is stopped as a
/// draw, like the engine's own 5 s: very long games teach little, and one of
/// them keeps every other thread waiting at the end of an update.
/// `MTG_MAX_THINKING_SECS` overrides it.
fn max_thinking_secs() -> f64 {
    static CAP: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *CAP.get_or_init(|| std::env::var("MTG_MAX_THINKING_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(5.0))
}

impl PlayGame {
    pub fn with_decks(decks: [Arc<Vec<String>>; 2], seed: u64) -> PlayGame {
        let c = ctx();
        let full = mtg_room::game::start(&c.cards, [&decks[0][..], &decks[1][..]], seed);
        let first = full.active_player.0;
        PlayGame { full, decks, pending: None, steps: 0, host_rng: ChaCha8Rng::seed_from_u64(seed ^ 0x5A5A_0000_0000_0003), over: false, refused: 0, last_refused: false, notes: Vec::new(), seed, guard: Default::default(), busy: 0.0, thinking: 0.0, forced_skips: 0, end: "", first, mulligans: [0; 2], combat: Default::default(), modes: [combat::LISTED; 2], list_next: false, phase: None, floor: Default::default() }
    }

    /// For a seat in mode `combat::FLOOR`: strike what the floor strikes from
    /// the pending decision, or everything but what it plays. Its advice is
    /// written on the options (`PlayDecision::advice`): an input of the net,
    /// which is free to go against it.
    fn floor_check(&mut self) {
        let Some(p) = self.pending.as_mut() else { return };
        let seat = p.actor.0.min(1) as usize;
        if self.modes[seat] != combat::FLOOR {
            return;
        }
        let d = &mut p.decision;
        let live = |ids: &[u16]| ids.iter().filter(|&&x| x != u16::MAX).count();
        if live(&d.ids) < 2 {
            return;
        }
        let t = std::time::Instant::now();
        let v = crate::floor::judge_game(&self.full, d.me, &d.candidates, d.step.as_ref());
        // Not the game's own work: with it, long games of floor seats ran into
        // the time cap (4 to 8% of them, against 0.2% without the floor).
        let t = t.elapsed().as_secs_f64();
        self.busy -= t;
        self.thinking += t;
        d.advice = v.advice(d.candidates.len());
        let c = &mut self.floor[seat];
        c.judged += 1;
        if let Some((i, why)) = v.forced {
            if d.ids[i] != u16::MAX {
                *c.forced.entry(why.name()).or_default() += 1;
                for (k, id) in d.ids.iter_mut().enumerate() {
                    if k != i {
                        *id = u16::MAX;
                    }
                }
                return;
            }
        }
        let before = d.ids.clone();
        for &(i, why) in &v.struck {
            if d.ids[i] != u16::MAX {
                d.ids[i] = u16::MAX;
                *c.struck.entry(why.name()).or_default() += 1;
            }
        }
        if live(&d.ids) == 0 {
            d.ids = before;
        }
        if live(&d.ids) >= 2 {
            c.open += 1;
        }
    }

    /// What the floor would do at the pending decision, whatever the seat's mode.
    pub fn verdict(&self) -> crate::floor::Verdict {
        let d = self.decision();
        crate::floor::judge(&mtg_room::obs::sample_world(&self.full, d.me), d.me, &d.candidates, d.step.as_ref())
    }

    /// The world [`PlayGame::verdict`] judges in: the same each time it is asked for.
    pub fn world(&self) -> GameState {
        mtg_room::obs::sample_world(&self.full, self.decision().me)
    }

    /// Stop the game (scored as a draw unless it is over by the rules).
    /// Each such game leaves one note whose kind is `why`: `mtg/tools/model_tests.py`
    /// counts them. The two caps write theirs, with more in it, before they come here.
    fn stop(&mut self, why: &'static str) {
        self.over = true;
        if self.end.is_empty() {
            self.end = why;
            let by_the_rules = matches!(self.full.waiting_for, WaitingFor::GameOver { .. });
            if !by_the_rules && !matches!(why, "time_cap" | "object_cap") {
                let line = serde_json::json!({"kind": why, "seed": self.seed, "decisions": self.steps, "turn": self.full.turn_number});
                self.notes.push(line.to_string());
            }
        }
    }

    fn pending(&self) -> &Pending {
        self.pending.as_ref().expect("no decision pending")
    }

    /// The decision to make now (after `to_move` returned a seat).
    pub fn decision(&self) -> &PlayDecision {
        &self.pending().decision
    }

    /// Vocabulary ids of the next `n` cards of each library, top first: `me`'s
    /// then the opponent's, padded with 0. Hidden from both players.
    pub(crate) fn next_cards(&self, me: PlayerId, n: usize) -> Vec<u16> {
        let mut out = vec![0; 2 * n];
        for p in &self.full.players {
            let at = if p.id == me { 0 } else { n };
            for (k, id) in p.library.iter().take(n).enumerate() {
                out[at + k] = self.full.objects.get(id).map_or(0, |o| ctx().vocab.id(&o.name) as u16);
            }
        }
        out
    }

    fn to_move_inner(&mut self) -> Option<u8> {
        // A pending decision (possibly with refused candidates struck).
        if self.pending.is_some() {
            if let Some(seat) = self.forced_or_seat() {
                return Some(seat);
            }
            if self.over {
                return None;
            }
        }
        let players = [PlayerId(0), PlayerId(1)].into_iter().collect();
        loop {
            if self.over || matches!(self.full.waiting_for, WaitingFor::GameOver { .. }) || self.steps >= MAX_DECISIONS {
                if !self.over && self.steps >= MAX_DECISIONS && !matches!(self.full.waiting_for, WaitingFor::GameOver { .. }) {
                    self.stop("decision_cap");
                }
                self.over = true;
                return None;
            }
            let secs = self.busy;
            if secs > mtg_room::game::max_game_secs() || self.thinking > max_thinking_secs() {
                // An engine slow path (each action slower than the last): stop (a draw) and record it.
                let line = serde_json::json!({"kind": "time_cap", "seed": self.seed, "secs": secs, "thinking": self.thinking, "objects": self.full.objects.len(),
                    "decisions": self.steps, "turn": self.full.turn_number, "waiting": format!("{:.80}", format!("{:?}", self.full.waiting_for))});
                self.notes.push(line.to_string());
                self.stop("time_cap");
                return None;
            }
            if self.full.objects.len() > mtg_room::game::max_objects() {
                // A runaway token/copy loop: stop (a draw) and record it for the engine fixers.
                let line = serde_json::json!({"kind": "object_cap", "seed": self.seed, "objects": self.full.objects.len(),
                    "decisions": self.steps, "turn": self.full.turn_number});
                self.notes.push(line.to_string());
                self.stop("object_cap");
                return None;
            }
            let Some((owner, actor)) = eligible_ai_decision(&self.full, &players) else {
                if settle_headless_contest(&mut self.full, &players, &mut self.host_rng) {
                    continue;
                }
                self.stop("stuck"); // scored as a draw
                return None;
            };
            if self.modes[actor.0.min(1) as usize] == combat::PHASE && !self.list_next && self.phase_moves(owner, actor) {
                continue;
            }
            let t = std::time::Instant::now();
            let mut contract = issue(&self.full, owner, actor);
            if combat::in_steps(self.modes[actor.0.min(1) as usize]) && !contract.candidates.is_empty() {
                contract.candidates.extend(combat::more_splits(&self.full));
            }
            if t.elapsed().as_secs_f64() > SLOW_CALL_SECS {
                let waiting = format!("{:.120}", format!("{:?}", self.full.waiting_for));
                self.note_slow("issue", t, Site::of(&self.full), Some(waiting), None);
            }
            if contract.candidates.is_empty() {
                // As in the room: cancel a pending cast nothing can complete.
                if let Some(next) = self.guard.host_cancel(&self.full) {
                    let cancel = engine::types::actions::GameAction::CancelCast;
                    let mut r = mtg_room::refusal::Refusal::new("play", self.seed, &self.full, &cancel, "no candidates; the host cancelled the cast".into());
                    r.waiting = format!("NoCandidates {}", r.waiting);
                    r.engine = String::new();
                    if let Ok(line) = serde_json::to_string(&r) {
                        self.notes.push(line);
                    }
                    self.full = next;
                    self.steps += 1;
                    continue;
                }
                self.stop("stuck");
                return None;
            }
            // Casts cancelled at this very point are not offered again.
            let struck = self.guard.strikes(&self.full, &contract.candidates);
            if contract.candidates.len() - struck.len() == 1 {
                // Forced: applied at once and never shown to a seat, so skip
                // the (costly) hidden-information view and heuristic scores.
                let mut decision = PlayDecision::forced(actor, contract.candidates.clone(), Arc::clone(&self.decks[actor.0 as usize]));
                for i in struck {
                    decision.ids[i] = u16::MAX;
                }
                self.forced_skips += 1;
                self.pending = Some(Pending { decision, contract, actor });
                if let Some(seat) = self.forced_or_seat() {
                    return Some(seat);
                }
                if self.over {
                    return None;
                }
                continue;
            }
            let view = filter_state_for_viewer(&self.full, actor);
            let opp = PlayerId(1 - actor.0.min(1));
            let hidden: Vec<String> = self
                .full
                .players
                .iter()
                .find(|p| p.id == opp)
                .map(|p| p.hand.iter().filter_map(|id| self.full.objects.get(id)).map(|o| o.name.clone()).collect())
                .unwrap_or_default();
            let mut decision = PlayDecision::new(view, actor, contract.candidates.clone(), Arc::clone(&self.decks[actor.0 as usize]), Vec::new(), hidden);
            for i in struck {
                decision.ids[i] = u16::MAX;
            }
            // CR 508.1, 509.1: a declaration, the way this seat makes them.
            decision.mode = self.modes[actor.0.min(1) as usize];
            let listed = std::mem::take(&mut self.list_next) || owner != actor;
            let planned = if decision.mode == combat::PLANNED && !listed { combat::planned(&decision.view, actor) } else { None };
            if let Some(d) = (combat::in_steps(decision.mode) && !listed).then(|| Declaration::start(&decision.view, actor)).flatten() {
                decision.step_to(if decision.mode == combat::SETS { d.with_menu() } else { d });
            }
            self.pending = Some(Pending { decision, contract, actor });
            self.floor_check();
            if let Some(action) = planned {
                if self.submit(action, None) {
                    continue;
                }
                self.stop("rejected");
                return None;
            }
            if let Some(seat) = self.forced_or_seat() {
                return Some(seat);
            }
            if self.over {
                return None;
            }
        }
    }

    /// Let phase's AI make this decision. False if it has no answer; one the
    /// engine refuses is asked from the list next (`submit`).
    fn phase_moves(&mut self, owner: PlayerId, actor: PlayerId) -> bool {
        let mut contract = AiDecisionContract::issue(&self.full, owner);
        if contract.candidates.is_empty() {
            return false;
        }
        let t = std::time::Instant::now();
        let ai = Arc::clone(self.phase.get_or_insert_with(|| Arc::new(PhaseAi::new(&self.full))));
        let mut rng = ChaCha8Rng::seed_from_u64(self.seed ^ 0xA5A5_0000_0000_0001 ^ (self.steps as u64) << 32);
        let mut worlds = rand_chacha::ChaCha20Rng::seed_from_u64(rng.random());
        let seen = determinize_opponents(&self.full, actor, &mut worlds);
        let action = phase_ai::search::choose_action_with_issued_contract(&seen, &ai.config, &mut rng, &ai.session, &contract);
        // Its thinking is not the game's own work (`busy`).
        self.busy -= t.elapsed().as_secs_f64();
        let Some(action) = action else { return false };
        if !contract.candidates.iter().any(|c| c.action == action) {
            // As in the room: a declaration of its own is checked by the engine alone.
            let metadata = ActionMetadata::for_actor(Some(actor), TacticalClass::Utility);
            contract.candidates.push(CandidateAction { action: action.clone(), metadata });
        }
        let decision = PlayDecision::forced(actor, contract.candidates.clone(), Arc::clone(&self.decks[actor.0 as usize]));
        self.pending = Some(Pending { decision, contract, actor });
        self.submit(action, None)
    }

    /// Record an engine call that took longer than `SLOW_CALL_SECS` (the
    /// seed and decision reproduce it; the engine fixers work from these).
    fn note_slow(&mut self, call: &str, t: std::time::Instant, before: Site, waiting: Option<String>, action: Option<&GameAction>) {
        let secs = t.elapsed().as_secs_f64();
        if secs <= SLOW_CALL_SECS {
            return;
        }
        let line = serde_json::json!({"kind": "slow_call", "call": call, "seed": self.seed, "secs": secs, "decision": self.steps,
            "turn": before.turn, "objects": before.objects, "stack": before.stack, "waiting": waiting,
            "action": action.map(|a| format!("{:.200}", format!("{a:?}")))});
        self.notes.push(line.to_string());
    }

    /// Take candidate `i` of the pending decision. Returns false only when the
    /// game cannot continue.
    fn apply_index(&mut self, i: usize) -> bool {
        let p = self.pending.as_mut().expect("no decision pending");
        let Some(step) = &p.decision.step else {
            let action = p.contract.candidates[i].action.clone();
            return self.submit(action, Some(i));
        };
        let mut d = step.clone();
        if d.choose(i) {
            p.decision.step_to(d);
            self.floor_check();
            return true;
        }
        let action = d.finish(&self.full);
        self.submit(action, None)
    }

    /// Hand `action` to the engine: candidate `i` of its list, or a declaration
    /// made without the list. If the engine refuses it (phase sometimes offers
    /// a candidate it then rejects, and `issue` lists targets unchecked), it
    /// has restored the state; the candidate is struck from the pending
    /// decision, or the list offered for once, and the same seat decides again.
    fn submit(&mut self, action: GameAction, i: Option<usize>) -> bool {
        let p = self.pending.as_ref().expect("no decision pending");
        // A state is large: copy it only for the actions whose start the guard keeps.
        let before = CastGuard::needs_before(&self.full, &action).then(|| Arc::new(self.full.clone()));
        let forced = p.decision.ids.iter().filter(|&&x| x != u16::MAX).count() == 1;
        let actor = p.actor.0.min(1) as usize;
        let choices = p.contract.candidates.len();
        let cast = CastTiming::of(&self.full, &action, p.actor);
        let site = Site::of(&self.full);
        self.steps += 1;
        let t = std::time::Instant::now();
        let applied = apply_ai_action_proposal_undisplayed(&mut self.full, &p.contract, p.actor, action.clone(), 0);
        self.note_slow("apply", t, site, None, Some(&action));
        match applied {
            AiProposalApplication::AppliedAction { .. } | AiProposalApplication::AppliedStackPass { .. } => {
                if let Some(cast) = cast {
                    let c = &mut self.combat[actor];
                    match cast {
                        CastTiming { flash: true, own: true, .. } => c.flash_own += 1,
                        CastTiming { flash: true, .. } => c.flash_opp += 1,
                        CastTiming { response: true, .. } => c.instant_response += 1,
                        CastTiming { own: true, .. } => c.instant_own += 1,
                        _ => c.instant_opp += 1,
                    }
                }
                match &action {
                    GameAction::MulliganDecision { choice } if !matches!(choice, MulliganChoice::Keep) => {
                        self.mulligans[actor] = self.mulligans[actor].saturating_add(1);
                    }
                    // CR 103.1: the d20 winner names who takes the first turn
                    // (until then the engine's active player is just seat 0).
                    GameAction::ChooseStartingPlayer { player } => self.first = player.0,
                    GameAction::DeclareAttackers { attacks, .. } => self.combat[actor].attackers += attacks.len() as u32,
                    GameAction::DeclareBlockers { assignments } => {
                        let c = &mut self.combat[actor];
                        c.blockers += assignments.len() as u32;
                        if choices > 1 {
                            c.block_choices += 1;
                            c.no_blocks += assignments.is_empty() as u32;
                        }
                    }
                    _ => {}
                }
                self.pending = None;
                if let Some(note) = self.guard.applied(before, &action, &self.full, forced, "play", self.seed) {
                    if let Ok(line) = serde_json::to_string(&note) {
                        self.notes.push(line);
                    }
                }
                true
            }
            AiProposalApplication::Stale => false,
            AiProposalApplication::Rejected { rejection } => {
                let unchecked = lists_unchecked(&self.full);
                if !unchecked {
                    let note = mtg_room::refusal::Refusal::new("play", self.seed, &self.full, &action, mtg_room::game::short_debug(&rejection));
                    if let Ok(line) = serde_json::to_string(&note) {
                        self.notes.push(line);
                    }
                }
                self.refused += 1;
                let Some(i) = i else {
                    self.pending = None;
                    self.list_next = true;
                    return true;
                };
                let p = self.pending.as_mut().expect("pending");
                p.contract.state_revision = self.full.state_revision;
                p.decision.ids[i] = u16::MAX;
                p.decision.ids.iter().any(|&x| x != u16::MAX)
            }
        }
    }

    /// After setting a pending decision: apply it if forced (one candidate
    /// left), else return the seat to decide. None when it was forced (or
    /// the game cannot go on; then `over` is set).
    fn forced_or_seat(&mut self) -> Option<u8> {
        loop {
            let p = self.pending.as_ref()?;
            let offered: Vec<usize> = (0..p.decision.ids.len()).filter(|&i| p.decision.ids[i] != u16::MAX).collect();
            match offered.len() {
                0 => {
                    self.stop("rejected");
                    return None;
                }
                1 => {
                    if !self.apply_index(offered[0]) {
                        self.stop("rejected");
                        return None;
                    }
                }
                _ => return Some(p.actor.0),
            }
        }
    }

    pub fn winner(&self) -> Option<u8> {
        match &self.full.waiting_for {
            WaitingFor::GameOver { winner } => winner.map(|w| w.0),
            _ => None,
        }
    }
}

impl Game for PlayGame {
    fn entities() -> Option<std::sync::Arc<selfplay::game::Entities>> {
        <PlayDecision as Encoder>::entities()
    }

    fn spec() -> Spec {
        PlayDecision::spec()
    }

    fn built_from() -> Option<serde_json::Value> {
        Some(crate::built::json(crate::built::LINE))
    }

    fn new(_n: u8, deal: u64) -> Self {
        let decks = &ctx().decks;
        assert!(decks.len() >= 2, "the play layer needs decks: set MTG_EVENTS to room event files");
        let n = decks.len() as u64;
        let a = deal % n;
        let b = (a + 1 + (deal / n) % (n - 1)) % n;
        PlayGame::with_decks([Arc::new(decks[a as usize].clone()), Arc::new(decks[b as usize].clone())], deal)
    }

    fn n_players(&self) -> u8 {
        2
    }

    fn set_mode(&mut self, seat: u8, mode: u8) {
        self.modes[seat as usize] = mode;
    }

    fn to_move(&mut self) -> Option<u8> {
        let t = std::time::Instant::now();
        let r = self.to_move_inner();
        self.busy += t.elapsed().as_secs_f64();
        r
    }

    fn apply(&mut self, action: u16) {
        let t = std::time::Instant::now();
        let i = self.pending().decision.index_of(action).expect("illegal action id");
        let before = self.refused;
        if !self.apply_index(i) {
            self.stop("rejected");
        }
        self.last_refused = self.refused > before && !self.over;
        self.busy += t.elapsed().as_secs_f64();
    }


    fn legal(&self, out: &mut Vec<u16>) {
        self.pending().decision.legal(out)
    }

    fn mover(&self) -> Option<u8> {
        self.pending.as_ref().map(|p| p.actor.0)
    }

    fn last_refused(&self) -> bool {
        self.last_refused
    }

    fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    fn encode(&self, obs: &mut [u8]) {
        self.pending().decision.encode(obs)
    }

    fn encode_hidden(&self, out: &mut [u8]) {
        self.pending().decision.encode_hidden(out)
    }

    fn encode_sparse(&self, out: &mut Vec<u32>) {
        self.pending().decision.encode_sparse(out)
    }

    fn encode_hidden_sparse(&self, out: &mut Vec<u32>) {
        self.pending().decision.encode_hidden_sparse(out)
    }

    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        self.pending().decision.action_features(legal, out)
    }

    fn baseline(&self, out: &mut [f32]) {
        out.fill(0.0)
    }

    fn decision_kind(&self) -> u8 {
        self.pending().decision.kind()
    }

    fn scores(&self) -> Vec<f32> {
        match self.winner() {
            Some(0) => vec![1.0, -1.0],
            Some(1) => vec![-1.0, 1.0],
            _ => vec![0.0, 0.0],
        }
    }

    fn aux(&self, _seat: u8, _out: &mut [f32]) {}

    /// A copy consistent with what `observer` knows: every opponent's hidden
    /// cards (hand, library) resampled by phase's `determinize_opponents`
    /// (CR 400.2: hand and library are hidden zones), and the observer's own
    /// library shuffled, since its order is hidden from its owner too
    /// (CR 401.2). The opponent's cards come from their real decklist, as if
    /// both players had shown their decks, or with `MTG_GUESS_DECKS=N` from a
    /// guess (`crate::guess`). The pending decision is rebuilt on the copy,
    /// with the part of a declaration already made.
    fn determinize(&self, observer: u8, rng: &mut SmallRng) -> Self {
        use rand08::Rng as _;
        use rand::seq::SliceRandom;
        let me = PlayerId(observer);
        let mut r = rand_chacha::ChaCha20Rng::seed_from_u64(rng.gen::<u64>());
        let mut decks = self.decks.clone();
        let guess = self.pending.as_ref().filter(|p| p.actor == me).and_then(|p| {
            let opp = PlayerId(1 - observer.min(1));
            crate::guess::deck(&p.decision.view, opp, &self.decks[opp.0 as usize], &mut r).map(|d| (opp, d))
        });
        let mut full = match guess {
            None => determinize_opponents(&self.full, me, &mut r),
            Some((opp, deck)) => {
                let mut copy = self.full.clone();
                if let Some(pool) = copy.deck_pools.iter_mut().find(|p| p.player == opp) {
                    pool.current_main = Arc::new(crate::guess::entries(&deck));
                }
                decks[opp.0 as usize] = Arc::new(deck);
                determinize_opponents(&copy, me, &mut r)
            }
        };
        // The real game's coming coin flips and random picks are hidden too.
        full.rng_seed = r.random();
        full.rng = GameRng::seed_from_u64(full.rng_seed);
        if let Some(p) = full.players.iter_mut().find(|p| p.id == me) {
            let mut lib: Vec<_> = p.library.iter().copied().collect();
            lib.shuffle(&mut r);
            p.library = lib.into_iter().collect();
        }
        let mut g = PlayGame {
            full,
            decks,
            pending: None,
            host_rng: ChaCha8Rng::seed_from_u64(rng.gen::<u64>()),
            notes: Vec::new(),
            guard: self.guard.clone(),
            list_next: self.pending.as_ref().is_some_and(|p| p.decision.step.is_none()),
            phase: self.phase.clone(),
            floor: self.floor.clone(),
            ..*self
        };
        if let Some(p) = &self.pending {
            g.to_move_inner();
            if let (Some(d), Some(q)) = (&p.decision.step, &mut g.pending) {
                q.decision.step_to(d.clone());
            }
            g.floor_check();
        }
        g
    }

    fn action_name(&self, action: u16) -> String {
        let d = &self.pending().decision;
        let Some(i) = d.index_of(action) else { return format!("#{action}") };
        let Some(step) = &d.step else { return mtg_room::trace::describe(&d.view, &d.candidates[i].action) };
        let name = |id: ObjectId| d.name(id).unwrap_or("?");
        let x = step.asked().map_or("?", name);
        match step.options()[i] {
            To::Stay if step.is_block() => format!("{x} doesn't block"),
            To::Stay => format!("{x} stays home"),
            To::Attack(AttackTarget::Player(_)) => format!("{x} attacks"),
            To::Attack(AttackTarget::Planeswalker(t) | AttackTarget::Battle(t)) => format!("{x} attacks {}", name(t)),
            To::Block(a) => format!("{x} blocks {}", name(a)),
            To::Steps => "attack one at a time".to_string(),
            To::Set(slot) => format!("attack set {slot}: {} attackers", if let GameAction::DeclareAttackers { attacks, .. } = &d.candidates[i].action { attacks.len() } else { 0 }),
        }
    }

    fn phase(&self) -> u32 {
        self.full.turn_number
    }

    /// Turns, who was on the play, the winner (null: a draw or a stopped
    /// game), how it ended ("game_over" by the rules, else a
    /// `mtg_room::game::EndReason` kind or "time_cap"), each player's deck
    /// colours, mulligans and final life, refused candidates and decisions,
    /// and each player's combat: attackers sent, blockers assigned, block
    /// declarations with a choice and how many of those blocked nothing.
    fn stats(&self) -> Option<serde_json::Value> {
        let model = &ctx().model;
        let over = matches!(self.full.waiting_for, WaitingFor::GameOver { .. });
        let end = if over { "game_over" } else if self.end.is_empty() { "unknown" } else { self.end };
        let colors: Vec<String> =
            self.decks.iter().map(|d| crate::ctx::color_letters(d.iter().fold(0u8, |m, c| m | model.colors(c)))).collect();
        let life: Vec<i32> = (0..2u8).map(|p| self.full.players.iter().find(|pl| pl.id.0 == p).map_or(0, |pl| pl.life)).collect();
        Some(serde_json::json!({
            "turns": self.full.turn_number,
            "first": self.first,
            "winner": self.winner(),
            "end": end,
            "colors": colors,
            "mulligans": self.mulligans,
            "life": life,
            "refused": self.refused,
            "decisions": self.steps,
            "attackers": self.combat.map(|c| c.attackers),
            "blockers": self.combat.map(|c| c.blockers),
            "block_choices": self.combat.map(|c| c.block_choices),
            "no_blocks": self.combat.map(|c| c.no_blocks),
            "instant_own": self.combat.map(|c| c.instant_own),
            "instant_opp": self.combat.map(|c| c.instant_opp),
            "instant_response": self.combat.map(|c| c.instant_response),
            "flash_own": self.combat.map(|c| c.flash_own),
            "flash_opp": self.combat.map(|c| c.flash_opp),
            "floor": self.floor.iter().map(|f| serde_json::json!({"judged": f.judged, "open": f.open, "forced": f.forced, "struck": f.struck})).collect::<Vec<_>>(),
        }))
    }

    fn bot(name: &str) -> Option<BotFn<Self>> {
        match name {
            // phase's AI decides inside the game; the list is for what it leaves.
            "heuristic" | "phase" | "floor" => Some(heuristic_bot),
            "floor_random" => Some(random_bot),
            _ => None,
        }
    }

    fn bot_mode(name: &str) -> u8 {
        match name {
            "phase" => combat::PHASE,
            "floor" | "floor_random" => combat::FLOOR,
            _ => combat::LISTED,
        }
    }
}

/// Uniformly at random among the legal actions (after the floor, for `floor_random`).
fn random_bot(_g: &PlayGame, legal: &[u16], rng: &mut SmallRng) -> usize {
    use rand08::Rng as _;
    rng.gen_range(0..legal.len())
}

fn heuristic_bot(g: &PlayGame, legal: &[u16], _rng: &mut SmallRng) -> usize {
    let p = g.pending();
    let d = &p.decision;
    // CR 103.1: the d20 winner chooses who starts; play first, as nearly every
    // human does (the scores tie here, and the earliest candidate is seat 0,
    // so without this the bot as seat 1 would always choose to draw).
    if let Some(k) = (0..legal.len()).find(|&k| {
        d.index_of(legal[k]).and_then(|i| p.contract.candidates.get(i)).is_some_and(|c| matches!(c.action,
            GameAction::ChooseStartingPlayer { player } if player == p.actor))
    }) {
        return k;
    }
    (0..legal.len())
        .max_by(|&a, &b| {
            let s = |k: usize| d.index_of(legal[k]).map_or(f32::MIN, |i| d.heuristic[i]);
            s(a).total_cmp(&s(b)).then(b.cmp(&a)) // ties: earliest
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand08::SeedableRng as _;

    /// Names of `p`'s cards in hand and library, or everywhere else.
    fn cards(state: &GameState, p: PlayerId, hidden: bool) -> Vec<String> {
        let mut out: Vec<String> = state
            .objects
            .values()
            .filter(|o| o.owner == p && o.is_represented_by_a_card() && matches!(o.zone, Zone::Hand | Zone::Library) == hidden)
            .map(|o| o.name.clone())
            .collect();
        out.sort();
        out
    }

    /// Needs the card data and decks:
    /// `MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=DECKS [MTG_GUESS_DECKS=300] cargo test -p mtg-ai -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn imagined_worlds_keep_what_is_seen_and_deal_the_rest_anew() {
        let guessing = std::env::var("MTG_GUESS_DECKS").is_ok_and(|v| v != "0");
        let mut rng = SmallRng::seed_from_u64(7);
        let (mut worlds, mut right, mut dealt) = (0, 0, 0);
        for deal in 0..12u64 {
            let mut g = PlayGame::new(2, deal * 7919 + 1);
            let mut n = 0;
            while let Some(seat) = g.to_move() {
                let (me, opp) = (PlayerId(seat), PlayerId(1 - seat));
                let mut legal = Vec::new();
                g.legal(&mut legal);
                if n % 5 == 4 {
                    let w = g.determinize(seat, &mut rng);
                    worlds += 1;
                    for p in [me, opp] {
                        assert_eq!(cards(&g.full, p, false), cards(&w.full, p, false), "cards in public zones");
                        assert_eq!(cards(&g.full, p, true).len(), cards(&w.full, p, true).len(), "hidden cards");
                    }
                    assert_eq!(cards(&g.full, me, true), cards(&w.full, me, true), "my own cards");
                    let mut again = Vec::new();
                    w.legal(&mut again);
                    assert_eq!(legal, again, "the same decision");
                    assert_ne!(g.full.rng_seed, w.full.rng_seed);
                    let mut real = cards(&g.full, opp, true);
                    let guess = cards(&w.full, opp, true);
                    assert!(guess.iter().all(|c| ctx().vocab.id(c) != 0), "every card is a real one");
                    if !guessing {
                        assert_eq!(real, guess, "dealt from the real list");
                    }
                    dealt += guess.len();
                    for c in guess {
                        if let Some(i) = real.iter().position(|r| *r == c) {
                            real.swap_remove(i);
                            right += 1;
                        }
                    }
                }
                let k = heuristic_bot(&g, &legal, &mut rng);
                g.apply(legal[k]);
                n += 1;
            }
        }
        println!("{worlds} worlds; {:.0}% of the opponent's hidden cards are the real ones", 100.0 * right as f64 / dealt as f64);
        assert!(worlds > 100);
    }
}

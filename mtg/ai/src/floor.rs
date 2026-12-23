//! The floor: what follows from the rules of the game alone (**facts**), and
//! advice a competent player would give (**leans**). Everything else is a real
//! decision, left to whoever plays the seat (a net, search, or a simple default).
//!
//! At each decision [`judge`] looks at what the seat sees and returns a
//! [`Verdict`]: candidates it strikes, or one it plays outright, for facts;
//! candidates it leans against, for everything that is only nearly always
//! right. Each has a reason ([`Why`]). A net in the room (`+floor`) can't
//! choose what is struck; what is leaned against loses [`Why::lean`] from its
//! log-odds, so a net that is sure enough overrules it. The `floor` agent,
//! with no net to be sure, follows the advice. The model trained on the floor
//! (mode `combat::FLOOR`) gets the facts as here, and the advice as an input
//! per option (`play.rs`, `ADVICE_AT`), with nothing taken off: it learns
//! what each piece of advice is worth.
//!
//! The rules. Facts: does nothing; loses now; and wins now, lethal attack and survive
//! while nobody can answer (no card, no ability, no rule of its
//! own on a permanent: [`can_answer`], [`by_numbers`]), else they lean, as all
//! the others do:
//! - **Start**: play first (CR 103.1); keep a 7-card hand with 2 to 5 lands,
//!   any hand that will be 5 cards or fewer, else mulligan (CR 103.5: 7 are
//!   drawn each time, and one put back per mulligan taken).
//! - **Wins now**: a spell or ability that wins the game on resolution (on
//!   the seat's view, every choice along the way explored) is played; a
//!   target that wins is chosen.
//! - **Idle steps**: in upkeep and draw steps, and in the seat's own end step
//!   and cleanup, with an empty stack, pass (CR 503, 504, 513: nothing to do
//!   there that can't be done better later).
//! - **Land**: in the seat's own main phase with an empty stack and a land
//!   drop left, play a land first (CR 305.2). If the lands in hand differ, which
//!   one is still the seat's decision; so is a land's other use in hand
//!   (cycling), and playing the land on the back of a spell is never forced.
//! - **Does nothing**: a spell or ability that, every way it can resolve,
//!   changes nothing but its cost is struck (`timing.rs` fingerprint, and what
//!   that leaves out: see [`Start::effect`]).
//! - **Harmful**: one whose best outcome leaves the seat worse off than
//!   passing (by [`Start::score`]: creatures' power and toughness left, other
//!   permanents, life, and cards and lands gained) with nothing gained for it,
//!   or a trade that loses more than [`TRADE`] outside a fight, is struck, if
//!   every way it can go was looked at; so is such a target or answer to an
//!   offer while another isn't.
//! - **LandColour**: of two different lands, one that leaves fewer different
//!   spells castable this turn is struck.
//!   Modes, X, optional costs and optional effects (up to 12 options) are
//!   judged as targets are. Cancelling a cast is always the seat's to do:
//!   `CastGuard` stops the loop of casting and cancelling.
//! - **Unused mana**: in the seat's own second main phase with an empty stack,
//!   passing is struck while a sorcery-speed permanent that adds to
//!   the board is castable and the seat has nothing it could do at instant
//!   speed instead.
//! - **Lethal attack**: if every creature that can attack the player doing so
//!   is lethal however the defender blocks (lifelink blockers included), each
//!   attacks the player.
//! - **Swing back**: an attack that lets the opponent's counter-attack kill
//!   the seat, when staying home would not, is struck.
//! - **Survive**: a block step option after which no blocks can keep the seat
//!   alive is struck while one exists that can.
//!
//! - **Free block, free attack, lost attacker, needless chump**: advice from
//!   one fight's numbers ([`Declaration::free_block`] and the three next to
//!   it): block when the blocker survives; attack with what nothing can block
//!   if the counter-attack is no worse; don't attack with a creature every
//!   blocker kills for nothing; don't chump at 10 life or more.
//!
//! - **Small target**: advice, when every target on offer is a creature of the
//!   opponent's, against all but the biggest.
//!
//! - **Loses now**: an option (passing, most often) after which every line
//!   loses, even against an opponent who only passes from here, is struck
//!   while another may not ([`crate::doom`]). It also makes a fact of
//!   **survive** where the numbers alone can't.
//!
//! Hidden information is not modelled: the rules read the board the seat sees.

use std::collections::HashMap;
use std::sync::Arc;

use engine::ai_support::{candidate_actions, legal_actions, CandidateAction};
use engine::game::combat::AttackTarget;
use engine::game::engine::apply_as_current_for_simulation;
use engine::game::object_reads::Reader;
use engine::types::actions::{GameAction, MulliganChoice};
use engine::types::card_type::CoreType;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::keywords::Keyword;
use engine::types::phase::Phase;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use mtg_room::agent::{Agent, Built, Decided};
use mtg_room::cards::CardPool;
use mtg_room::heuristic::HeuristicAgent;
use mtg_room::obs::{BuildObs, PickObs, PlayObs};
use mtg_room::timing::{fingerprint, Fingerprint};
use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::combat::{Declaration, To};
use crate::doom::{doomed, Options};

/// Why the floor struck or played a candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Why {
    First,
    Mulligan,
    Keep,
    Wins,
    Idle,
    Land,
    LandFirst,
    LandColour,
    Nothing,
    Harmful,
    Unused,
    Lethal,
    SwingBack,
    Survive,
    Loses,
    FreeBlock,
    FreeAttack,
    LostAttacker,
    NeedlessChump,
    SmallTarget,
}

impl Why {
    pub const ALL: [Why; 20] = [
        Why::First, Why::Mulligan, Why::Keep, Why::Wins, Why::Idle, Why::Land, Why::LandFirst, Why::LandColour, Why::Nothing, Why::Harmful,
        Why::Unused, Why::Lethal, Why::SwingBack, Why::Survive, Why::Loses,
        Why::FreeBlock, Why::FreeAttack, Why::LostAttacker, Why::NeedlessChump, Why::SmallTarget,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Why::First => "play_first",
            Why::Mulligan => "mulligan",
            Why::Keep => "keep",
            Why::Wins => "wins_now",
            Why::Idle => "idle_step",
            Why::Land => "land",
            Why::LandFirst => "land_first",
            Why::LandColour => "land_colour",
            Why::Nothing => "does_nothing",
            Why::Harmful => "harmful",
            Why::Unused => "unused_mana",
            Why::Lethal => "lethal_attack",
            Why::SwingBack => "swing_back",
            Why::Survive => "survive",
            Why::Loses => "loses_now",
            Why::FreeBlock => "free_block",
            Why::FreeAttack => "free_attack",
            Why::LostAttacker => "lost_attacker",
            Why::NeedlessChump => "needless_chump",
            Why::SmallTarget => "small_target",
        }
    }

    /// What an option leaned against loses in log-odds: 3 is "unless you are
    /// 20 times surer". Mana may well be kept for a reason, so that is 1. From
    /// experiments/2026-12-22-floor-overrule-playouts.
    pub fn lean(self) -> f32 {
        // The four from the numbers of one fight (experiments/2026-12-22-mtg-floor-combat-advice) are soft too.
        if matches!(self, Why::Unused | Why::FreeBlock | Why::FreeAttack | Why::LostAttacker | Why::NeedlessChump | Why::SmallTarget) { 1.0 } else { 3.0 }
    }
}

/// What the floor does at one decision.
#[derive(Clone, Debug, Default)]
pub struct Verdict {
    /// Candidates the seat may not choose.
    pub struck: Vec<(usize, Why)>,
    /// The candidate the floor plays.
    pub forced: Option<(usize, Why)>,
    /// Candidates advised against, which the seat may still choose.
    pub leans: Vec<(usize, Why)>,
}

impl Verdict {
    /// Strike option `i` (the first reason given stands).
    pub fn strike(&mut self, i: usize, why: Why) {
        if !self.struck.iter().any(|s| s.0 == i) {
            self.struck.push((i, why));
        }
    }

    /// Play option `i`.
    pub fn force(&mut self, i: usize, why: Why) {
        self.forced = Some((i, why));
    }

    /// Advise against option `i` (the first reason given stands).
    pub fn lean(&mut self, i: usize, why: Why) {
        if !self.leans.iter().any(|s| s.0 == i) {
            self.leans.push((i, why));
        }
    }

    /// Lean against everything but `i`.
    pub fn prefer(&mut self, i: usize, n: usize, why: Why) {
        (0..n).filter(|k| *k != i).for_each(|k| self.lean(k, why));
    }

    /// Per candidate, what to take off its log-odds.
    pub fn penalties(&self, n: usize) -> Vec<f32> {
        let mut p = vec![0.0; n];
        for &(i, why) in &self.leans {
            p[i] = why.lean();
        }
        p
    }

    /// Per candidate, the reason it is advised against.
    pub fn advice(&self, n: usize) -> Vec<Option<Why>> {
        let mut out = vec![None; n];
        for &(i, why) in &self.leans {
            out[i] = Some(why);
        }
        out
    }

    /// The candidates left if the advice is followed as well.
    pub fn follow(&self, n: usize) -> Vec<usize> {
        let allowed = self.allowed(n);
        let free: Vec<usize> = allowed.iter().copied().filter(|i| !self.leans.iter().any(|l| l.0 == *i)).collect();
        if free.is_empty() { allowed } else { free }
    }

    pub fn is_struck(&self, i: usize) -> bool {
        self.struck.iter().any(|s| s.0 == i)
    }

    /// The candidates left to choose from (one if the floor plays it).
    pub fn allowed(&self, n: usize) -> Vec<usize> {
        match self.forced {
            Some((i, _)) => vec![i],
            None => (0..n).filter(|i| !self.is_struck(*i)).collect(),
        }
    }

    /// What the floor has against candidate `i` (or for it, if it plays it).
    pub fn why(&self, i: usize) -> Option<(bool, Why)> {
        if let Some((f, w)) = self.forced {
            return Some((f == i, w));
        }
        self.struck.iter().chain(&self.leans).find(|s| s.0 == i).map(|s| (false, s.1))
    }
}

fn other(p: PlayerId) -> PlayerId {
    PlayerId(1 - p.0.min(1))
}

fn has(o: &engine::game::game_object::GameObject, t: CoreType) -> bool {
    o.card_types.core_types.contains(&t)
}

/// How well `me` stands on this board, in rough points: each creature's power
/// plus toughness left, 2 per other nonland permanent, 1 per land, half a
/// point per life point of difference. Mine count for, theirs against. A won
/// game is +1e6, a lost one -1e6. Cards are not counted here but in
/// [`Start::score`], which knows what was there before.
pub fn value(s: &GameState, me: PlayerId) -> f32 {
    if let WaitingFor::GameOver { winner } = &s.waiting_for {
        return match winner {
            Some(w) if *w == me => 1e6,
            Some(_) => -1e6,
            None => 0.0,
        };
    }
    let mut v = 0.0;
    for o in s.objects.values() {
        if o.zone != Zone::Battlefield {
            continue;
        }
        let sign = if o.controller == me { 1.0 } else { -1.0 };
        let w = if has(o, CoreType::Creature) {
            let p = o.power(Reader::Outside).unwrap_or(0).max(0);
            let t = (o.toughness(Reader::Outside).unwrap_or(0) - o.damage_marked(Reader::Outside) as i32).max(0);
            (p + t) as f32
        } else if has(o, CoreType::Land) {
            1.0
        } else {
            2.0
        };
        v += sign * w;
    }
    for p in &s.players {
        v += if p.id == me { 0.5 } else { -0.5 } * p.life as f32;
    }
    v
}

/// A card drawn or found, in the points of [`value`]. High on purpose: the
/// floor may only strike a trade that is clearly bad, and leaves "a 2/2 for a
/// card" to the seat.
const CARD: f32 = 4.0;

/// The position an action is judged from: what `value` alone can't tell apart.
struct Start {
    me: PlayerId,
    /// The card cast or the ability's source (`ObjectId(u64::MAX)`: neither).
    skip: ObjectId,
    /// Per side, mine first: the cards in hand, and with those on the battlefield.
    hand: [Vec<ObjectId>; 2],
    held: [Vec<ObjectId>; 2],
    lands: usize,
    trinkets: usize,
    /// For `gains`: every permanent, and the counts of the things that are no permanents.
    seen: HashMap<ObjectId, Seen>,
    life: [i32; 2],
    poison: [u32; 2],
    waiting: usize,
    lasting: usize,
    permits: usize,
    /// For `paid`: my untapped mana sources, and my graveyard.
    mana: usize,
    grave: usize,
    /// For `effect`, when the stack was empty.
    before: Option<Effects>,
    /// The whole state as `effect` compares it, made when first needed.
    whole: std::cell::OnceCell<Option<serde_json::Value>>,
    view: GameState,
}

/// A permanent as `gains` compares it.
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    mine: bool,
    tapped: bool,
    size: i32,
    counters: u32,
    keywords: usize,
    attached: usize,
}

impl Seen {
    fn all(s: &GameState, me: PlayerId) -> HashMap<ObjectId, Seen> {
        let of = |o: &engine::game::game_object::GameObject| Seen {
            mine: o.controller == me,
            tapped: o.tapped,
            size: o.power(Reader::Outside).unwrap_or(0) + o.toughness(Reader::Outside).unwrap_or(0) - o.damage_marked(Reader::Outside) as i32
                + o.loyalty(Reader::Outside).unwrap_or(0) as i32,
            counters: o.counters(Reader::Outside).values().sum(),
            keywords: o.keywords.len(),
            attached: o.attachments.len(),
        };
        s.objects.values().filter(|o| o.zone == Zone::Battlefield).map(|o| (o.id, of(o))).collect()
    }
}

fn permits(s: &GameState) -> usize {
    s.objects.values().filter(|o| o.zone == Zone::Exile).map(|o| o.casting_permissions.len()).sum()
}

fn mana_sources(s: &GameState, me: PlayerId) -> usize {
    use engine::game::mana_abilities::is_mana_source_ability;
    mine_of(s, me, |o| !o.tapped && (has(o, CoreType::Land) || o.abilities.iter().any(is_mana_source_ability)))
}

fn of_player<T>(s: &GameState, p: PlayerId, get: impl Fn(&engine::types::player::Player) -> T) -> Option<T> {
    s.players.iter().find(|x| x.id == p).map(get)
}

/// The state serialised with the fields a screen reads worked out afresh.
/// Self-play leaves those stale (`apply_ai_action_proposal_undisplayed`), so
/// otherwise every action would seem to change them.
fn as_shown(s: &GameState) -> Option<serde_json::Value> {
    let mut s = s.clone();
    s.public_state_dirty = engine::types::game_state::PublicStateDirty::all_dirty();
    engine::game::public_state::finalize_display_state(&mut s);
    serde_json::to_value(&s).ok()
}

/// Whether two serialised states differ in more than costs and bookkeeping.
/// What the engine tracks grows with every set (class levels, plotted cards,
/// energy, extra phases, "the next spell you cast"), so any difference not
/// known to be a cost counts. `at`: 0 the state, 1 a player, 2 an object, 3
/// the card or ability source itself, 4 below.
fn differs(a: &serde_json::Value, b: &serde_json::Value, at: u8, skip: &str) -> bool {
    use serde_json::Value;
    const COUNTS: [&str; 12] =
        ["this_turn", "this_game", "last_", "next_", "lki_", "journal", "stamps", "marks", "tally", "revision", "this_step", "last_turn"];
    // Effects whose names look like counts.
    const EFFECTS: [&str; 4] = ["combat_phase_skip_next_turn", "pending_next_spell_modifiers", "next_game_chooser", "extra_loyalty_activations_this_turn"];
    const STATE: [&str; 21] = [
        "waiting_for", "stack", "exile", "battlefield", "pending_cast", "has_pending_cast", "allows_cancel_cast", "activation_reversal", "announced_source_x",
        "rng", "rng_seed", "tracked_object_sets", "chain_tracked_set_id", "tracked_set_publication_generation", "settled_discards_this_way", "priority_player",
        "priority_passes", "priority_pass_count", "log", "product_knowledge",
        // Prevention: `shields`, which asks for an attack to prevent.
        "pending_damage_replacements",
    ];
    const PLAYER: [&str; 5] = ["hand", "library", "graveyard", "opponent_spells_cast_since_own_last_turn", "life"];
    // Tapping, moving and counters are the fingerprint's and `better_than`'s.
    const OBJECT: [&str; 14] = [
        "tapped", "zone", "incarnation", "mana_ability_index", "has_mana_ability", "cast_controller", "cast_from_zone", "cast_spell_keywords", "colors_spent_to_cast",
        "exiled_by", "trigger_base_set_instance", "trigger_definitions", "timestamp", "controller",
    ];
    const SOURCE: [&str; 12] = [
        "counters", "power", "toughness", "loyalty", "damage_marked", "keywords", "abilities", "attachments", "attached_to", "back_face", "static_definitions",
        "replacement_definitions",
    ];
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let ignored = |k: &str| {
                (at < 4 && !EFFECTS.contains(&k) && (COUNTS.iter().any(|c| k.contains(c)) || k.starts_with("mana_spent")))
                    || (at == 0 && STATE.contains(&k))
                    || (at == 1 && PLAYER.contains(&k))
                    || (at >= 2 && at < 4 && OBJECT.contains(&k))
                    || (at == 3 && SOURCE.contains(&k))
            };
            x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))).any(|k| {
                if ignored(k) {
                    return false;
                }
                let none = Value::Null;
                let (p, q) = (x.get(k).unwrap_or(&none), y.get(k).unwrap_or(&none));
                if p == q {
                    return false;
                }
                match (at, k.as_str()) {
                    // Object by object; one that came or went shows elsewhere.
                    (0, "objects") => match (p.as_object(), q.as_object()) {
                        (Some(p), Some(q)) => p.iter().any(|(id, o)| q.get(id).is_some_and(|n| o != n && differs(o, n, if id == skip { 3 } else { 2 }, skip))),
                        _ => true,
                    },
                    (0, "players") => match (p.as_array(), q.as_array()) {
                        (Some(p), Some(q)) => p.iter().zip(q).any(|(o, n)| o != n && differs(o, n, 1, skip)),
                        _ => true,
                    },
                    // Mana left over counts; the pool's own numbering doesn't.
                    (1, "mana_pool") => {
                        let n = |v: &Value| v.get("mana").and_then(Value::as_array).map_or(0, Vec::len);
                        n(q) > n(p)
                    }
                    _ => true,
                }
            })
        }
        _ => a != b,
    }
}

/// How much an action was seen to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effect {
    None,
    /// Damage prevented (or changed) later this turn, with no attack yet.
    Shield,
    Hidden,
    Seen,
}

/// What an action may change that counts as an effect.
struct Effects {
    seen: Fingerprint,
    libraries: Vec<Vec<ObjectId>>,
    shields: usize,
    source: Option<Source>,
}

struct Source {
    zone: Zone,
    counters: u32,
    loyalty: u32,
    size: i32,
    /// Untapping takes one off instead (CR 122.1d).
    stun: u32,
}

impl Source {
    fn of(s: &GameState, id: ObjectId) -> Option<Source> {
        let o = s.objects.get(&id)?;
        Some(Source {
            zone: o.zone,
            counters: o.counters(Reader::Outside).values().sum(),
            loyalty: o.loyalty(Reader::Outside).unwrap_or(0),
            size: o.power(Reader::Outside).unwrap_or(0) + o.toughness(Reader::Outside).unwrap_or(0),
            stun: o.counters(Reader::Outside).iter().filter(|(k, _)| format!("{k:?}").eq_ignore_ascii_case("stun")).map(|(_, n)| *n).sum(),
        })
    }

    /// Something the ability did for its own source: costs only tap it, take
    /// counters off it or put it away (CR 602.2b, 606.4: adding loyalty is a
    /// cost too, but one worth paying).
    fn better_than(&self, was: &Source) -> bool {
        self.counters > was.counters
            || self.loyalty > was.loyalty
            || self.size > was.size
            || (self.stun < was.stun && self.zone == was.zone)
            || (self.zone != was.zone && matches!(self.zone, Zone::Battlefield | Zone::Hand))
    }
}

impl Effects {
    fn of(s: &GameState, skip: ObjectId) -> Effects {
        Effects {
            seen: fingerprint(s, skip),
            libraries: s.players.iter().map(|p| p.library.iter().copied().collect()).collect(),
            // Regeneration waits on the permanent itself (CR 701.15a).
            shields: s.pending_damage_replacements.len()
                + s.objects.values().filter(|o| o.zone == Zone::Battlefield).map(|o| o.replacement_definitions.iter_unchecked().count()).sum::<usize>(),
            source: Source::of(s, skip),
        }
    }
}

fn mine_of(s: &GameState, p: PlayerId, want: impl Fn(&engine::game::game_object::GameObject) -> bool) -> usize {
    s.objects.values().filter(|o| o.zone == Zone::Battlefield && o.controller == p && want(o)).count()
}

/// Treasure, Food, Clue and the like: made to be used up.
fn trinket(o: &engine::game::game_object::GameObject) -> bool {
    o.is_token && has(o, CoreType::Artifact) && !has(o, CoreType::Creature)
}

impl Start {
    fn of(s: &GameState, me: PlayerId, skip: ObjectId) -> Start {
        let hand = [me, other(me)].map(|p| s.players.iter().filter(|x| x.id == p).flat_map(|x| x.hand.iter().copied()).collect::<Vec<_>>());
        let mut held = hand.clone();
        for o in s.objects.values().filter(|o| o.zone == Zone::Battlefield) {
            held[usize::from(o.owner != me)].push(o.id);
        }
        Start {
            me,
            skip,
            hand,
            held,
            lands: mine_of(s, me, |o| has(o, CoreType::Land)),
            trinkets: mine_of(s, me, trinket),
            seen: Seen::all(s, me),
            life: [me, other(me)].map(|p| of_player(s, p, |x| x.life).unwrap_or(0)),
            poison: [me, other(me)].map(|p| of_player(s, p, |x| x.poison_counters).unwrap_or(0)),
            waiting: s.delayed_triggers.len(),
            lasting: s.transient_continuous_effects.len(),
            permits: permits(s),
            mana: mana_sources(s, me),
            grave: of_player(s, me, |x| x.graveyard.len()).unwrap_or(0),
            whole: Default::default(),
            view: s.clone(),
            before: s.stack.is_empty().then(|| Effects::of(s, skip)),
        }
    }

    /// Cards player `k` (0 me) has more than at the start, less those it gave
    /// up; a permanent back in hand is no new card.
    fn cards(&self, s: &GameState, k: usize) -> usize {
        let p = if k == 0 { self.me } else { other(self.me) };
        let Some(p) = s.players.iter().find(|x| x.id == p) else { return 0 };
        let new = p.hand.iter().filter(|id| !self.held[k].contains(id)).count();
        let lost = self.hand[k].iter().filter(|id| **id != self.skip && !p.hand.contains(id)).count();
        new.saturating_sub(lost)
    }

    /// `value`, and what makes a trade worth making: cards and lands gained.
    /// Trinkets used up cost nothing; cards the opponent draws count a little.
    fn score(&self, s: &GameState) -> f32 {
        let lands = mine_of(s, self.me, |o| has(o, CoreType::Land)).saturating_sub(self.lands);
        let used = self.trinkets.saturating_sub(mine_of(s, self.me, trinket));
        // A card I may play from exile (plot, "you may play it this turn") is a card.
        let cards = self.cards(s, 0) + permits(s).saturating_sub(self.permits);
        value(s, self.me) + CARD * cards as f32 - 1.5 * self.cards(s, 1) as f32 + lands as f32 + 2.0 * used as f32
    }

    /// What changed besides the cost. Seen: the fingerprint, damage prevention
    /// once there are attackers, what the ability did for its own source.
    /// Hidden: only a library was looked through or reordered. What was found
    /// depends on cards the seat can't see, so that is not nothing, but no
    /// sign that it helps either (a land put on top is the next draw).
    fn effect(&self, s: &GameState) -> Effect {
        let Some(b) = &self.before else { return Effect::None };
        let now = Effects::of(s, self.skip);
        // Something a shield may be for: an attack, or a spell of theirs.
        let attacked = s.combat.as_ref().is_some_and(|c| !c.attackers.is_empty()) || self.view.stack.iter().any(|e| e.controller != self.me);
        // The fingerprint leaves mana sources' tapping out, as it is how costs
        // are paid; untapping one is an effect.
        let untaps = self.seen.iter().any(|(id, a)| a.mine && a.tapped && s.objects.get(id).is_some_and(|o| o.zone == Zone::Battlefield && !o.tapped));
        if b.seen != now.seen
            || untaps
            || (attacked && now.shields > b.shields)
            || b.source.as_ref().zip(now.source.as_ref()).is_some_and(|(b, n)| n.better_than(b))
        {
            Effect::Seen
        } else if b.libraries != now.libraries {
            Effect::Hidden
        } else if self.differs(s) {
            // Seen to do something, but not that it helps.
            Effect::Hidden
        } else if now.shields > b.shields {
            Effect::Shield
        } else {
            Effect::None
        }
    }

    fn differs(&self, s: &GameState) -> bool {
        let Some(a) = self.whole.get_or_init(|| as_shown(&self.view)) else { return true };
        as_shown(s).is_none_or(|b| differs(a, &b, 0, &self.skip.0.to_string()))
    }

    /// Whether anything at all changed for the better for the seat: then a
    /// lower score is the price of a trade, not a plain loss. What can't be
    /// read as better or worse (a trigger to come, an effect that lasts but
    /// shows on no permanent) counts as better.
    fn gains(&self, s: &GameState) -> bool {
        let (me, opp) = (self.me, other(self.me));
        let life = |p| of_player(s, p, |x| x.life).unwrap_or(0);
        let poison = |p| of_player(s, p, |x| x.poison_counters).unwrap_or(0);
        let hand = of_player(s, opp, |x| x.hand.len()).unwrap_or(0);
        // A search or a look at a library: what it was worth isn't in the score.
        let library = |x: &GameState| [me, opp].map(|p| of_player(x, p, |y| y.library.iter().copied().collect::<Vec<_>>()));
        if s.delayed_triggers.len() > self.waiting
            || library(s) != library(&self.view)
            || permits(s) > self.permits
            || self.cards(s, 0) > 0
            || hand < self.hand[1].len()
            || life(me) > self.life[0]
            || life(opp) < self.life[1]
            || poison(opp) > self.poison[1]
        {
            return true;
        }
        let now = Seen::all(s, me);
        let mut shows = false;
        for (id, a) in &self.seen {
            let Some(b) = now.get(id) else {
                if !a.mine {
                    return true;
                }
                shows = true;
                continue;
            };
            if a == b {
                continue;
            }
            let up = b.size > a.size || b.counters > a.counters || b.keywords > a.keywords || (a.tapped && !b.tapped);
            let down = b.size < a.size || b.keywords < a.keywords || (b.tapped && !a.tapped) || (b.attached > a.attached && b.size <= a.size);
            if (b.mine && !a.mine) || (a.mine && b.mine && *id != self.skip && up) || (!a.mine && !b.mine && down) {
                return true;
            }
            // Tapping my own is how costs are paid.
            shows |= up || (down && !(a.mine && b.tapped && b.size == a.size && b.keywords == a.keywords));
        }
        // An Aura is worth what it does to the creature it is on.
        let loose = |id: &ObjectId| s.objects.get(id).is_some_and(|o| o.attached_to.is_none());
        if now.iter().any(|(id, b)| b.mine && !self.seen.contains_key(id) && loose(id)) {
            return true;
        }
        s.transient_continuous_effects.len() > self.lasting && !shows
    }

    /// Whether it cost something the score doesn't show: mana, cards from hand
    /// or graveyard, counters.
    fn paid(&self, s: &GameState) -> bool {
        let hand = of_player(s, self.me, |p| self.hand[0].iter().any(|id| !p.hand.contains(id))).unwrap_or(false);
        let now = Seen::all(s, self.me);
        let counters = self.seen.iter().any(|(id, a)| a.mine && now.get(id).is_some_and(|b| b.counters < a.counters));
        hand || counters || mana_sources(s, self.me) < self.mana || of_player(s, self.me, |p| p.graveyard.len()).unwrap_or(0) < self.grave
    }
}

/// The ways one action can play out, explored on a copy.
#[derive(Clone, Copy, Debug)]
pub struct Outcome {
    /// Some branch wins the game for the seat.
    pub wins: bool,
    /// Every branch resolved and changed nothing but the cost (a fact only if
    /// `effect` is None).
    pub nothing: bool,
    /// The most any branch did.
    pub effect: Effect,
    /// The score ([`Start::score`]) the seat can count on: its own choices at
    /// their best, the opponent's at their worst for it.
    pub best: f32,
    /// [`value`] there: below what it was, the gain is paid for with board or
    /// life. Such a trade is the seat's to make or leave: never struck for its
    /// price alone, never the reason to strike not making it.
    pub board: f32,
    /// Something got better for the seat ([`Start::gains`]) in some branch.
    pub gains: bool,
    /// It cost more than the board shows ([`Start::paid`]).
    pub paid: bool,
    /// Every branch was played out, so nothing better was missed.
    pub complete: bool,
}

/// A trade is struck only if it loses more than this, and only while nothing
/// else is going on: with a fight or a stack, what is given up may be lost
/// anyway (a blocked creature sacrificed, a spell countered at a price).
const TRADE: f32 = 3.0;

impl Outcome {
    /// Clearly worse for the seat than `base`: a plain loss, or a bad trade.
    pub fn harmful(&self, view: &GameState, base: f32) -> bool {
        let quiet = view.stack.is_empty() && view.combat.as_ref().is_none_or(|c| c.attackers.is_empty());
        self.complete && self.best < base - if self.gains { if quiet { TRADE } else { return false } } else { 0.5 }
    }
}

/// Where a line of play ends up.
#[derive(Clone, Copy)]
struct End {
    score: f32,
    board: f32,
    wins: bool,
    paid: bool,
}

struct Explorer<'a> {
    me: PlayerId,
    start: &'a Start,
    /// A cast: the card becoming a permanent is its effect (CR 608.3).
    cast: bool,
    budget: usize,
    /// Responses to look at along one line.
    responses: u32,
    /// The opponent's too, or only the seat's own.
    theirs: bool,
    /// Stop at a choice of the seat's own once a line did something and ends at
    /// this score or better.
    enough: Option<f32>,
    effect: Effect,
    gains: bool,
    unknown: bool,
    end: Option<End>,
}

impl Explorer<'_> {
    /// Play `s` on until the stack is empty, everyone passing priority; at
    /// each choice along the way, every option (within the budget). The
    /// seat's own choices take its best option, the opponent's the option
    /// worst for the seat (best for the opponent): `end` is what the seat can
    /// count on.
    fn run(&mut self, s: GameState, depth: u32) {
        self.end = self.node(s, depth, 0, true);
    }

    /// Where playing `s` on ends (`wins`: whatever the opponent chooses);
    /// None when nothing could be resolved. `clean`: no response of the
    /// seat's own on this line; only such lines say what the action did.
    fn node(&mut self, mut s: GameState, depth: u32, responses: u32, clean: bool) -> Option<End> {
        let end = |e: &mut Self, s: &GameState, wins| {
            e.gains |= e.start.gains(s);
            Some(End { score: e.start.score(s), board: value(s, e.me), wins, paid: e.start.paid(s) })
        };
        for _ in 0..48 {
            match &s.waiting_for {
                WaitingFor::GameOver { winner } => {
                    if clean {
                        self.effect = Effect::Seen;
                    }
                    return end(self, &s, *winner == Some(self.me));
                }
                WaitingFor::Priority { .. } if s.stack.is_empty() => {
                    let entered = self.cast && s.objects.get(&self.start.skip).is_some_and(|o| o.zone == Zone::Battlefield);
                    if clean && self.effect < Effect::Seen {
                        self.effect = if entered { Effect::Seen } else { self.effect.max(self.start.effect(&s)) };
                    }
                    return end(self, &s, false);
                }
                WaitingFor::Priority { .. } => {
                    // Something on the stack: whoever has priority may
                    // respond (an instant, an ability) as well as pass.
                    if responses < self.responses && self.budget > 0 && (self.theirs || s.waiting_for.acting_player() == Some(self.me)) {
                        let quick = respond_options(&s);
                        if !quick.is_empty() {
                            return self.choose(s, depth, responses, clean, quick);
                        }
                    }
                    if sim_apply(&mut s, GameAction::PassPriority).is_err() {
                        self.unknown = true;
                        return None;
                    }
                }
                _ => {
                    if depth > 6 {
                        self.unknown = true;
                        return None;
                    }
                    let mut options = answers(&s);
                    // Backing out is no way for the spell to turn out.
                    if options.iter().any(|a| !matches!(a, GameAction::CancelCast)) {
                        options.retain(|a| !matches!(a, GameAction::CancelCast));
                    }
                    if options.is_empty() {
                        self.unknown = true;
                        return None;
                    }
                    return self.choose(s, depth, responses, clean, options).or_else(|| {
                        self.unknown = true;
                        None
                    });
                }
            }
        }
        self.unknown = true;
        None
    }

    /// A choice among `options` at `s`: the seat's own at its best for the
    /// seat, anyone else's at its worst for the seat. A response (anything but
    /// passing priority) counts toward `max_responses()`.
    fn choose(&mut self, s: GameState, depth: u32, responses: u32, clean: bool, options: Vec<GameAction>) -> Option<End> {
        // A choice no one player makes alone counts as the opponent's: the
        // seat can't count on it.
        let mine = s.waiting_for.acting_player() == Some(self.me);
        let at_priority = matches!(s.waiting_for, WaitingFor::Priority { .. });
        let total = options.len();
        let mut got: Option<End> = None;
        let mut seen = 0;
        let mut options = options.into_iter();
        while let Some(a) = options.next() {
            let passing = matches!(a, GameAction::PassPriority);
            // Passing on a stack costs no budget: it is the line explored anyway.
            if !passing || !at_priority {
                if self.budget == 0 {
                    // Out of budget among responses: the line read so far
                    // stands, but no win is certified (`seen < total`).
                    if at_priority {
                        break;
                    }
                    // An answer the engine refuses isn't one left out.
                    if std::iter::once(a).chain(options).any(|a| sim_apply(&mut copy(&s), a).is_ok()) {
                        self.unknown = true;
                    } else {
                        seen = total;
                    }
                    break;
                }
            }
            let mut branch = copy(&s);
            NODES.with(|n| n.set(n.get() + 1));
            if sim_apply(&mut branch, a).is_err() {
                seen += 1;
                continue;
            }
            if !passing || !at_priority {
                self.budget -= 1;
            }
            let respond = at_priority && !passing;
            let more = responses + u32::from(respond);
            seen += 1;
            let Some(e) = self.node(branch, depth + 1, more, clean && !(respond && mine)) else {
                if !mine && !at_priority {
                    // The opponent may take the option we couldn't read.
                    self.unknown = true;
                }
                continue;
            };
            got = Some(match got {
                None => e,
                Some(b) => {
                    let wins = if mine { b.wins || e.wins } else { b.wins && e.wins };
                    let take = if mine { e.score > b.score } else { e.score < b.score };
                    End { wins, ..if take { e } else { b } }
                }
            });
            if mine && (e.wins || self.effect == Effect::Seen && self.enough.is_some_and(|x| e.score >= x)) {
                break;
            }
        }
        // A win the opponent could still avoid on an option not looked at
        // isn't one.
        if !mine && seen < total {
            got = got.map(|e| End { wins: false, ..e });
        }
        got
    }
}

/// Take `action` on a copy of `view` (a world the seat may play forward in,
/// `mtg_room::obs::sample_world`) and play on until the stack is empty.
/// `skip`: the object whose own change doesn't count (the card cast, or the
/// source of an ability). None when nothing could be resolved.
pub fn explore(view: &GameState, me: PlayerId, action: &GameAction, skip: ObjectId, cast: bool, budget: usize) -> Option<Outcome> {
    explore_with(view, me, action, skip, cast, budget, (max_responses(), true), None)
}

fn explore_with(view: &GameState, me: PlayerId, action: &GameAction, skip: ObjectId, cast: bool, budget: usize, responses: (u32, bool), enough: Option<f32>) -> Option<Outcome> {
    let (t, n0) = (std::time::Instant::now(), NODES.with(|n| n.get()));
    let out = explore_caught(view, me, action, skip, cast, budget, responses, enough);
    if prof_on() {
        prof(&format!("X:{}{}:{}", responses.0, if responses.1 { "" } else { "mine" }, kind_of(view, action)), t.elapsed().as_secs_f64(), NODES.with(|n| n.get()) - n0);
    }
    out
}

/// What a look-ahead is about, for `prof`.
fn kind_of(view: &GameState, action: &GameAction) -> String {
    let Some((id, cast)) = subject(action) else {
        return format!("{action:?}").chars().take_while(|c| c.is_alphanumeric()).collect();
    };
    let Some(o) = view.objects.get(&id) else { return "gone".into() };
    if !cast {
        return format!("ability-{:?}", o.zone);
    }
    let what = [CoreType::Creature, CoreType::Instant, CoreType::Sorcery, CoreType::Enchantment, CoreType::Artifact, CoreType::Planeswalker].into_iter().find(|t| has(o, *t));
    let plain = o.trigger_definitions.iter_unchecked().next().is_none() && o.replacement_definitions.iter_unchecked().next().is_none() && o.static_definitions.iter_unchecked().next().is_none() && o.abilities.is_empty();
    format!("{what:?}{}", if plain { "-plain" } else { "" })
}

fn explore_caught(view: &GameState, me: PlayerId, action: &GameAction, skip: ObjectId, cast: bool, budget: usize, responses: (u32, bool), enough: Option<f32>) -> Option<Outcome> {
    // A panic in the copy (an engine invariant tripped by a resampled card,
    // say) means "unknown", never the end of the real game.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| explore_inner(view, me, action, skip, cast, budget, responses, enough))) {
        Ok(out) => out,
        Err(_) => {
            if std::env::var_os("MTG_FLOOR_DEBUG").is_some() {
                let name = |id: &ObjectId| view.objects.get(id).map(|o| o.name.clone()).unwrap_or_default();
                let what = match action {
                    GameAction::CastSpell { object_id, .. } => format!("cast {}", name(object_id)),
                    GameAction::ActivateAbility { source_id, .. } => format!("ability of {}", name(source_id)),
                    other => format!("{other:?}").chars().take(80).collect(),
                };
                eprintln!("floor explore panicked: {what} (waiting {})", format!("{:?}", view.waiting_for).chars().take(40).collect::<String>());
            }
            None
        }
    }
}

fn explore_inner(view: &GameState, me: PlayerId, action: &GameAction, skip: ObjectId, cast: bool, budget: usize, responses: (u32, bool), enough: Option<f32>) -> Option<Outcome> {
    let start = Start::of(view, me, skip);
    let mut copy = copy(view);
    NODES.with(|n| n.set(n.get() + 1));
    sim_apply(&mut copy, action.clone()).ok()?;
    let mut e = Explorer { me, start: &start, cast, budget, responses: responses.0, theirs: responses.1, enough, effect: Effect::None, gains: false, unknown: false, end: None };
    e.run(copy, 0);
    let end = e.end?;
    Some(Outcome {
        wins: end.wins,
        nothing: e.effect <= Effect::Shield && !e.unknown && !end.wins && view.stack.is_empty(),
        effect: e.effect,
        best: end.score,
        board: end.board,
        gains: e.gains,
        paid: end.paid,
        complete: !e.unknown,
    })
}

/// Whether a win seen in this world comes in others too: it may hang on cards
/// the seat can't see (the top of a library, the opponent's hand).
pub fn wins_anyway(view: &GameState, me: PlayerId, action: &GameAction) -> bool {
    let (id, cast) = subject(action).unwrap_or((ObjectId(u64::MAX), false));
    let mut world = view.clone();
    (0..3).all(|_| {
        world = mtg_room::obs::sample_world(&world, me);
        explore(&world, me, action, id, cast, BUDGET).is_some_and(|o| o.wins)
    })
}

/// The object an action plays (a cast's card, an ability's source).
fn subject(action: &GameAction) -> Option<(ObjectId, bool)> {
    match action {
        GameAction::CastSpell { object_id, .. } => Some((*object_id, true)),
        GameAction::ActivateAbility { source_id, .. } => Some((*source_id, false)),
        _ => None,
    }
}

const BUDGET: usize = 48;

/// Responses (instants, abilities) along one line of a look-ahead: 2, or
/// MTG_FLOOR_RESPONSES.
fn max_responses() -> u32 {
    static N: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    if plain() {
        // MTG_FLOOR_COMPARE=N: compare with looking N responses ahead.
        return std::env::var("MTG_FLOOR_COMPARE").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
    }
    *N.get_or_init(|| std::env::var("MTG_FLOOR_RESPONSES").ok().and_then(|v| v.parse().ok()).unwrap_or(2))
}

/// How far the look-ahead is cut short (MTG_FLOOR_QUICK; 0: not at all). For
/// self-play, where judging is most of the time. Facts stay as they are but for
/// rare cases; hints are read more roughly.
///
/// 1: a first look without responses, and only an option that looks like a win,
/// a waste or a loss is looked at again with them ([`max_responses`]); every
/// one while the opponent is at 10 life or less.
/// 2: a second look only where a fact hangs on it (a win, a play that does
/// nothing); at 10 life or less the first look has the seat's own responses (a
/// second spell on top of the first may win, the opponent's never makes a win);
/// a card held twice is looked at once; above 10 life the first target that
/// makes a spell worth its cost settles it; the engine isn't asked beforehand which
/// answers to a choice are legal.
fn quick() -> u32 {
    static ON: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    if plain() {
        return compare_with();
    }
    *ON.get_or_init(|| std::env::var("MTG_FLOOR_QUICK").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

/// Responses in the first look at an option, and whether the opponent's count.
fn first_look(view: &GameState, me: PlayerId) -> (u32, bool) {
    let far = of_player(view, other(me), |p| p.life).is_some_and(|l| l > 10);
    match quick() {
        0 => (max_responses(), true),
        _ if far => (0, true),
        1 => (max_responses(), true),
        _ => (max_responses(), false),
    }
}

/// Whether an option is worth a second look, with all responses.
fn again(o: &Outcome, view: &GameState, base: Option<f32>, choice: bool) -> bool {
    o.wins
        || o.nothing && (quick() < 2 || o.effect == Effect::None)
        || quick() < 2 && base.is_some_and(|b| o.harmful(view, b) || choice && (o.best - b).abs() < 0.01)
}

/// The option before `i` that plays another copy of the same card from the
/// same hand: it goes the same way.
fn twin(view: &GameState, candidates: &[CandidateAction], i: usize) -> Option<usize> {
    let card = |c: &CandidateAction| match &c.action {
        GameAction::CastSpell { object_id, .. } => view.objects.get(object_id).filter(|o| o.zone == Zone::Hand),
        _ => None,
    };
    let o = card(&candidates[i])?;
    let id = o.id;
    let same_way = |a: &GameAction, b: &GameAction| {
        let ways = |a: &GameAction| (0..candidates.len()).filter(|&k| subject(&candidates[k].action) == subject(a)).count();
        ways(a) == 1 && ways(b) == 1
    };
    (0..i).find(|&k| card(&candidates[k]).is_some_and(|q| q.id != id && q.name == o.name && q.owner == o.owner) && same_way(&candidates[k].action, &candidates[i].action))
}

/// Whether judging this decision needs a world to play forward in. If not, it
/// rests on what both players see, so the real state will do. Must say yes
/// whenever [`judge`] would look ahead.
fn needs_world(s: &GameState, me: PlayerId, candidates: &[CandidateAction], step: Option<&Declaration>) -> bool {
    if let Some(d) = step {
        return d.is_block() && d.options().iter().any(|to| d.surely_dead(*to));
    }
    if !s.stack.is_empty() || crate::doom::attacked(s, me) {
        return true;
    }
    match &s.waiting_for {
        WaitingFor::Priority { .. } => {
            let lands = candidates.iter().filter(|c| matches!(c.action, GameAction::PlayLand { .. })).count();
            lands > 1 || candidates.iter().any(|c| subject(&c.action).is_some()) && looks(s, me, candidates)
        }
        WaitingFor::ChooseStartingPlayer { .. } | WaitingFor::MulliganDecision { .. } => false,
        _ => true,
    }
}

/// [`judge`] from the game itself: its hidden cards are dealt anew first,
/// unless nothing hangs on them.
pub fn judge_game(full: &GameState, me: PlayerId, candidates: &[CandidateAction], step: Option<&Declaration>) -> Verdict {
    let t = std::time::Instant::now();
    let world = || mtg_room::obs::sample_world(full, me);
    if needs_world(full, me, candidates, step) {
        let w = world();
        prof("sample_world", t.elapsed().as_secs_f64(), 0);
        return judge(&w, me, candidates, step);
    }
    let v = judge(full, me, candidates, step);
    if compare_on() {
        let (a, b) = (format!("{v:?}"), format!("{:?}", judge(&world(), me, candidates, step)));
        if a != b {
            eprintln!("FLOORDIFF no world: {a} | with one {b}");
        }
    }
    v
}

/// What the player with priority could do with something on the stack
/// besides letting it resolve: pass first, then casts and non-mana
/// abilities. Empty when there is nothing but passing.
fn respond_options(s: &GameState) -> Vec<GameAction> {
    // Listing legal actions is a large share of the look-ahead's cost: skip it
    // when the player holds no instant or flash card and controls no
    // permanent with a non-mana activated ability (a card castable from
    // another zone, say with flashback, is missed).
    if let Some(p) = s.waiting_for.acting_player() {
        let quick = |id: &ObjectId| s.objects.get(id).is_some_and(|o| has(o, CoreType::Instant) || o.has_keyword(&Keyword::Flash));
        let hand = s.players.iter().find(|q| q.id == p).is_some_and(|q| q.hand.iter().any(quick));
        let able = s.battlefield.iter().filter_map(|id| s.objects.get(id)).any(|o| {
            o.controller == p
                && o.abilities.iter().any(|a| matches!(a.kind, engine::types::ability::AbilityKind::Activated) && !engine::game::mana_abilities::is_mana_ability(a))
        });
        if !hand && !able {
            return Vec::new();
        }
    }
    let mut out = vec![GameAction::PassPriority];
    out.extend(legal(s).into_iter().filter(|a| matches!(a, GameAction::CastSpell { .. } | GameAction::ActivateAbility { .. })));
    if out.len() == 1 {
        out.clear();
    }
    out
}

fn instant_speed(view: &GameState, action: &GameAction) -> bool {
    match action {
        GameAction::CastSpell { object_id, .. } => view
            .objects
            .get(object_id)
            .is_some_and(|o| has(o, CoreType::Instant) || o.has_keyword(&Keyword::Flash)),
        GameAction::ActivateAbility { .. } => true,
        _ => false,
    }
}

/// The floor's verdict at a decision of `me`. `view` is a world `me` may
/// play forward in (`mtg_room::obs::sample_world`), never phase's viewer
/// projection, which can't be played on through a trigger;
/// `step` the combat declaration being made one creature at a time, whose
/// options `candidates` are.
pub fn judge(view: &GameState, me: PlayerId, candidates: &[CandidateAction], step: Option<&Declaration>) -> Verdict {
    // A panic anywhere in judging means no verdict, never a lost game.
    let t = std::time::Instant::now();
    let n0 = NODES.with(|n| n.get());
    let mut v = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| judge_inner(view, me, candidates, step))).unwrap_or_default();
    if compare_on() {
        let took = t.elapsed().as_secs_f64();
        let n1 = NODES.with(|n| n.get());
        PLAIN.with(|p| p.set(true));
        let t = std::time::Instant::now();
        let w = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| judge_inner(view, me, candidates, step))).unwrap_or_default();
        PLAIN.with(|p| p.set(false));
        compared(view, &v, &w, [took, t.elapsed().as_secs_f64()], [n1 - n0, NODES.with(|n| n.get()) - n1]);
    }
    if prof_on() {
        let mut kind = if step.is_some() { "combat-step".to_string() } else { format!("{:?}", view.waiting_for).split([' ', '{', '(']).next().unwrap_or("").to_string() };
        if kind == "Priority" {
            let subjects = candidates.iter().filter(|c| subject(&c.action).is_some()).count();
            kind = format!("P:{}:{:?}:{}:{}", if view.active_player == me { "mine" } else { "opp" }, view.phase, if view.stack.is_empty() { "empty" } else { "stack" }, subjects.min(3));
        }
        prof(&kind, t.elapsed().as_secs_f64(), NODES.with(|n| n.get()) - n0);
    }
    let off = rules_off();
    if !off.is_empty() {
        v.forced = v.forced.filter(|(_, w)| !off.contains(w));
        v.struck.retain(|(_, w)| !off.contains(w));
        v.leans.retain(|(_, w)| !off.contains(w));
    }
    v
}

thread_local! {
    /// Look ahead without the shortcuts (for MTG_FLOOR_COMPARE).
    static PLAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn plain() -> bool {
    PLAIN.with(|p| p.get())
}

fn compare_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("MTG_FLOOR_COMPARE").is_some())
}

/// MTG_FLOOR_AGAINST=1: compare with that level of [`quick`] instead of with
/// the whole look-ahead.
fn compare_with() -> u32 {
    static N: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("MTG_FLOOR_AGAINST").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

/// MTG_FLOOR_COMPARE=N: every decision is judged twice, the second time without
/// the look-ahead's shortcuts and with at most N responses (2: as always);
/// prints each difference, and every 2,000 decisions
/// the seconds and engine actions of both.
fn compared(view: &GameState, v: &Verdict, w: &Verdict, secs: [f64; 2], nodes: [u64; 2]) {
    static T: std::sync::Mutex<(u64, u64, [f64; 2], [u64; 2])> = std::sync::Mutex::new((0, 0, [0.0; 2], [0; 2]));
    let (a, b) = (format!("{v:?}"), format!("{w:?}"));
    let mut t = T.lock().unwrap();
    t.0 += 1;
    if a != b {
        t.1 += 1;
        let at: String = format!("{:?}", view.waiting_for).chars().take_while(|c| c.is_alphanumeric()).collect();
        eprintln!("FLOORDIFF turn {} {:?} {at}: with {a} | without {b}", view.turn_number, view.phase);
    }
    for k in 0..2 {
        t.2[k] += secs[k];
        t.3[k] += nodes[k];
    }
    if t.0 % 2000 == 0 {
        eprintln!("FLOORCOMPARE {} decisions, {} differ, {:.1}s against {:.1}s, {} actions against {}", t.0, t.1, t.2[0], t.2[1], t.3[0], t.3[1]);
    }
}

thread_local! {
    /// Seconds by piece of the look-ahead on this thread (for `prof`).
    static PIECES: std::cell::RefCell<[f64; 3]> = const { std::cell::RefCell::new([0.0; 3]) };
}

fn timed<T>(k: usize, f: impl FnOnce() -> T) -> T {
    if !prof_on() {
        return f();
    }
    let t = std::time::Instant::now();
    let out = f();
    PIECES.with(|p| p.borrow_mut()[k] += t.elapsed().as_secs_f64());
    out
}

fn sim_apply(s: &mut GameState, a: GameAction) -> Result<engine::types::game_state::ActionResult, engine::game::EngineError> {
    timed(0, || apply_as_current_for_simulation(s, a))
}

fn legal(s: &GameState) -> Vec<GameAction> {
    timed(1, || legal_actions(s))
}

/// `legal(s)`, or for a target a superset: there the engine finds out what is
/// legal by playing each target on a copy, which the look-ahead does anyway.
fn answers(s: &GameState) -> Vec<GameAction> {
    let free = matches!(s.waiting_for, WaitingFor::TargetSelection { .. }) || quick() >= 2 && !matches!(s.waiting_for, WaitingFor::Priority { .. });
    if (!plain() || compare_with() > 0) && free && s.payment_transaction.is_none() && !s.layers_dirty.is_dirty() {
        return timed(1, || candidate_actions(s).into_iter().map(|c| c.action).collect());
    }
    legal(s)
}

fn copy(s: &GameState) -> GameState {
    timed(2, || s.clone())
}

thread_local! {
    /// Engine actions applied by look-aheads on this thread (for `prof`).
    static NODES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn prof_every() -> u64 {
    static N: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("MTG_FLOOR_PROF").ok().and_then(|v| v.parse().ok()).filter(|&n| n > 1).unwrap_or(20000))
}

fn prof_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("MTG_FLOOR_PROF").is_some())
}

/// MTG_FLOOR_PROF=N: time spent judging, by decision kind, printed to stderr
/// every N calls (20000 for N=1; calls, seconds, look-ahead actions).
pub fn prof(kind: &str, secs: f64, nodes: u64) {
    if !prof_on() {
        return;
    }
    static P: std::sync::Mutex<Option<(u64, std::collections::BTreeMap<String, (u64, f64, u64)>)>> = std::sync::Mutex::new(None);
    let mut g = P.lock().unwrap();
    let (calls, m) = g.get_or_insert_with(Default::default);
    let e = m.entry(kind.to_string()).or_default();
    e.0 += 1;
    e.1 += secs;
    e.2 += nodes;
    *calls += 1;
    if *calls % prof_every() == 0 {
        let mut rows: Vec<_> = m.iter().collect();
        rows.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
        let line: Vec<String> = rows.iter().take(40).map(|(k, (c, t, n))| format!("{k} {c} {t:.2}s {n}")).collect();
        eprintln!("FLOORPROF {calls}: {}", line.join(" | "));
        PIECES.with(|p| eprintln!("FLOORPIECES (this thread) apply {:.2}s legal {:.2}s clone {:.2}s", p.borrow()[0], p.borrow()[1], p.borrow()[2]));
    }
}

/// MTG_FLOOR_OFF=name,name: rules (`Why::name`) the floor doesn't apply, for
/// ablations. Read once.
fn rules_off() -> &'static [Why] {
    static OFF: std::sync::OnceLock<Vec<Why>> = std::sync::OnceLock::new();
    OFF.get_or_init(|| {
        let names = std::env::var("MTG_FLOOR_OFF").unwrap_or_default();
        let off: Vec<Why> = names.split(',').filter(|n| !n.is_empty()).map(|n| *Why::ALL.iter().find(|w| w.name() == n).unwrap_or_else(|| panic!("MTG_FLOOR_OFF: no rule {n}"))).collect();
        off
    })
}

fn judge_inner(view: &GameState, me: PlayerId, candidates: &[CandidateAction], step: Option<&Declaration>) -> Verdict {
    let mut v = Verdict::default();
    if candidates.len() < 2 {
        return v;
    }
    if let Some(d) = step {
        combat_step(d, by_numbers(view, me, if d.is_block() { me } else { other(me) }), &mut v);
        if d.is_block() && !v.leans.is_empty() {
            for (k, _) in doomed(view, me, Options::Step(d)).iter().enumerate().filter(|(_, x)| **x) {
                v.strike(k, Why::Survive);
            }
        }
    } else {
        match &view.waiting_for {
            WaitingFor::ChooseStartingPlayer { .. } => {
                if let Some(i) = candidates.iter().position(|c| matches!(c.action, GameAction::ChooseStartingPlayer { player } if player == me)) {
                    v.prefer(i, candidates.len(), Why::First);
                }
            }
            WaitingFor::MulliganDecision { .. } => mulligan(view, me, candidates, &mut v),
            WaitingFor::Priority { .. } => priority(view, me, candidates, &mut v),
            WaitingFor::TargetSelection { .. } | WaitingFor::TriggerTargetSelection { .. } => targets(view, me, candidates, &mut v),
            // The other choices made while a spell is cast or resolves: the
            // same rules as for targets, where the options are few.
            WaitingFor::ModeChoice { .. }
            | WaitingFor::AbilityModeChoice { .. }
            | WaitingFor::ChooseXValue { .. }
            | WaitingFor::OptionalCostChoice { .. }
            | WaitingFor::OptionalEffectChoice { .. }
                if candidates.len() <= 12 =>
            {
                targets(view, me, candidates, &mut v)
            }
            _ => {}
        }
        // An option that loses whatever the opponent holds (they need only
        // pass) is never right while another may not.
        if v.forced.is_none() {
            let actions: Vec<&GameAction> = candidates.iter().map(|c| &c.action).collect();
            for (k, _) in doomed(view, me, Options::Actions(&actions)).iter().enumerate().filter(|(_, x)| **x) {
                v.strike(k, Why::Loses);
            }
        }
    }
    if v.forced.is_none() && v.struck.len() >= candidates.len() {
        v.struck.clear();
    }
    v
}

/// Keep `seen` cards, `taken` of which go back, with `lands` lands among them?
pub fn keeps(seen: usize, taken: usize, lands: usize) -> bool {
    seen.saturating_sub(taken) <= 5 || (2..=seen.saturating_sub(2)).contains(&lands)
}

fn mulligan(view: &GameState, me: PlayerId, candidates: &[CandidateAction], v: &mut Verdict) {
    let keep = candidates.iter().position(|c| matches!(c.action, GameAction::MulliganDecision { choice: MulliganChoice::Keep }));
    let again = candidates.iter().position(|c| matches!(c.action, GameAction::MulliganDecision { choice: MulliganChoice::Mulligan }));
    let (Some(keep), Some(again)) = (keep, again) else { return };
    let Some(p) = view.players.iter().find(|p| p.id == me) else { return };
    let seen = p.hand.len();
    // The hand shows 7 cards at every decision; what a keep leaves is less.
    let taken = match &view.waiting_for {
        WaitingFor::MulliganDecision { pending, free_first_mulligan, .. } => {
            let n = pending.iter().find(|e| e.player == me).map_or(0, |e| usize::from(e.mulligan_count));
            n.saturating_sub(usize::from(*free_first_mulligan))
        }
        _ => 0,
    };
    let lands = p.hand.iter().filter_map(|id| view.objects.get(id)).filter(|o| has(o, CoreType::Land)).count();
    if keeps(seen, taken, lands) {
        v.prefer(keep, candidates.len(), Why::Keep);
    } else {
        v.prefer(again, candidates.len(), Why::Mulligan);
    }
}

/// A step in which the floor passes unless it could win.
pub fn idle_step(view: &GameState, me: PlayerId) -> bool {
    view.stack.is_empty() && (matches!(view.phase, Phase::Upkeep | Phase::Draw) || (view.active_player == me && matches!(view.phase, Phase::End | Phase::Cleanup)))
}

fn looks(view: &GameState, me: PlayerId, candidates: &[CandidateAction]) -> bool {
    let opp_life = view.players.iter().filter(|p| p.id != me).map(|p| p.life).min().unwrap_or(i32::MAX);
    !idle_step(view, me) || opp_life <= 10 || !candidates.iter().any(|c| matches!(c.action, GameAction::PassPriority))
}

fn priority(view: &GameState, me: PlayerId, candidates: &[CandidateAction], v: &mut Verdict) {
    let n = candidates.len();
    let my_turn = view.active_player == me;
    let empty = view.stack.is_empty();
    let pass = candidates.iter().position(|c| matches!(c.action, GameAction::PassPriority));
    let main = matches!(view.phase, Phase::PreCombatMain | Phase::PostCombatMain);
    let idle = idle_step(view, me);
    // Cards that are lands and nothing else: a spell with a land on its back
    // (CR 712.8) is not a land drop missed.
    let is_land = |id: &ObjectId| view.objects.get(id).is_some_and(|o| has(o, CoreType::Land));
    let lands: Vec<usize> = (0..n).filter(|&i| matches!(&candidates[i].action, GameAction::PlayLand { object_id, .. } if is_land(object_id))).collect();
    let land_now = my_turn && empty && main && !lands.is_empty();

    // What each spell and ability would do. In an idle step only a win
    // could change the floor's play (it passes there), so it looks ahead
    // only while the opponent is at 10 life or less.
    let look = looks(view, me, candidates);
    // Passing is the baseline a spell or ability must not fall below.
    let base = if empty {
        Some(value(view, me))
    } else {
        pass.and_then(|p| {
            let mut copy = copy(view);
            sim_apply(&mut copy, candidates[p].action.clone()).ok()?;
            let start = Start::of(view, me, ObjectId(u64::MAX));
            let mut e = Explorer { me, start: &start, cast: false, budget: BUDGET, responses: max_responses(), theirs: true, enough: None, effect: Effect::None, gains: false, unknown: false, end: None };
            e.run(copy, 0);
            e.end.map(|e| e.score)
        })
    };
    // Far from a win, all that is asked of a spell is whether it does
    // something and costs no more than it gives: the first target that shows
    // it is enough. (What a permanent adds is asked only after combat.)
    let far = of_player(view, other(me), |p| p.life).is_some_and(|l| l > 10);
    let enough = if quick() >= 2 && far && view.phase != Phase::PostCombatMain { base } else { None };
    let twins: Vec<Option<usize>> = (0..n).map(|i| if quick() >= 2 { twin(view, candidates, i) } else { None }).collect();
    let mut outs: Vec<Option<Outcome>> = vec![None; n];
    for (i, c) in candidates.iter().enumerate() {
        if !look {
            break;
        }
        if let Some((id, cast)) = subject(&c.action) {
            if let Some(k) = twins[i] {
                outs[i] = outs[k];
                continue;
            }
            outs[i] = explore_with(view, me, &c.action, id, cast, BUDGET, first_look(view, me), enough);
        }
    }
    if first_look(view, me) != (max_responses(), true) {
        for (i, c) in candidates.iter().enumerate() {
            let more = outs[i].is_some_and(|o| again(&o, view, base, false));
            if let (true, Some(k)) = (more, twins[i]) {
                outs[i] = outs[k];
            } else if let (true, Some((id, cast))) = (more, subject(&c.action)) {
                outs[i] = explore(view, me, &c.action, id, cast, BUDGET);
            }
        }
    }
    if let Some(i) = (0..n).find(|&i| outs[i].is_some_and(|o| o.wins) && wins_anyway(view, me, &candidates[i].action)) {
        // Certain only if the opponent can't answer it.
        if can_answer(view, me, other(me)) { v.prefer(i, n, Why::Wins) } else { v.force(i, Why::Wins) }
        return;
    }
    if let (true, Some(p)) = (idle, pass) {
        v.prefer(p, n, Why::Idle);
    }
    if land_now {
        let name = |i: usize| match &candidates[i].action {
            GameAction::PlayLand { object_id, .. } => view.objects.get(object_id).map(|o| o.name.clone()),
            _ => None,
        };
        let first = name(lands[0]);
        // Other land drops, and other uses of a land in hand (cycling,
        // channel), stay open beside it.
        let other_use = |i: usize| match &candidates[i].action {
            GameAction::PlayLand { .. } => true,
            a => subject(a).is_some_and(|(id, _)| is_land(&id) && view.objects.get(&id).is_some_and(|o| o.zone == Zone::Hand)),
        };
        let others: Vec<usize> = (0..n).filter(|i| !lands.contains(i) && other_use(*i)).collect();
        if others.is_empty() && lands.iter().all(|&i| name(i) == first) {
            v.prefer(lands[0], n, Why::Land);
        } else {
            for i in (0..n).filter(|i| !lands.contains(i) && !others.contains(i)) {
                v.lean(i, Why::LandFirst);
            }
            // A land that leaves fewer different spells castable this turn
            // than another land would is struck.
            let casts: Vec<Option<usize>> = lands.iter().map(|&i| castable_after(view, me, &candidates[i].action)).collect();
            let most = casts.iter().flatten().copied().max().unwrap_or(0);
            for (k, &i) in lands.iter().enumerate() {
                if casts[k].is_some_and(|c| c < most) {
                    v.lean(i, Why::LandColour);
                }
            }
        }
    }
    for (i, o) in outs.iter().enumerate() {
        let Some(o) = o else { continue };
        if o.nothing && o.effect == Effect::None {
            v.strike(i, Why::Nothing);
        } else if o.nothing {
            v.lean(i, Why::Nothing);
        } else if base.is_some_and(|b| o.harmful(view, b)) {
            v.lean(i, Why::Harmful);
        }
    }
    if let Some(p) = pass {
        if my_turn && empty && !land_now && view.phase == Phase::PostCombatMain {
            let open = |i: &usize| v.why(*i).is_none();
            // Only a permanent that adds to the board: a removal spell, a
            // sweeper or a borrowed creature may be worth keeping, and a second
            // copy of a legend adds nothing. An Aura has to add more than
            // itself, i.e. make a creature bigger or theirs smaller.
            let now = value(view, me);
            let adds = |i: usize| match &candidates[i].action {
                GameAction::CastSpell { object_id, .. } => {
                    let o = view.objects.get(object_id);
                    let aura = o.is_some_and(|o| o.card_types.subtypes.iter().any(|t| t == "Aura"));
                    o.is_some_and(|o| !has(o, CoreType::Sorcery) && !has(o, CoreType::Instant))
                        && outs[i].is_some_and(|o| o.board >= now + if aura { 2.5 } else { 0.5 })
                }
                _ => false,
            };
            let sorcery = (0..n).filter(open).any(|i| !instant_speed(view, &candidates[i].action) && adds(i));
            let hold = (0..n).filter(open).any(|i| instant_speed(view, &candidates[i].action));
            if sorcery && !hold {
                v.lean(p, Why::Unused);
            }
        }
    }
}

/// How many different cards I could cast after this land, its enters triggers
/// resolved (with one on the stack only instants could be: CR 307.1). None
/// when that needs a choice.
pub fn castable_after(view: &GameState, me: PlayerId, land: &GameAction) -> Option<usize> {
    let mut copy = copy(view);
    sim_apply(&mut copy, land.clone()).ok()?;
    for _ in 0..16 {
        if copy.stack.is_empty() || !matches!(copy.waiting_for, WaitingFor::Priority { .. }) {
            break;
        }
        sim_apply(&mut copy, GameAction::PassPriority).ok()?;
    }
    if !copy.stack.is_empty() || !matches!(copy.waiting_for, WaitingFor::Priority { player } if player == me) {
        return None;
    }
    let mut ids: Vec<ObjectId> = legal(&copy)
        .into_iter()
        .filter_map(|c| match c {
            GameAction::CastSpell { object_id, .. } => Some(object_id),
            _ => None,
        })
        .collect();
    ids.sort();
    ids.dedup();
    Some(ids.len())
}

fn targets(view: &GameState, me: PlayerId, candidates: &[CandidateAction], v: &mut Verdict) {
    let n = candidates.len();
    let cancel = candidates.iter().position(|c| matches!(c.action, GameAction::CancelCast));
    let now = value(view, me);
    let mut outs: Vec<Option<Outcome>> = vec![None; n];
    for (i, c) in candidates.iter().enumerate() {
        if Some(i) != cancel {
            outs[i] = explore_with(view, me, &c.action, ObjectId(u64::MAX), false, BUDGET, first_look(view, me), None);
        }
    }
    if first_look(view, me) != (max_responses(), true) {
        for (i, c) in candidates.iter().enumerate() {
            if outs[i].is_some_and(|o| again(&o, view, Some(now), true)) {
                outs[i] = explore(view, me, &c.action, ObjectId(u64::MAX), false, BUDGET);
            }
        }
    }
    if std::env::var_os("MTG_FLOOR_DEBUG").is_some() {
        eprintln!("floor targets now {now}: {:?}", outs.iter().map(|o| o.map(|o| (o.wins, o.nothing, o.best))).collect::<Vec<_>>());
    }
    if let Some(i) = (0..n).find(|&i| outs[i].is_some_and(|o| o.wins) && wins_anyway(view, me, &candidates[i].action)) {
        // Certain only if the opponent can't answer it.
        if can_answer(view, me, other(me)) { v.prefer(i, n, Why::Wins) } else { v.force(i, Why::Wins) }
        return;
    }
    small_targets(view, me, candidates, v);
    let ok = |o: &Option<Outcome>| o.is_some_and(|o| !o.harmful(view, now));
    if !outs.iter().any(ok) {
        return;
    }
    for (i, o) in outs.iter().enumerate() {
        if o.is_some() && !ok(o) {
            v.lean(i, Why::Harmful);
        }
    }
    // A choice that makes the spell do nothing (X=0, a target it can't
    // affect) is struck while a choice that does something, and costs neither
    // board nor life, is left. With the
    // spell already on the stack there is no "before" to compare with, so a
    // target or X that leaves the board's value where it is counts as nothing
    // when another one raises it.
    // An offer that costs mana, cards or counters is the seat's to refuse.
    let offer = matches!(view.waiting_for, WaitingFor::OptionalEffectChoice { .. } | WaitingFor::OptionalCostChoice { .. });
    let free = |o: &Outcome| o.board >= now - 0.01 && !(offer && o.paid);
    let does = |o: &Option<Outcome>| ok(o) && o.is_some_and(|o| o.effect == Effect::Seen && free(&o));
    let plain = matches!(
        view.waiting_for,
        WaitingFor::TargetSelection { .. } | WaitingFor::TriggerTargetSelection { .. } | WaitingFor::ChooseXValue { .. }
    );
    let raises = plain && outs.iter().any(|o| o.is_some_and(|o| o.best >= now + 0.5 && free(&o)));
    if outs.iter().any(does) || raises {
        for (i, o) in outs.iter().enumerate() {
            if o.is_some_and(|o| o.nothing && o.effect == Effect::None) {
                v.strike(i, Why::Nothing);
            } else if o.is_some_and(|o| o.nothing || raises && (o.best - now).abs() < 0.01) {
                v.lean(i, Why::Nothing);
            }
        }
    }
}

/// When every target on offer is a creature of the opponent's: advice against
/// all but the biggest (power plus toughness). From
/// experiments/2026-12-22-mtg-floor-target-and-land-search: a no-floor net
/// that took the biggest did better by 0.18 of the 4-unit win-loss scale.
fn small_targets(view: &GameState, me: PlayerId, candidates: &[CandidateAction], v: &mut Verdict) {
    let size = |c: &CandidateAction| {
        let id = match &c.action {
            GameAction::ChooseTarget { target: Some(engine::types::ability::TargetRef::Object(id)) } => id,
            GameAction::SelectTargets { targets } if targets.len() == 1 => match targets.first() {
                Some(engine::types::ability::TargetRef::Object(id)) => id,
                _ => return None,
            },
            _ => return None,
        };
        let o = view.objects.get(id)?;
        (o.zone == Zone::Battlefield && o.controller != me && has(o, CoreType::Creature)).then(|| o.power(engine::game::object_reads::Reader::Outside).unwrap_or(0) + o.toughness(engine::game::object_reads::Reader::Outside).unwrap_or(0))
    };
    let sizes: Vec<Option<i32>> = candidates.iter().map(|c| if matches!(c.action, GameAction::CancelCast) { Some(i32::MIN) } else { size(c) }).collect();
    let Some(sizes) = sizes.into_iter().collect::<Option<Vec<i32>>>() else { return };
    let Some(&top) = sizes.iter().max() else { return };
    if sizes.iter().filter(|s| **s != i32::MIN).count() < 2 {
        return;
    }
    for (i, s) in sizes.iter().enumerate() {
        if *s != i32::MIN && *s < top {
            v.lean(i, Why::SmallTarget);
        }
    }
}

/// Whether `p` may still change what is about to happen, as `me` sees it: any
/// card in hand (mine: only what works at instant speed), mana or not, since
/// some are cast for free or by tapping creatures; an ability on the board
/// other than for mana; a card in the graveyard or in exile that works from
/// there.
pub fn can_answer(view: &GameState, me: PlayerId, p: PlayerId) -> bool {
    use engine::game::mana_abilities::is_mana_source_ability;
    let instant = |o: &engine::game::game_object::GameObject| has(o, CoreType::Instant) || o.has_keyword(&Keyword::Flash);
    let elsewhere = |o: &engine::game::game_object::GameObject| {
        o.abilities.iter().any(|a| a.activation_zone.is_some())
            || o.keywords.iter().any(|k| {
                let k = format!("{k:?}");
                ["Flashback", "Escape", "JumpStart", "Aftermath", "Disturb", "Retrace", "Harmonize", "Mayhem", "Plot", "Foretell", "Embalm", "Eternalize", "Unearth", "Encore", "Scavenge"]
                    .iter()
                    .any(|x| k.starts_with(x))
            })
    };
    view.objects.values().any(|o| match o.zone {
        Zone::Hand => o.owner == p && (p != me || instant(o)),
        Zone::Battlefield => o.controller == p && o.abilities.iter().any(|a| !is_mana_source_ability(a)),
        Zone::Graveyard => o.owner == p && elsewhere(o),
        // Adventures, plotted and foretold cards, "you may play it this turn".
        Zone::Exile => o.owner == p && (o.face_down || elsewhere(o) || !o.casting_permissions.is_empty()),
        _ => false,
    })
}

/// Whether combat damage to `p` is sure to go by the numbers: nobody there can
/// answer, there is no emblem, and no permanent on either side has a rule of its
/// own (prevention, "can't lose the game", an attacker that exiles itself),
/// which [`Declaration`] doesn't read.
pub fn by_numbers(view: &GameState, me: PlayerId, p: PlayerId) -> bool {
    let rules = |o: &engine::game::game_object::GameObject| {
        o.static_definitions.iter_unchecked().next().is_some()
            // Most lands' other rules are "enters tapped" and the like.
            || !has(o, CoreType::Land) && (o.replacement_definitions.iter_unchecked().next().is_some() || o.trigger_definitions.iter_unchecked().next().is_some())
    };
    !can_answer(view, me, p) && !view.objects.values().any(|o| o.zone == Zone::Command || o.zone == Zone::Battlefield && rules(o))
}

/// The floor applied to a net's decision: a forced option leaves only itself,
/// struck ones are taken off (`u16::MAX`) unless that would leave nothing, and
/// what it leans against is left in `advice`. Returns true when the floor forced
/// the play.
pub fn apply(d: &mut crate::play::PlayDecision) -> bool {
    let live = |ids: &[u16]| ids.iter().filter(|&&x| x != u16::MAX).count();
    d.advice.clear();
    if live(&d.ids) < 2 {
        return false;
    }
    let v = judge(d.world.as_deref().unwrap_or(&d.view), d.me, &d.candidates, d.step.as_ref());
    d.advice = v.advice(d.ids.len());
    if let Some((i, _)) = v.forced {
        if d.ids[i] != u16::MAX {
            for (k, id) in d.ids.iter_mut().enumerate() {
                if k != i {
                    *id = u16::MAX;
                }
            }
            return true;
        }
    }
    let before = d.ids.clone();
    for &(i, _) in &v.struck {
        d.ids[i] = u16::MAX;
    }
    if live(&d.ids) == 0 {
        d.ids = before;
    }
    false
}

/// From the declaration so far: every creature still to ask about that can
/// attack the player does; is that lethal however the defender blocks?
pub fn lethal_from(d: &Declaration) -> bool {
    let at_player = |opts: &[To]| opts.iter().position(|t| matches!(t, To::Attack(AttackTarget::Player(_))));
    let mut c = d.clone();
    loop {
        let opts = c.options();
        let j = at_player(&opts).unwrap_or(0);
        let kills = c.surely_kills(opts[j]);
        if !c.choose(j) {
            return kills;
        }
    }
}

/// `certain`: the damage goes by the numbers ([`by_numbers`]), so that lethal
/// and sure death are facts; otherwise they are advice.
pub fn combat_step(d: &Declaration, certain: bool, v: &mut Verdict) {
    let opts = d.options();
    if d.is_block() {
        // Even the best blocks still to come leave me dead.
        let dead: Vec<bool> = opts.iter().map(|to| d.surely_dead(*to)).collect();
        if dead.iter().any(|x| !x) {
            for (k, _) in dead.iter().enumerate().filter(|(_, x)| **x) {
                if certain { v.strike(k, Why::Survive) } else { v.lean(k, Why::Survive) }
            }
        }
        // From one fight's numbers (opts[0] is "doesn't block").
        if opts.iter().skip(1).any(|to| d.free_block(*to)) {
            v.lean(0, Why::FreeBlock);
        }
        for (k, to) in opts.iter().enumerate().skip(1) {
            if d.needless_chump(*to) {
                v.lean(k, Why::NeedlessChump);
            }
        }
        return;
    }
    if let Some(k) = opts.iter().position(|t| matches!(t, To::Attack(AttackTarget::Player(_)))) {
        if lethal_from(d) {
            if certain { v.force(k, Why::Lethal) } else { v.prefer(k, opts.len(), Why::Lethal) }
            return;
        }
    }
    // The counter-attack kills me (creatures not asked yet stay home).
    if !d.swing_back_kills(To::Stay) {
        for (k, to) in opts.iter().enumerate().skip(1) {
            if d.swing_back_kills(*to) {
                v.lean(k, Why::SwingBack);
            }
        }
    }
    // From one fight's numbers (opts[0] is "stays home").
    for (k, to) in opts.iter().enumerate().skip(1) {
        if d.lost_attacker(*to) {
            v.lean(k, Why::LostAttacker);
        } else if d.free_attack(*to) && !v.leans.iter().any(|l| l.0 == k) {
            v.lean(0, Why::FreeAttack);
        }
    }
}

/// Pick among what the verdict and its advice leave: the floor's own play,
/// else the best by `scores` (the heuristic's), or uniformly at random.
pub fn pick(v: &Verdict, n: usize, scores: &[f32], random: Option<&mut ChaCha8Rng>) -> usize {
    let allowed = v.follow(n);
    if allowed.len() == 1 {
        return allowed[0];
    }
    if let Some(rng) = random {
        return allowed[rng.random_range(0..allowed.len())];
    }
    *allowed
        .iter()
        .max_by(|&&a, &&b| scores.get(a).copied().unwrap_or(0.0).total_cmp(&scores.get(b).copied().unwrap_or(0.0)).then(b.cmp(&a)))
        .unwrap_or(&0)
}

// ── the auditor (traced room games) ──────────────────────────────────────────

/// The floor's opinion of a choice already made, for traced games (see
/// `mtg_room::game::set_auditor`): "missed:REASON" when the floor would have
/// played something else, "broke:REASON" when the choice is one it strikes,
/// "against:REASON" when it is one it advises against,
/// "floor:REASON" when the choice is the one it plays, None otherwise.
/// Attacks and blocks are judged whole, from the declaration chosen.
pub fn audit(view: &GameState, me: PlayerId, candidates: &[CandidateAction], chosen: &GameAction) -> Option<String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| audit_inner(view, me, candidates, chosen))).ok().flatten()
}

fn audit_inner(view: &GameState, me: PlayerId, candidates: &[CandidateAction], chosen: &GameAction) -> Option<String> {
    match chosen {
        GameAction::DeclareAttackers { attacks, .. } => return audit_attack(view, me, attacks),
        GameAction::DeclareBlockers { assignments } => return audit_block(view, me, assignments),
        _ => {}
    }
    let v = judge(view, me, candidates, None);
    let i = candidates.iter().position(|c| c.action == *chosen)?;
    match v.why(i) {
        Some((true, w)) => Some(format!("floor:{}", w.name())),
        Some((false, w)) if v.forced.is_some() => Some(format!("missed:{}", w.name())),
        Some((false, w)) if v.is_struck(i) => Some(format!("broke:{}", w.name())),
        Some((false, w)) => Some(format!("against:{}", w.name())),
        // A decision the floor has nothing to say about (open: the options it
        // neither strikes nor leans against).
        None => {
            let open = (0..candidates.len()).filter(|&k| v.why(k).is_none()).count();
            (open >= 2).then(|| format!("open:{open}"))
        }
    }
}

/// Steps of this declaration where the floor has nothing against two or more
/// options.
fn open_steps(view: &GameState, me: PlayerId, want: impl Fn(ObjectId) -> To) -> usize {
    let Some(mut d) = Declaration::start(view, me) else { return 0 };
    let mut open = 0;
    loop {
        let Some(id) = d.asked() else { return open };
        let opts = d.options();
        let mut v = Verdict::default();
        combat_step(&d, true, &mut v);
        if v.forced.is_none() && opts.len() - v.struck.len() - v.leans.len() >= 2 {
            open += 1;
        }
        let k = opts.iter().position(|t| *t == want(id)).unwrap_or(0);
        if !d.choose(k) {
            return open;
        }
    }
}

/// Walk a declaration to the attacks (or blocks) chosen and return its start,
/// its last step and the option taken there, or None if the declaration
/// doesn't fit the steps.
fn walk(view: &GameState, me: PlayerId, want: impl Fn(ObjectId) -> To) -> Option<(Declaration, Declaration, To)> {
    let mut d = Declaration::start(view, me)?;
    let start = d.clone();
    loop {
        let id = d.asked()?;
        let opts = d.options();
        let k = opts.iter().position(|t| *t == want(id)).unwrap_or(0);
        let last = d.clone();
        if !d.choose(k) {
            return Some((start, last, opts[k]));
        }
    }
}

fn audit_attack(view: &GameState, me: PlayerId, attacks: &[(ObjectId, AttackTarget)]) -> Option<String> {
    let (start, last, to) = walk(view, me, |id| attacks.iter().find(|a| a.0 == id).map_or(To::Stay, |a| To::Attack(a.1)))?;
    let lethal = lethal_from(&start);
    if lethal && last.surely_kills(to) {
        return Some("floor:lethal_attack".into());
    }
    if lethal {
        return Some("missed:lethal_attack".into());
    }
    let (_, home, stay) = walk(view, me, |_| To::Stay)?;
    if last.swing_back_kills(to) && !home.swing_back_kills(stay) {
        return Some("against:swing_back".into());
    }
    let open = open_steps(view, me, |id| attacks.iter().find(|a| a.0 == id).map_or(To::Stay, |a| To::Attack(a.1)));
    (open > 0).then(|| format!("open:attack:{open}"))
}

fn audit_block(view: &GameState, me: PlayerId, blocks: &[(ObjectId, ObjectId)]) -> Option<String> {
    let (_, last, to) = walk(view, me, |id| blocks.iter().find(|b| b.0 == id).map_or(To::Stay, |b| To::Block(b.1)))?;
    if !last.surely_dead(to) {
        let open = open_steps(view, me, |id| blocks.iter().find(|b| b.0 == id).map_or(To::Stay, |b| To::Block(b.1)));
        return (open > 0).then(|| format!("open:block:{open}"));
    }
    // Could some blocks have kept me alive? Block greedily by the floor's rule.
    let mut d = Declaration::start(view, me)?;
    loop {
        let opts = d.options();
        let k = (0..opts.len()).find(|&k| !d.surely_dead(opts[k]))?;
        if !d.choose(k) {
            return Some(if by_numbers(view, me, me) { "broke:survive" } else { "against:survive" }.into());
        }
    }
}

// ── room agents ──────────────────────────────────────────────────────────────

/// `floor`: the floor, and the heuristic's scores among what it leaves open
/// (`floor:random`: uniformly at random instead). Drafts and builds as the
/// heuristic.
pub struct FloorAgent {
    spec: String,
    random: bool,
    fallback: HeuristicAgent,
}

/// `allin`: attacks the player with everything it can, never blocks, plays
/// lands, passes otherwise (the attacker in block puzzles).
pub struct AllInAgent {
    fallback: HeuristicAgent,
}

/// Room agents of this module: `floor[:random]`, `allin`.
pub fn factory(spec: &str, cards: &Arc<CardPool>, _seed: u64) -> Option<Result<Box<dyn Agent>, String>> {
    let (kind, arg) = spec.split_once(':').unwrap_or((spec, ""));
    match kind {
        "floor" => Some(match arg {
            "" | "random" => Ok(Box::new(FloorAgent { spec: spec.into(), random: arg == "random", fallback: HeuristicAgent::new(Arc::clone(cards)) }) as Box<dyn Agent>),
            _ => Err(format!("floor: unknown option '{arg}' (floor or floor:random)")),
        }),
        "allin" => Some(Ok(Box::new(AllInAgent { fallback: HeuristicAgent::new(Arc::clone(cards)) }))),
        _ => None,
    }
}

impl Agent for FloorAgent {
    fn label(&self) -> String {
        self.spec.clone()
    }

    fn pick(&mut self, obs: &PickObs, rng: &mut ChaCha8Rng) -> Decided {
        self.fallback.pick(obs, rng)
    }

    fn build(&mut self, obs: &BuildObs, rng: &mut ChaCha8Rng) -> Built {
        self.fallback.build(obs, rng)
    }

    fn act(&mut self, obs: &PlayObs, rng: &mut ChaCha8Rng) -> Decided {
        let view = obs.view();
        let me = obs.seat;
        let n = obs.candidates.len();
        if n > 1 {
            if let Some(mut d) = Declaration::start(view, me) {
                loop {
                    let cands = d.candidates();
                    let v = judge(view, me, &cands, Some(&d));
                    let mut h = mtg_room::heuristic::score_actions(view, me, &cands);
                    let stay = h[0];
                    h.iter_mut().for_each(|x| *x -= stay);
                    let k = pick(&v, cands.len(), &h, self.random.then_some(&mut *rng));
                    if !d.choose(k) {
                        let action = d.finish(view);
                        let index = obs.candidates.iter().position(|c| c.action == action).unwrap_or(0);
                        return Decided { index, weights: Vec::new(), free: Some(action) };
                    }
                }
            }
        }
        let v = judge(&obs.world(), me, obs.candidates, None);
        let h = mtg_room::heuristic::score_actions(view, me, obs.candidates);
        let k = pick(&v, n, &h, self.random.then_some(&mut *rng));
        // The viewer's weights: 1 for the floor's own play, 0 for what it
        // struck, the heuristic's score otherwise.
        let w = (0..n)
            .map(|i| match v.why(i) {
                Some((true, _)) => 1.0,
                Some((false, _)) => 0.0,
                // Kept above 0 so the viewer (and a puzzle's "open:" goal) can
                // tell an open option from a struck one.
                None => h[i].max(1e-3),
            })
            .collect();
        Decided::weighted(k, w)
    }
}

impl Agent for AllInAgent {
    fn label(&self) -> String {
        "allin".into()
    }

    fn pick(&mut self, obs: &PickObs, rng: &mut ChaCha8Rng) -> Decided {
        self.fallback.pick(obs, rng)
    }

    fn build(&mut self, obs: &BuildObs, rng: &mut ChaCha8Rng) -> Built {
        self.fallback.build(obs, rng)
    }

    fn act(&mut self, obs: &PlayObs, _rng: &mut ChaCha8Rng) -> Decided {
        let view = obs.view();
        if let WaitingFor::DeclareAttackers { valid_attacker_ids, .. } = &view.waiting_for {
            let attacks: Vec<(ObjectId, AttackTarget)> = valid_attacker_ids.iter().map(|id| (*id, AttackTarget::Player(other(obs.seat)))).collect();
            let action = GameAction::DeclareAttackers { attacks, bands: Vec::new() };
            let index = obs.candidates.iter().position(|c| c.action == action).unwrap_or(0);
            return Decided { index, weights: Vec::new(), free: Some(action) };
        }
        let pref = |a: &GameAction| match a {
            GameAction::DeclareBlockers { assignments } if assignments.is_empty() => 3,
            GameAction::PlayLand { .. } => 2,
            GameAction::MulliganDecision { choice: MulliganChoice::Keep } => 2,
            GameAction::ChooseStartingPlayer { .. } => 1,
            GameAction::PassPriority => 1,
            _ => 0,
        };
        let i = (0..obs.candidates.len()).max_by_key(|&i| (pref(&obs.candidates[i].action), std::cmp::Reverse(i))).unwrap_or(0);
        Decided::bare(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_of_five_are_kept_and_the_engine_shows_seven() {
        // First hand, and after one mulligan: 2 to 5 lands of 7.
        for taken in [0, 1] {
            let kept: Vec<usize> = (0..=7).filter(|&lands| keeps(7, taken, lands)).collect();
            assert_eq!(kept, vec![2, 3, 4, 5]);
        }
        // After two, whatever comes.
        assert!((0..=7).all(|lands| keeps(7, 2, lands) && keeps(7, 3, lands)));
    }

    #[test]
    fn advice_can_be_overruled_and_facts_cannot() {
        let mut v = Verdict::default();
        v.strike(0, Why::Nothing);
        v.lean(1, Why::Unused);
        v.lean(2, Why::Harmful);
        // A net chooses among 1 to 3, at a price; without one the advice is followed.
        assert_eq!(v.allowed(4), vec![1, 2, 3]);
        assert_eq!(v.penalties(4), vec![0.0, 1.0, 3.0, 0.0]);
        assert_eq!(v.follow(4), vec![3]);
        // Advice against everything left is no advice.
        assert_eq!(v.follow(3), vec![1, 2]);
        // Leaning towards one option leaves the others open.
        let mut v = Verdict::default();
        v.prefer(1, 3, Why::Keep);
        assert_eq!((v.allowed(3), v.follow(3)), (vec![0, 1, 2], vec![1]));
    }
}

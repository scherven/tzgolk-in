//! The floor: the plays a competent player never gets wrong, and the moves a
//! competent player never makes. Everything else is a real decision, left to
//! whoever plays the seat (a net, search, or a simple default).
//!
//! At each decision [`judge`] looks at what the seat sees and returns a
//! [`Verdict`]: candidates it strikes, or one it plays outright, each with a
//! reason ([`Why`]). What it neither strikes nor plays is open. A seat played
//! with the floor (`combat::FLOOR` in selfplay, `floor` in the room) is asked
//! only when two or more options are open, and only those decisions become
//! training data.
//!
//! The rules:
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
//!   one is still the seat's decision.
//! - **Does nothing**: a spell or ability that, every way it can resolve,
//!   changes nothing but its cost is struck (`timing.rs` fingerprint, and what
//!   that leaves out: see [`Start::effect`]).
//! - **Harmful**: one whose best outcome leaves the seat worse off than
//!   passing (by [`Start::score`]: creatures' power and toughness left, other
//!   permanents, life, and cards and lands gained) is struck, if every way it
//!   can go was looked at; so is a target that leaves the seat worse
//!   off than doing nothing while another target doesn't.
//! - **LandColour**: of two different lands, one that leaves fewer different
//!   spells castable this turn is struck.
//! - **Cancel**: cancelling a cast, at any prompt of it, is struck while
//!   anything else is offered. Modes, X, optional costs and optional
//!   effects (up to 12 options) are judged as targets are.
//! - **Unused mana**: in the seat's own second main phase with an empty stack,
//!   passing is struck while a sorcery-speed spell is castable and the seat has
//!   nothing it could do at instant speed instead.
//! - **Lethal attack**: if every creature that can attack the player doing so
//!   is lethal however the defender blocks (lifelink blockers included), each
//!   attacks the player.
//! - **Swing back**: an attack that lets the opponent's counter-attack kill
//!   the seat, when staying home would not, is struck.
//! - **Survive**: a block step option after which no blocks can keep the seat
//!   alive is struck while one exists that can.
//!
//! Hidden information is not modelled: the rules read the board the seat sees.

use std::sync::Arc;

use engine::ai_support::{legal_actions, CandidateAction};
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
    Cancel,
    Unused,
    Lethal,
    SwingBack,
    Survive,
}

impl Why {
    pub const ALL: [Why; 15] = [
        Why::First, Why::Mulligan, Why::Keep, Why::Wins, Why::Idle, Why::Land, Why::LandFirst, Why::LandColour, Why::Nothing, Why::Harmful,
        Why::Cancel, Why::Unused, Why::Lethal, Why::SwingBack, Why::Survive,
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
            Why::Cancel => "cancel",
            Why::Unused => "unused_mana",
            Why::Lethal => "lethal_attack",
            Why::SwingBack => "swing_back",
            Why::Survive => "survive",
        }
    }
}

/// What the floor does at one decision.
#[derive(Clone, Debug, Default)]
pub struct Verdict {
    /// Candidates the seat may not choose.
    pub struck: Vec<(usize, Why)>,
    /// The candidate the floor plays.
    pub forced: Option<(usize, Why)>,
}

impl Verdict {
    fn strike(&mut self, i: usize, why: Why) {
        if !self.struck.iter().any(|s| s.0 == i) {
            self.struck.push((i, why));
        }
    }

    fn force(&mut self, i: usize, why: Why) {
        self.forced = Some((i, why));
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

    /// Why candidate `i` is not open, if it isn't.
    pub fn why(&self, i: usize) -> Option<(bool, Why)> {
        if let Some((f, w)) = self.forced {
            return Some((f == i, w));
        }
        self.struck.iter().find(|s| s.0 == i).map(|s| (false, s.1))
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
    /// For `effect`, when the stack was empty.
    before: Option<Effects>,
}

/// How much an action was seen to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effect {
    None,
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
}

impl Source {
    fn of(s: &GameState, id: ObjectId) -> Option<Source> {
        let o = s.objects.get(&id)?;
        Some(Source {
            zone: o.zone,
            counters: o.counters(Reader::Outside).values().sum(),
            loyalty: o.loyalty(Reader::Outside).unwrap_or(0),
            size: o.power(Reader::Outside).unwrap_or(0) + o.toughness(Reader::Outside).unwrap_or(0),
        })
    }

    /// Something the ability did for its own source: costs only tap it, take
    /// counters off it or put it away (CR 602.2b, 606.4: adding loyalty is a
    /// cost too, but one worth paying).
    fn better_than(&self, was: &Source) -> bool {
        self.counters > was.counters
            || self.loyalty > was.loyalty
            || self.size > was.size
            || (self.zone != was.zone && matches!(self.zone, Zone::Battlefield | Zone::Hand))
    }
}

impl Effects {
    fn of(s: &GameState, skip: ObjectId) -> Effects {
        Effects {
            seen: fingerprint(s, skip),
            libraries: s.players.iter().map(|p| p.library.iter().copied().collect()).collect(),
            shields: s.pending_damage_replacements.len(),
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
        value(s, self.me) + CARD * self.cards(s, 0) as f32 - 1.5 * self.cards(s, 1) as f32 + lands as f32 + 2.0 * used as f32
    }

    /// What changed besides the cost. Seen: the fingerprint, damage prevention
    /// once there are attackers, what the ability did for its own source.
    /// Hidden: only a library was looked through or reordered. What was found
    /// depends on cards the seat can't see, so that is not nothing, but no
    /// sign that it helps either (a land put on top is the next draw).
    fn effect(&self, s: &GameState) -> Effect {
        let Some(b) = &self.before else { return Effect::None };
        let now = Effects::of(s, self.skip);
        let attacked = s.combat.as_ref().is_some_and(|c| !c.attackers.is_empty());
        if b.seen != now.seen
            || (attacked && now.shields > b.shields)
            || b.source.as_ref().zip(now.source.as_ref()).is_some_and(|(b, n)| n.better_than(b))
        {
            Effect::Seen
        } else if b.libraries != now.libraries {
            Effect::Hidden
        } else {
            Effect::None
        }
    }
}

/// The ways one action can play out, explored on a copy.
#[derive(Clone, Copy, Debug)]
pub struct Outcome {
    /// Some branch wins the game for the seat.
    pub wins: bool,
    /// Every branch resolved and changed nothing but the cost.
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
    /// Every branch was played out, so nothing better was missed.
    pub complete: bool,
}

/// Where a line of play ends up.
#[derive(Clone, Copy)]
struct End {
    score: f32,
    board: f32,
    wins: bool,
}

struct Explorer<'a> {
    me: PlayerId,
    start: &'a Start,
    /// A cast: the card becoming a permanent is its effect (CR 608.3).
    cast: bool,
    budget: usize,
    effect: Effect,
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
        let end = |e: &Self, s: &GameState, wins| Some(End { score: e.start.score(s), board: value(s, e.me), wins });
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
                    if responses < max_responses() && self.budget > 0 {
                        let answers = respond_options(&s);
                        if !answers.is_empty() {
                            return self.choose(s, depth, responses, clean, answers);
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
                    let options = legal(&s);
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
        for a in options {
            let passing = matches!(a, GameAction::PassPriority);
            // Passing on a stack costs no budget: it is the line explored anyway.
            if !passing || !at_priority {
                if self.budget == 0 {
                    // Out of budget among responses: the line read so far
                    // stands, but no win is certified (`seen < total`).
                    if !at_priority {
                        self.unknown = true;
                    }
                    break;
                }
                self.budget -= 1;
            }
            let mut branch = copy(&s);
            NODES.with(|n| n.set(n.get() + 1));
            if sim_apply(&mut branch, a).is_err() {
                seen += 1;
                continue;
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
            if mine && e.wins {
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
    // A panic in the copy (an engine invariant tripped by a resampled card,
    // say) means "unknown", never the end of the real game.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| explore_inner(view, me, action, skip, cast, budget))) {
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

fn explore_inner(view: &GameState, me: PlayerId, action: &GameAction, skip: ObjectId, cast: bool, budget: usize) -> Option<Outcome> {
    let start = Start::of(view, me, skip);
    let mut copy = copy(view);
    NODES.with(|n| n.set(n.get() + 1));
    sim_apply(&mut copy, action.clone()).ok()?;
    let mut e = Explorer { me, start: &start, cast, budget, effect: Effect::None, unknown: false, end: None };
    e.run(copy, 0);
    let end = e.end?;
    Some(Outcome {
        wins: end.wins,
        nothing: e.effect == Effect::None && !e.unknown && !end.wins && view.stack.is_empty(),
        effect: e.effect,
        best: end.score,
        board: end.board,
        complete: !e.unknown,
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
    *N.get_or_init(|| std::env::var("MTG_FLOOR_RESPONSES").ok().and_then(|v| v.parse().ok()).unwrap_or(2))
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
    }
    v
}

thread_local! {
    /// Seconds by piece of the look-ahead on this thread (for `prof`).
    static PIECES: std::cell::RefCell<[f64; 4]> = const { std::cell::RefCell::new([0.0; 4]) };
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
        let line: Vec<String> = rows.iter().take(25).map(|(k, (c, t, n))| format!("{k} {c} {t:.2}s {n}")).collect();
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
    let mut v = judge_rules(view, me, candidates, step);
    // A cast once begun is finished: cancelling at any prompt of it (costs,
    // targets, modes, X) is struck while something else is offered. The
    // choice to cast was made at priority; cancelling there only loops
    // (cast, cancel, cast again: seen with a free-cast offer and a
    // sacrifice cost).
    if v.forced.is_none() && candidates.len() >= 2 {
        if let Some(c) = candidates.iter().position(|c| matches!(c.action, GameAction::CancelCast)) {
            if !v.is_struck(c) {
                v.strike(c, Why::Cancel);
            }
        }
    }
    v
}

fn judge_rules(view: &GameState, me: PlayerId, candidates: &[CandidateAction], step: Option<&Declaration>) -> Verdict {
    let mut v = Verdict::default();
    if candidates.len() < 2 {
        return v;
    }
    if let Some(d) = step {
        combat_step(d, &mut v);
    } else {
        match &view.waiting_for {
            WaitingFor::ChooseStartingPlayer { .. } => {
                if let Some(i) = candidates.iter().position(|c| matches!(c.action, GameAction::ChooseStartingPlayer { player } if player == me)) {
                    v.force(i, Why::First);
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
    }
    if v.forced.is_none() && v.struck.len() >= candidates.len() {
        v.struck.clear();
    }
    v
}

/// Keep `seen` cards, `taken` of which go back, with `lands` lands among them?
fn keeps(seen: usize, taken: usize, lands: usize) -> bool {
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
        v.force(keep, Why::Keep);
    } else {
        v.force(again, Why::Mulligan);
    }
}

fn priority(view: &GameState, me: PlayerId, candidates: &[CandidateAction], v: &mut Verdict) {
    let n = candidates.len();
    let my_turn = view.active_player == me;
    let empty = view.stack.is_empty();
    let pass = candidates.iter().position(|c| matches!(c.action, GameAction::PassPriority));
    let main = matches!(view.phase, Phase::PreCombatMain | Phase::PostCombatMain);
    let idle = empty && (matches!(view.phase, Phase::Upkeep | Phase::Draw) || (my_turn && matches!(view.phase, Phase::End | Phase::Cleanup)));
    let lands: Vec<usize> = (0..n).filter(|&i| matches!(candidates[i].action, GameAction::PlayLand { .. })).collect();
    let land_now = my_turn && empty && main && !lands.is_empty();

    // What each spell and ability would do. In an idle step only a win
    // could change the floor's play (it passes there), so it looks ahead
    // only while the opponent is at 10 life or less.
    let opp_life = view.players.iter().filter(|p| p.id != me).map(|p| p.life).min().unwrap_or(i32::MAX);
    let look = !idle || pass.is_none() || opp_life <= 10;
    let mut outs: Vec<Option<Outcome>> = vec![None; n];
    for (i, c) in candidates.iter().enumerate() {
        if !look {
            break;
        }
        if let Some((id, cast)) = subject(&c.action) {
            outs[i] = explore(view, me, &c.action, id, cast, BUDGET);
        }
    }
    if let Some(i) = outs.iter().position(|o| o.is_some_and(|o| o.wins)) {
        v.force(i, Why::Wins);
        return;
    }
    if idle {
        if let Some(p) = pass {
            v.force(p, Why::Idle);
            return;
        }
    }
    if land_now {
        let name = |i: usize| match &candidates[i].action {
            GameAction::PlayLand { object_id, .. } => view.objects.get(object_id).map(|o| o.name.clone()),
            _ => None,
        };
        let first = name(lands[0]);
        if lands.iter().all(|&i| name(i) == first) {
            v.force(lands[0], Why::Land);
        } else {
            for i in (0..n).filter(|i| !lands.contains(i)) {
                v.strike(i, Why::LandFirst);
            }
            // A land that leaves fewer different spells castable this turn
            // than another land would is struck.
            let casts: Vec<Option<usize>> = lands.iter().map(|&i| castable_after(view, me, &candidates[i].action)).collect();
            let most = casts.iter().flatten().copied().max().unwrap_or(0);
            for (k, &i) in lands.iter().enumerate() {
                if casts[k].is_some_and(|c| c < most) {
                    v.strike(i, Why::LandColour);
                }
            }
        }
        return;
    }
    // Passing is the baseline a spell or ability must not fall below.
    let base = if empty {
        Some(value(view, me))
    } else {
        pass.and_then(|p| {
            let mut copy = copy(view);
            sim_apply(&mut copy, candidates[p].action.clone()).ok()?;
            let start = Start::of(view, me, ObjectId(u64::MAX));
            let mut e = Explorer { me, start: &start, cast: false, budget: BUDGET, effect: Effect::None, unknown: false, end: None };
            e.run(copy, 0);
            e.end.map(|e| e.score)
        })
    };
    for (i, o) in outs.iter().enumerate() {
        let Some(o) = o else { continue };
        if o.nothing {
            v.strike(i, Why::Nothing);
        } else if o.complete && base.is_some_and(|b| o.best < b - 0.5) {
            v.strike(i, Why::Harmful);
        }
    }
    if let Some(p) = pass {
        if my_turn && empty && view.phase == Phase::PostCombatMain {
            let open = |i: &usize| !v.is_struck(*i);
            // One paid for with board or life isn't what mana is wasted without.
            let now = value(view, me);
            let free = |i: usize| outs[i].is_none_or(|o| o.board >= now - 0.5);
            let sorcery = (0..n).filter(open).any(|i| matches!(candidates[i].action, GameAction::CastSpell { .. }) && !instant_speed(view, &candidates[i].action) && free(i));
            let hold = (0..n).filter(open).any(|i| instant_speed(view, &candidates[i].action));
            if sorcery && !hold {
                v.strike(p, Why::Unused);
            }
        }
    }
}

/// How many different cards I could cast after this land, its enters triggers
/// resolved (with one on the stack only instants could be: CR 307.1). None
/// when that needs a choice.
fn castable_after(view: &GameState, me: PlayerId, land: &GameAction) -> Option<usize> {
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
            outs[i] = explore(view, me, &c.action, ObjectId(u64::MAX), false, BUDGET);
        }
    }
    if std::env::var_os("MTG_FLOOR_DEBUG").is_some() {
        eprintln!("floor targets now {now}: {:?}", outs.iter().map(|o| o.map(|o| (o.wins, o.nothing, o.best))).collect::<Vec<_>>());
    }
    if let Some(i) = outs.iter().position(|o| o.is_some_and(|o| o.wins)) {
        v.force(i, Why::Wins);
        return;
    }
    let ok = |o: &Option<Outcome>| o.is_some_and(|o| o.best >= now - 0.5);
    if !outs.iter().any(ok) {
        return;
    }
    for (i, o) in outs.iter().enumerate() {
        if o.is_some_and(|o| o.complete) && !ok(o) {
            v.strike(i, Why::Harmful);
        }
    }
    // A choice that makes the spell do nothing (X=0, a target it can't
    // affect) is struck while a choice that does something, and costs neither
    // board nor life, is left. With the
    // spell already on the stack there is no "before" to compare with, so a
    // target or X that leaves the board's value where it is counts as nothing
    // when another one raises it.
    let free = |o: &Outcome| o.board >= now - 0.01;
    let does = |o: &Option<Outcome>| ok(o) && o.is_some_and(|o| o.effect == Effect::Seen && free(&o));
    let plain = matches!(
        view.waiting_for,
        WaitingFor::TargetSelection { .. } | WaitingFor::TriggerTargetSelection { .. } | WaitingFor::ChooseXValue { .. }
    );
    let raises = plain && outs.iter().any(|o| o.is_some_and(|o| o.best >= now + 0.5 && free(&o)));
    if outs.iter().any(does) || raises {
        for (i, o) in outs.iter().enumerate() {
            if o.is_some_and(|o| o.nothing || (raises && (o.best - now).abs() < 0.01)) {
                v.strike(i, Why::Nothing);
            }
        }
    }
    if let Some(c) = cancel {
        v.strike(c, Why::Cancel);
    }
}

/// The floor applied to a net's decision, as `PlayGame` applies it in
/// FLOOR mode: a forced option leaves only itself, struck ones are taken off
/// (`u16::MAX`) unless that would leave nothing. Returns true when the floor
/// forced the play.
pub fn apply(d: &mut crate::play::PlayDecision) -> bool {
    let live = |ids: &[u16]| ids.iter().filter(|&&x| x != u16::MAX).count();
    if live(&d.ids) < 2 {
        return false;
    }
    let v = judge(d.world.as_deref().unwrap_or(&d.view), d.me, &d.candidates, d.step.as_ref());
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

fn combat_step(d: &Declaration, v: &mut Verdict) {
    let opts = d.options();
    if d.is_block() {
        // Even the best blocks still to come leave me dead.
        let dead: Vec<bool> = opts.iter().map(|to| d.surely_dead(*to)).collect();
        if dead.iter().any(|x| !x) {
            for (k, _) in dead.iter().enumerate().filter(|(_, x)| **x) {
                v.strike(k, Why::Survive);
            }
        }
        return;
    }
    if let Some(k) = opts.iter().position(|t| matches!(t, To::Attack(AttackTarget::Player(_)))) {
        if lethal_from(d) {
            v.force(k, Why::Lethal);
            return;
        }
    }
    // The counter-attack kills me (creatures not asked yet stay home).
    if !d.swing_back_kills(To::Stay) {
        for (k, to) in opts.iter().enumerate().skip(1) {
            if d.swing_back_kills(*to) {
                v.strike(k, Why::SwingBack);
            }
        }
    }
}

/// Pick among what the verdict leaves: the floor's own play, else the best
/// by `scores` (the heuristic's), or uniformly at random.
pub fn pick(v: &Verdict, n: usize, scores: &[f32], random: Option<&mut ChaCha8Rng>) -> usize {
    let allowed = v.allowed(n);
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
        Some((false, w)) => Some(format!("broke:{}", w.name())),
        // A decision the floor leaves to the player: what a net trains on.
        None => {
            let open = (0..candidates.len()).filter(|&k| v.why(k).is_none()).count();
            (open >= 2).then(|| format!("open:{open}"))
        }
    }
}

/// Steps of this declaration where the floor leaves two or more options.
fn open_steps(view: &GameState, me: PlayerId, want: impl Fn(ObjectId) -> To) -> usize {
    let Some(mut d) = Declaration::start(view, me) else { return 0 };
    let mut open = 0;
    loop {
        let Some(id) = d.asked() else { return open };
        let opts = d.options();
        let mut v = Verdict::default();
        combat_step(&d, &mut v);
        if v.forced.is_none() && opts.len() - v.struck.len() >= 2 {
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
        return Some("broke:swing_back".into());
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
            return Some("broke:survive".into());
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
}

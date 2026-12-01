//! Observation encoder for the network (TRAINING.md §3).
//!
//! `encode(state, perspective)` turns what one seat can see into two parts:
//!
//! - `dense`: `D_DENSE` small non-negative integers (`u8`). The network input
//!   is `dense[i] as f32 * SCALE[i]`; the scales are fixed here and exported to
//!   Python through `schema()`, so the shard stores bytes, not floats.
//! - `cards`: a list of row indices into a card table of `N_CARD_ROWS` rows
//!   (sections × card ids). The network sums one learned embedding row per
//!   entry (an `EmbeddingBag`), which is a linear layer over a huge but very
//!   sparse multi-hot input.
//!
//! **Only what the seat can see.** Every card identity is read from
//! `determinize::view(state, perspective)`; the true state is used only for
//! counts every player knows (hand sizes, deck size, bonus card counts), which
//! `determinize` preserves. Opponents' setup choices (`seen`, `setup_food`,
//! `bonus_seen`) are never read. `tests/encode.rs` checks that a state and its
//! determinizations encode identically.
//!
//! **Seats are rotated**: relative seat 0 is the perspective player, 1 the
//! next seat clockwise, and so on. Values, scores and `Step::Seat` policy ids
//! (`rel_action_id`) use the same rotation.
//!
//! **The pending decision is encoded** (`ctx` section): the kind of the top
//! frame and its parameters, since the same step ids mean different things in
//! different frames.

use crate::data::{bird, BonusCount, Goal, Nest, PowerColor, BONUS_CARDS, BONUS_FLAG_NAMES, N_BONUS};
use crate::determinize::view;
use crate::frame::*;
use crate::ids::*;
use crate::power::{slot_of, EggThen, FirstKind, PFrame, PinkTrigger};
use crate::score;
use crate::state::*;

/// Bumped whenever the meaning of any feature changes. Stored in shards and in
/// exported nets; a mismatch is refused rather than silently misread.
pub const ENCODER_VERSION: u32 = 1;

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

pub const N_GOAL_KINDS: usize = 32;
pub const N_FRAME_KINDS: usize = 64;
const N_FLAGS: usize = BONUS_FLAG_NAMES.len();

// Global block.
const G_ROUND: usize = 0; // 5
const G_TURNS: usize = G_ROUND + 5; // 1
const G_NPLAY: usize = G_TURNS + 1; // 4 (2..5 players)
const G_FIRST: usize = G_NPLAY + 4; // 5 rel seats
const G_ACTIVE: usize = G_FIRST + 5; // 5
const G_GOALS: usize = G_ACTIVE + 5; // 4 x N_GOAL_KINDS
const G_BLUE: usize = G_GOALS + 4 * N_GOAL_KINDS; // 1
const G_FEEDER: usize = G_BLUE + 1; // 6 faces
const G_OUTSIDE: usize = G_FEEDER + N_FACES; // 1
const G_UNIFORM: usize = G_OUTSIDE + 1; // 1
const G_DECK: usize = G_UNIFORM + 1; // 1
const G_DISCARD: usize = G_DECK + 1; // 1
const G_BDECK: usize = G_DISCARD + 1; // 1
const G_EOT: usize = G_BDECK + 1; // 1
const G_RODENT: usize = G_EOT + 1; // 1
const G_DEPTH: usize = G_RODENT + 1; // 1
const G_W: usize = G_DEPTH + 1;

// Per-seat block (5 relative seats).
const P_FOOD: usize = 0; // 6
const P_HAND: usize = P_FOOD + N_FOOD; // 1
const P_HANDPUB: usize = P_HAND + 1; // 1
const P_BONUS: usize = P_HANDPUB + 1; // 1
const P_CUBES: usize = P_BONUS + 1; // 1
const P_ROWS: usize = P_CUBES + 1; // 3
const P_EGGS: usize = P_ROWS + 3; // 1
const P_ROOM: usize = P_EGGS + 1; // 1
const P_CACHED: usize = P_ROOM + 1; // 1
const P_TUCKED: usize = P_CACHED + 1; // 1
const P_BIRDPTS: usize = P_TUCKED + 1; // 1
const P_GOALPTS: usize = P_BIRDPTS + 1; // 4
const P_GOALCNT: usize = P_GOALPTS + 4; // 4
const P_NESTS: usize = P_GOALCNT + 4; // 6
const P_COLORS: usize = P_NESTS + 6; // 6
const P_PRED: usize = P_COLORS + 6; // 1
const P_FLOCK: usize = P_PRED + 1; // 1
const P_FLAGS: usize = P_FLOCK + 1; // N_FLAGS
const P_PINK: usize = P_FLAGS + N_FLAGS; // 1
const P_PUBSCORE: usize = P_PINK + 1; // 1
const P_W: usize = P_PUBSCORE + 1;

// Per-slot block (5 rel seats x 15 slots).
const S_OCC: usize = 0;
const S_EGGS: usize = 1;
const S_ROOM: usize = 2;
const S_CACHED: usize = 3;
const S_TUCKED: usize = 4;
const S_W: usize = 5;

// Own private block.
const O_BONUSPTS: usize = 0; // N_BONUS_IDS: points this bonus card scores now
const O_BONUSCNT: usize = O_BONUSPTS + N_BONUS_IDS; // N_BONUS_IDS: its count
const O_HANDHAB: usize = O_BONUSCNT + N_BONUS_IDS; // 3: hand birds living in h
const O_PLAYABLE: usize = O_HANDHAB + 3; // 3: hand birds playable into h now
const O_HANDCOST: usize = O_PLAYABLE + 3; // 6: food icons across the hand
const O_HANDPTS: usize = O_HANDCOST + N_FOOD; // 1
const O_SETUPFOOD: usize = O_HANDPTS + 1; // 6
const O_BONUSSCORE: usize = O_SETUPFOOD + N_FOOD; // 1: total bonus points now
const O_W: usize = O_BONUSSCORE + 1;

// Decision context.
const C_KIND: usize = 0; // N_FRAME_KINDS
const C_LEFT: usize = C_KIND + N_FRAME_KINDS; // 1
const C_MIN: usize = C_LEFT + 1; // 1
const C_MINSLOT: usize = C_MIN + 1; // 16 (one-hot, 15 = none)
const C_MINID: usize = C_MINSLOT + 16; // 1 (id / 4)
const C_FLAGS: usize = C_MINID + 1; // 8
const C_SRC: usize = C_FLAGS + 8; // 4 (Action, Extra(F/G/W))
const C_HAB: usize = C_SRC + 4; // 3
const C_SLOT: usize = C_HAB + 3; // 15
const C_FOOD: usize = C_SLOT + 15; // 6
const C_MASK: usize = C_FOOD + N_FOOD; // 6
const C_PAID: usize = C_MASK + N_FOOD; // 6
const C_SEAT: usize = C_PAID + N_FOOD; // 5
const C_K: usize = C_SEAT + 5; // 1
const C_TRIG: usize = C_K + 1; // 6
const C_NEST: usize = C_TRIG + 6; // 7 (6 nests + "any")
const C_THEN: usize = C_NEST + 7; // 8
const C_MOVERREL: usize = C_THEN + 8; // 5
const C_W: usize = C_MOVERREL + 5;

pub const OFF_GLOBAL: usize = 0;
pub const OFF_SEATS: usize = OFF_GLOBAL + G_W;
pub const OFF_SLOTS: usize = OFF_SEATS + MAX_PLAYERS * P_W;
pub const OFF_OWN: usize = OFF_SLOTS + MAX_PLAYERS * 15 * S_W;
pub const OFF_CTX: usize = OFF_OWN + O_W;
const D_USED: usize = OFF_CTX + C_W;
/// Dense width, rounded up to a multiple of 8 (the tail is always zero).
pub const D_DENSE: usize = (D_USED + 7) / 8 * 8;

// Card sections: each is `N_CARD_IDS` rows (bird ids) or `N_BONUS_IDS` rows.
pub const SEC_TRAY: usize = 0;
pub const SEC_HAND: usize = 1;
/// Publicly known cards in relative seat r's hand, r = 1..4.
pub const SEC_OPP_PUBLIC: usize = 2; // 4 sections
pub const SEC_DISCARD: usize = 6;
/// Cards in limbo this seat can see (the Oystercatcher pool, ...).
pub const SEC_LIMBO: usize = 7;
/// The card named by the pending decision (the bird being played, ...).
pub const SEC_CTX: usize = 8;
/// Own setup discards already chosen (`Player::seen`).
pub const SEC_SEEN: usize = 9;
/// Bird on relative seat r's mat in habitat h: section 10 + r*3 + h.
pub const SEC_MAT: usize = 10; // 15 sections
pub const N_BIRD_SECS: usize = SEC_MAT + MAX_PLAYERS * 3;
/// Own bonus cards (bonus ids).
pub const BSEC_OWN: usize = 0;
/// Bonus cards held aside that this seat has seen (keep-one choices).
pub const BSEC_ASIDE: usize = 1;
pub const N_BONUS_SECS: usize = 2;
pub const N_CARD_ROWS: usize = N_BIRD_SECS * N_CARD_IDS + N_BONUS_SECS * N_BONUS_IDS;
/// Most card entries one observation can hold. A full discard pile with every
/// set in play could exceed it; the discard pile is then truncated (it is the
/// least decision-relevant section) and `Obs::truncated` says so.
pub const CARD_CAP: usize = 384;
pub const CARD_PAD: u16 = u16::MAX;

const fn bird_row(sec: usize, c: u16) -> u16 {
    (sec * N_CARD_IDS + c as usize) as u16
}
const fn bonus_row(sec: usize, b: u8) -> u16 {
    (N_BIRD_SECS * N_CARD_IDS + sec * N_BONUS_IDS + b as usize) as u16
}

/// One encoded observation.
#[derive(Clone)]
pub struct Obs {
    pub dense: [u8; D_DENSE],
    pub cards: Vec<u16>,
    pub truncated: bool,
}

impl Obs {
    fn new() -> Obs {
        Obs { dense: [0; D_DENSE], cards: Vec::with_capacity(128), truncated: false }
    }
    fn set(&mut self, i: usize, v: u32) {
        self.dense[i] = v.min(255) as u8;
    }
    fn add(&mut self, i: usize, v: u32) {
        self.dense[i] = (self.dense[i] as u32 + v).min(255) as u8;
    }
}

// ---------------------------------------------------------------------------
// Scales (exported to Python via `schema`)
// ---------------------------------------------------------------------------

/// `SCALE[i]` multiplies `dense[i]`. Most features are one-hots or flags (1.0);
/// counts are brought to roughly unit range.
pub fn scales() -> Vec<f32> {
    let mut s = vec![1.0f32; D_DENSE];
    let mut set = |i: usize, v: f32| s[i] = v;
    set(OFF_GLOBAL + G_TURNS, 1.0 / 8.0);
    for f in 0..N_FACES {
        set(OFF_GLOBAL + G_FEEDER + f, 1.0 / 5.0);
    }
    set(OFF_GLOBAL + G_OUTSIDE, 1.0 / 5.0);
    set(OFF_GLOBAL + G_DECK, 1.0 / 100.0);
    set(OFF_GLOBAL + G_DISCARD, 1.0 / 100.0);
    set(OFF_GLOBAL + G_BDECK, 1.0 / 26.0);
    set(OFF_GLOBAL + G_DEPTH, 1.0 / 16.0);
    for r in 0..MAX_PLAYERS {
        let b = OFF_SEATS + r * P_W;
        for f in 0..N_FOOD {
            set(b + P_FOOD + f, 1.0 / 4.0);
        }
        set(b + P_HAND, 1.0 / 8.0);
        set(b + P_HANDPUB, 1.0 / 4.0);
        set(b + P_BONUS, 1.0 / 3.0);
        set(b + P_CUBES, 1.0 / 8.0);
        for h in 0..3 {
            set(b + P_ROWS + h, 1.0 / 5.0);
        }
        set(b + P_EGGS, 1.0 / 16.0);
        set(b + P_ROOM, 1.0 / 16.0);
        set(b + P_CACHED, 1.0 / 8.0);
        set(b + P_TUCKED, 1.0 / 8.0);
        set(b + P_BIRDPTS, 1.0 / 32.0);
        for k in 0..4 {
            set(b + P_GOALPTS + k, 1.0 / 7.0);
            set(b + P_GOALCNT + k, 1.0 / 8.0);
        }
        for k in 0..6 {
            set(b + P_NESTS + k, 1.0 / 5.0);
            set(b + P_COLORS + k, 1.0 / 5.0);
        }
        set(b + P_PRED, 1.0 / 4.0);
        set(b + P_FLOCK, 1.0 / 4.0);
        for k in 0..N_FLAGS {
            set(b + P_FLAGS + k, 1.0 / 5.0);
        }
        set(b + P_PINK, 1.0 / 2.0);
        set(b + P_PUBSCORE, 1.0 / 64.0);
        for slot in 0..15 {
            let q = OFF_SLOTS + (r * 15 + slot) * S_W;
            set(q + S_EGGS, 1.0 / 4.0);
            set(q + S_ROOM, 1.0 / 4.0);
            set(q + S_CACHED, 1.0 / 4.0);
            set(q + S_TUCKED, 1.0 / 4.0);
        }
    }
    for k in 0..N_BONUS_IDS {
        set(OFF_OWN + O_BONUSPTS + k, 1.0 / 8.0);
        set(OFF_OWN + O_BONUSCNT + k, 1.0 / 8.0);
    }
    for k in 0..3 {
        set(OFF_OWN + O_HANDHAB + k, 1.0 / 5.0);
        set(OFF_OWN + O_PLAYABLE + k, 1.0 / 3.0);
    }
    for k in 0..N_FOOD {
        set(OFF_OWN + O_HANDCOST + k, 1.0 / 5.0);
        set(OFF_OWN + O_SETUPFOOD + k, 1.0 / 2.0);
        set(OFF_CTX + C_PAID + k, 1.0 / 2.0);
    }
    set(OFF_OWN + O_HANDPTS, 1.0 / 32.0);
    set(OFF_OWN + O_BONUSSCORE, 1.0 / 16.0);
    set(OFF_CTX + C_LEFT, 1.0 / 4.0);
    set(OFF_CTX + C_MIN, 1.0 / 4.0);
    set(OFF_CTX + C_MINID, 1.0 / 64.0);
    set(OFF_CTX + C_K, 1.0 / 4.0);
    s
}

// ---------------------------------------------------------------------------
// Seat rotation and the relative action space
// ---------------------------------------------------------------------------

/// Relative seat of `q` as seen from `me` among `n` players.
pub fn rel(q: Seat, me: Seat, n: u8) -> usize {
    ((q.0 + n - me.0) % n) as usize
}

/// Absolute seat of relative seat `r`.
pub fn abs(r: usize, me: Seat, n: u8) -> usize {
    (me.0 as usize + r) % n as usize
}

/// The policy id of `step` for the mover `me`: `Step::index()`, except that
/// `Step::Seat` is rotated so "the next player" is always the same output.
pub fn rel_action_id(step: Step, me: Seat, n: u8) -> u16 {
    match step {
        Step::Seat(q) => Step::Seat(Seat(rel(q, me, n) as u8)).index(),
        s => s.index(),
    }
}

// ---------------------------------------------------------------------------
// The encoder
// ---------------------------------------------------------------------------

pub fn goal_kind(g: Goal) -> usize {
    let nest = |n: Nest| n as usize; // 0..6
    match g {
        Goal::BirdsIn(h) => h as usize,
        Goal::EggsIn(h) => 3 + h as usize,
        Goal::EggsInNest(n) => 6 + nest(n),
        Goal::NestBirdsWithEgg(n) => 12 + nest(n),
        Goal::EggSets => 18,
        Goal::TotalBirds => 19,
    }
}

fn color_idx(c: PowerColor) -> usize {
    match c {
        PowerColor::Brown => 0,
        PowerColor::White => 1,
        PowerColor::Pink => 2,
        PowerColor::Teal => 3,
        PowerColor::Yellow => 4,
        PowerColor::NoPower => 5,
    }
}

/// Encode what `me` sees. `s` is the true (or a determinized) state.
pub fn encode(s: &GameState, me: Seat) -> Obs {
    let v = view(s, me);
    let n = s.n();
    let mut o = Obs::new();

    // ---- global -----------------------------------------------------------
    let g = OFF_GLOBAL;
    o.set(g + G_ROUND + (v.round as usize).min(4), 1);
    o.set(g + G_TURNS, v.turns_this_round as u32);
    o.set(g + G_NPLAY + (n as usize - 2), 1);
    o.set(g + G_FIRST + rel(v.first, me, n), 1);
    o.set(g + G_ACTIVE + rel(v.active, me, n), 1);
    // Goals are drawn during setup; before that the slot is the placeholder.
    for r in 0..4 {
        if v.goal_tiles_used.count_ones() as usize > r {
            o.set(g + G_GOALS + r * N_GOAL_KINDS + goal_kind(v.goals[r]), 1);
        }
    }
    o.set(g + G_BLUE, (v.cfg.goal_side == GoalSide::Blue) as u32);
    for f in 0..N_FACES {
        o.set(g + G_FEEDER + f, v.feeder[f] as u32);
    }
    o.set(g + G_OUTSIDE, 5u32.saturating_sub(v.feeder_count() as u32));
    o.set(g + G_UNIFORM, v.feeder_uniform() as u32);
    // Counts are public: the true state's sizes (determinize keeps them).
    o.set(g + G_DECK, s.deck.len());
    o.set(g + G_DISCARD, v.discard.len());
    o.set(g + G_BDECK, s.bonus_deck.len());
    o.set(g + G_EOT, v.eot_discards as u32);
    o.set(g + G_RODENT, v.action_rodent as u32);
    o.set(g + G_DEPTH, v.stack.len() as u32);

    // ---- seats ------------------------------------------------------------
    for q in v.seats() {
        let r = rel(q, me, n);
        let pl = v.player(q);
        let tp = s.player(q); // counts only
        let b = OFF_SEATS + r * P_W;
        for f in 0..N_FOOD {
            o.set(b + P_FOOD + f, pl.food[f] as u32);
        }
        o.set(b + P_HAND, tp.hand.len());
        o.set(b + P_HANDPUB, pl.hand_public.len());
        o.set(b + P_BONUS, tp.bonus.len());
        o.set(b + P_CUBES, pl.cubes as u32);
        for h in 0..3 {
            o.set(b + P_ROWS + h, pl.row_len[h] as u32);
        }
        let mut eggs = 0;
        let mut room = 0;
        let mut cached = 0;
        let mut tucked = 0;
        let mut pts = 0;
        for (h, c, slot) in pl.birds() {
            let bd = bird(CardId(slot.bird));
            eggs += slot.eggs as u32;
            let rm = bd.egg_limit.saturating_sub(slot.eggs) as u32;
            room += rm;
            cached += slot.cached_total();
            tucked += slot.tucked as u32;
            pts += bd.points as u32;
            let nest = match bd.nest {
                Nest::Platform => 0,
                Nest::Bowl => 1,
                Nest::Cavity => 2,
                Nest::Ground => 3,
                Nest::Wild => 4,
                Nest::NoNest => 5,
            };
            o.add(b + P_NESTS + nest, 1);
            o.add(b + P_COLORS + color_idx(bd.color), 1);
            o.add(b + P_PRED, bd.predator as u32);
            o.add(b + P_FLOCK, bd.flocking as u32);
            for k in 0..N_FLAGS {
                if bd.bonus_mask >> k & 1 == 1 {
                    o.add(b + P_FLAGS + k, 1);
                }
            }
            let si = OFF_SLOTS + (r * 15 + h as usize * ROW_LEN + c) * S_W;
            o.set(si + S_OCC, 1);
            o.set(si + S_EGGS, slot.eggs as u32);
            o.set(si + S_ROOM, rm);
            o.set(si + S_CACHED, slot.cached_total());
            o.set(si + S_TUCKED, slot.tucked as u32);
            o.cards.push(bird_row(SEC_MAT + r * 3 + h as usize, slot.bird));
        }
        o.set(b + P_EGGS, eggs);
        o.set(b + P_ROOM, room);
        o.set(b + P_CACHED, cached);
        o.set(b + P_TUCKED, tucked);
        o.set(b + P_BIRDPTS, pts);
        for k in 0..4 {
            o.set(b + P_GOALPTS + k, pl.goal_points[k] as u32);
            if v.goal_tiles_used.count_ones() as usize > k {
                o.set(b + P_GOALCNT + k, score::goal_count(pl, v.goals[k]));
            }
        }
        o.set(b + P_PINK, pl.pink_spent.count_ones());
        let goals: u32 = pl.goal_points.iter().map(|&x| x as u32).sum();
        o.set(b + P_PUBSCORE, pts + eggs + cached + tucked + goals);
        if r > 0 {
            for c in pl.hand_public.iter() {
                o.cards.push(bird_row(SEC_OPP_PUBLIC + r - 1, c.0));
            }
        }
    }

    // ---- own private --------------------------------------------------------
    let me_pl = v.player(me);
    for c in me_pl.hand.iter() {
        o.cards.push(bird_row(SEC_HAND, c.0));
        let bd = bird(c);
        for h in HABITATS {
            if bd.lives_in(h) {
                o.add(OFF_OWN + O_HANDHAB + h as usize, 1);
            }
            if crate::engine::can_play_into(&v, me, c, h) {
                o.add(OFF_OWN + O_PLAYABLE + h as usize, 1);
            }
        }
        for f in 0..N_FOOD {
            o.add(OFF_OWN + O_HANDCOST + f, bd.cost.food[f] as u32);
        }
        o.add(OFF_OWN + O_HANDPTS, bd.points as u32);
    }
    for c in me_pl.seen.iter() {
        o.cards.push(bird_row(SEC_SEEN, c.0));
    }
    for f in 0..N_FOOD {
        o.set(OFF_OWN + O_SETUPFOOD + f, me_pl.setup_food[f] as u32);
    }
    let mut bonus_total = 0;
    for b in me_pl.bonus.iter() {
        o.cards.push(bonus_row(BSEC_OWN, b.0));
        if (b.0 as usize) < N_BONUS {
            let cnt = match BONUS_CARDS[b.0 as usize].count {
                // In-hand counts need the full hand, which is our own: fine.
                BonusCount::InHand => me_pl.hand.len(),
                _ => score::bonus_count(me_pl, b),
            };
            let pts = BONUS_CARDS[b.0 as usize].vp.score(cnt);
            bonus_total += pts;
            o.set(OFF_OWN + O_BONUSPTS + b.0 as usize, pts);
            o.set(OFF_OWN + O_BONUSCNT + b.0 as usize, cnt);
        }
    }
    o.set(OFF_OWN + O_BONUSSCORE, bonus_total);
    for b in v.bonus_limbo.iter() {
        if me_pl.bonus_seen.contains(b) {
            o.cards.push(bonus_row(BSEC_ASIDE, b.0));
        }
    }
    // During setup the bonus cards held for the keep choice are in `bonus`
    // and marked in `bonus_seen` once discarded; mark those too.
    for b in me_pl.bonus.iter() {
        if me_pl.bonus_seen.contains(b) {
            o.cards.push(bonus_row(BSEC_ASIDE, b.0));
        }
    }

    // ---- public piles ------------------------------------------------------
    for c in v.tray_cards() {
        o.cards.push(bird_row(SEC_TRAY, c.0));
    }
    for c in v.limbo.iter() {
        o.cards.push(bird_row(SEC_LIMBO, c.0));
    }

    // ---- decision context --------------------------------------------------
    encode_ctx(&v, me, &mut o);

    // Discard pile last: it is the one section truncated on overflow.
    for c in v.discard.iter() {
        if o.cards.len() >= CARD_CAP {
            o.truncated = true;
            break;
        }
        o.cards.push(bird_row(SEC_DISCARD, c.0));
    }
    if o.cards.len() > CARD_CAP {
        o.cards.truncate(CARD_CAP);
        o.truncated = true;
    }
    o
}

/// Parameters of the pending decision.
#[derive(Default)]
struct Ctx {
    kind: usize,
    left: u32,
    min: u32,
    min_slot: Option<u8>,
    min_id: u32,
    flags: [bool; 8],
    src: Option<PlaySrc>,
    hab: Option<Habitat>,
    slot: Option<u8>,
    food: Option<Food>,
    mask: u8,
    paid: [u8; N_FOOD],
    seat: Option<Seat>,
    k: u32,
    trig: Option<usize>,
    nest: Option<usize>,
    then: Option<usize>,
    card: Option<u16>,
}

fn encode_ctx(v: &GameState, me: Seat, o: &mut Obs) {
    let n = v.n();
    let Some(&f) = v.stack.top() else {
        return;
    };
    let mut c = Ctx::default();
    // Flag positions: 0 stop, 1 action, 2 eot, 3 decline, 4 second, 5 predator,
    // 6 to_limbo / side, 7 spare.
    match f {
        Frame::PickGoal { .. } => c.kind = 0,
        Frame::PickFirst => c.kind = 1,
        Frame::RollFeeder => c.kind = 2,
        Frame::DrawDeck { .. } => c.kind = 3,
        Frame::DrawBonus { .. } => c.kind = 4,
        Frame::RollOutside { food, .. } => {
            c.kind = 5;
            c.food = Some(food);
        }
        Frame::SetupDiscardBird { min_id, .. } => {
            c.kind = 6;
            c.min_id = min_id as u32;
        }
        Frame::SetupDiscardFood { left, min, .. } => {
            c.kind = 7;
            c.left = left as u32;
            c.min = min as u32;
        }
        Frame::SetupKeepBonus { .. } => c.kind = 8,
        Frame::SetupDone => c.kind = 9,
        Frame::TurnStart => c.kind = 10,
        Frame::ChooseAction => c.kind = 11,
        Frame::PlayPick { src, .. } => {
            c.kind = 12;
            c.src = Some(src);
        }
        Frame::PlayHabitat { card, src, .. } => {
            c.kind = 13;
            c.card = Some(card);
            c.src = Some(src);
        }
        Frame::PlayEggs { card, h, left, min_slot, src, .. } => {
            c.kind = 14;
            c.card = Some(card);
            c.hab = Some(h);
            c.left = left as u32;
            c.min_slot = Some(min_slot);
            c.src = Some(src);
        }
        Frame::PlayFood { card, h, paid, min, src, .. } => {
            c.kind = 15;
            c.card = Some(card);
            c.hab = Some(h);
            c.paid = paid;
            c.min = min as u32;
            c.src = Some(src);
        }
        Frame::PlaceBird { card, h, src, .. } => {
            c.kind = 16;
            c.card = Some(card);
            c.hab = Some(h);
            c.src = Some(src);
        }
        Frame::TakeDice { left, action, stop, .. } => {
            c.kind = 17;
            c.left = left as u32;
            c.flags[1] = action;
            c.flags[0] = stop;
        }
        Frame::FoodBonus { .. } => c.kind = 18,
        Frame::LayEggs { left, min_slot, stop, .. } => {
            c.kind = 19;
            c.left = left as u32;
            c.min_slot = Some(min_slot);
            c.flags[0] = stop;
        }
        Frame::EggBonus { min_slot, .. } => {
            c.kind = 20;
            c.min_slot = Some(min_slot);
        }
        Frame::DrawCards { left, min_id, eot, stop, .. } => {
            c.kind = 21;
            c.left = left as u32;
            c.min_id = min_id as u32;
            c.flags[2] = eot;
            c.flags[0] = stop;
        }
        Frame::CardBonus { .. } => c.kind = 22,
        Frame::ActivateRow { h, col, .. } => {
            c.kind = 23;
            c.hab = Some(h);
            c.k = col.max(0) as u32;
        }
        Frame::OfferBrown { h, col, .. } => {
            c.kind = 24;
            c.hab = Some(h);
            c.slot = Some((h as usize * ROW_LEN + col as usize) as u8);
            c.card = v.player(me).slot(h, col as usize).card().map(|x| x.0);
        }
        Frame::PinkAfterAction { action } => {
            c.kind = 25;
            c.k = action as u32;
        }
        Frame::PinkAfterPlay { h } => {
            c.kind = 26;
            c.hab = Some(h);
        }
        Frame::EndTurnDiscard { min_id } => {
            c.kind = 27;
            c.min_id = min_id as u32;
        }
        Frame::EndTurn => c.kind = 28,
        Frame::RoundEnd => c.kind = 29,
        Frame::Power(pf) => {
            let own_card = |slot: u8| -> Option<u16> {
                if slot as usize >= 15 {
                    return None;
                }
                let (h, col) = slot_of(slot);
                v.player(me).slot(h, col).card().map(|x| x.0)
            };
            match pf {
                PFrame::FeederGain { mask, cache_slot, decline, .. } => {
                    c.kind = 32;
                    c.mask = mask;
                    c.flags[3] = decline;
                    if (cache_slot as usize) < 15 {
                        c.slot = Some(cache_slot);
                    }
                }
                PFrame::CacheChoice { slot, food, .. } => {
                    c.kind = 33;
                    c.slot = Some(slot);
                    c.food = Some(food);
                    c.card = own_card(slot);
                }
                PFrame::GainChoice { left, mask, min, .. } => {
                    c.kind = 34;
                    c.left = left as u32;
                    c.mask = mask;
                    c.min = min as u32;
                }
                PFrame::PickEgg { exclude, then, .. } => {
                    c.kind = 35;
                    if (exclude as usize) < 15 {
                        c.slot = Some(exclude);
                    }
                    c.then = Some(match then {
                        EggThen::Wild(k) => {
                            c.left = k as u32;
                            0
                        }
                        EggThen::Draw2 => 1,
                    });
                }
                PFrame::LayNest { nest, exclude, second, .. } => {
                    c.kind = 36;
                    c.nest = Some(match nest {
                        Some(nn) => nn as usize,
                        None => 6,
                    });
                    if (exclude as usize) < 15 {
                        c.slot = Some(exclude);
                    }
                    c.flags[4] = second;
                }
                PFrame::TuckHand { slot, then, .. } => {
                    c.kind = 37;
                    c.slot = Some(slot);
                    c.card = own_card(slot);
                    use crate::data::powers::TuckBenefit;
                    c.then = Some(match then {
                        None => 2,
                        Some(TuckBenefit::Draw) => 3,
                        Some(TuckBenefit::LayAny) => 4,
                        Some(TuckBenefit::LayThis) => 5,
                        Some(TuckBenefit::Gain(m)) => {
                            c.mask = m;
                            6
                        }
                    });
                }
                PFrame::MoveBird { h, c: col, .. } => {
                    c.kind = 38;
                    c.hab = Some(h);
                    c.slot = Some((h as usize * ROW_LEN + col as usize) as u8);
                }
                PFrame::RepeatPick { h, c: col, predator, .. } => {
                    c.kind = 39;
                    c.hab = Some(h);
                    c.slot = Some((h as usize * ROW_LEN + col as usize) as u8);
                    c.flags[5] = predator;
                }
                PFrame::TradeGive { .. } => c.kind = 40,
                PFrame::TradeGet { gave, .. } => {
                    c.kind = 41;
                    c.food = Some(gave);
                }
                PFrame::ChooseFirst { kind, mask, .. } => {
                    c.kind = 42;
                    c.flags[6] = matches!(kind, FirstKind::FewestGain);
                    // Seat mask, rotated.
                    let mut m = 0u8;
                    for q in 0..n {
                        if mask >> q & 1 == 1 {
                            m |= 1 << rel(Seat(q), me, n);
                        }
                    }
                    c.mask = m;
                }
                PFrame::GainAll { food, .. } => {
                    c.kind = 43;
                    c.food = Some(food);
                }
                PFrame::GainAllTake { food, .. } => {
                    c.kind = 44;
                    c.food = Some(food);
                }
                PFrame::PoolDraw { left, min_id, .. } => {
                    c.kind = 45;
                    c.left = left as u32;
                    c.min_id = min_id as u32;
                }
                PFrame::PoolPick { owner, k } => {
                    c.kind = 46;
                    c.seat = Some(owner);
                    c.k = k as u32;
                }
                PFrame::BonusKeep { .. } => c.kind = 47,
                PFrame::OfferWhite { h, c: col, .. } => {
                    c.kind = 48;
                    c.hab = Some(h);
                    c.slot = Some((h as usize * ROW_LEN + col as usize) as u8);
                }
                PFrame::OfferPink { slot, trig, .. } => {
                    c.kind = 49;
                    c.slot = Some(slot);
                    c.card = own_card(slot);
                    c.trig = Some(match trig {
                        PinkTrigger::LayAction => 0,
                        PinkTrigger::FoodAction => 1,
                        PinkTrigger::Play(h) => 2 + h as usize,
                        PinkTrigger::Predator => 5,
                    });
                }
                PFrame::PinkAuto { slot, .. } => {
                    c.kind = 50;
                    c.slot = Some(slot);
                }
            }
        }
    }

    let b = OFF_CTX;
    o.set(b + C_KIND + c.kind, 1);
    o.set(b + C_LEFT, c.left);
    o.set(b + C_MIN, c.min);
    o.set(b + C_MINSLOT + c.min_slot.map(|x| (x as usize).min(15)).unwrap_or(15), 1);
    o.set(b + C_MINID, c.min_id / 4);
    for (i, &fl) in c.flags.iter().enumerate() {
        o.set(b + C_FLAGS + i, fl as u32);
    }
    if let Some(src) = c.src {
        o.set(
            b + C_SRC
                + match src {
                    PlaySrc::Action => 0,
                    PlaySrc::Extra(h) => 1 + h as usize,
                },
            1,
        );
    }
    if let Some(h) = c.hab {
        o.set(b + C_HAB + h as usize, 1);
    }
    if let Some(sl) = c.slot {
        if (sl as usize) < 15 {
            o.set(b + C_SLOT + sl as usize, 1);
        }
    }
    if let Some(fd) = c.food {
        o.set(b + C_FOOD + fd as usize, 1);
    }
    for i in 0..N_FOOD {
        o.set(b + C_MASK + i, (c.mask >> i & 1) as u32);
        o.set(b + C_PAID + i, c.paid[i] as u32);
    }
    if let Some(q) = c.seat {
        o.set(b + C_SEAT + rel(q, me, n), 1);
    }
    o.set(b + C_K, c.k);
    if let Some(t) = c.trig {
        o.set(b + C_TRIG + t, 1);
    }
    if let Some(nn) = c.nest {
        o.set(b + C_NEST + nn, 1);
    }
    if let Some(t) = c.then {
        o.set(b + C_THEN + t, 1);
    }
    if let Some(card) = c.card {
        o.cards.push(bird_row(SEC_CTX, card));
    }
    if let crate::engine::Node::Decision(m) = crate::engine::node(v) {
        o.set(b + C_MOVERREL + rel(m, me, n), 1);
    }
}

/// Everything Python needs to read shards and build the model input, as JSON.
pub fn schema_json() -> String {
    let sc = scales();
    let scs: Vec<String> = sc.iter().map(|x| format!("{x}")).collect();
    format!(
        "{{\"encoder_version\":{ENCODER_VERSION},\"d_dense\":{D_DENSE},\"n_card_rows\":{N_CARD_ROWS},\"card_cap\":{CARD_CAP},\"card_pad\":{CARD_PAD},\"n_actions\":{},\"max_players\":{MAX_PLAYERS},\"scales\":[{}]}}",
        N_STEP_IDS,
        scs.join(",")
    )
}

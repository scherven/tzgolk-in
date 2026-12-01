//! Americas hummingbirds (RULES-AMERICAS §AM-2, §AM-3): the garden, the
//! hummingbird spaces of the mats, attract / return actions and the track.
//!
//! Hummingbird cards are not bird cards: they have their own ids (index into
//! `data::HUMMINGBIRDS`), live in `GameState::hum_*` / `garden` and
//! `Player::hum`, and are always face up (no hidden zone; the deck has no
//! order and its contents are known by elimination).

use crate::data::{hum, track_icon, HumBenefit, N_HUM, N_HUM_GROUPS, TRACK_SIDES, TRACK_TOP};
use crate::frame::*;
use crate::ids::*;
use crate::power::{self, Decline, PFrame, NOSLOT};
use crate::state::*;
use smallvec::SmallVec;

/// Every hummingbird group (bit = group).
pub const ALL_GROUPS: u8 = (1 << N_HUM_GROUPS) - 1;
/// Every habitat (bit = `Habitat`).
pub const ALL_HABS: u8 = 0b111;

/// Which hummingbird actions a `Pick` allows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HumMode {
    /// Attract on an empty space or return from a full one (a "hummingbird
    /// action", §AM-2.2).
    Any,
    Attract,
    Return,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HFrame {
    /// Auto: setup step `k`: garden spaces 0..5, then each player's
    /// grassland hummingbird and track side (§AM-1.3).
    Setup { k: u8 },
    /// Auto: the hummingbird action that ends a row action, on the space of
    /// `h` (the habitat where the cube ended, §AM-2.2, §AM-6.6). Mandatory
    /// when possible ([DECISION] M4).
    RowAction { p: Seat, h: Habitat },
    /// Decision: the habitat (Step::Habitat) of the space `p` acts on, as
    /// `mode` allows, with hummingbirds of `groups` only; Stop if `decline`.
    /// `left`: actions of this power still to come, this one included (each
    /// after the first is optional).
    Pick { p: Seat, habs: u8, mode: HumMode, groups: u8, decline: bool, left: u8 },
    /// Decision: attract a hummingbird to `p`'s empty space in `h`: the top
    /// of a garden stack (Step::Garden) or the deck (Step::Deck), or Stop if
    /// `decline`.
    Attract { p: Seat, h: Habitat, groups: u8, decline: bool },
    /// Decision: return the hummingbird on `p`'s space in `h` to a garden
    /// space (Step::Garden), or Stop if `decline`.
    Return { p: Seat, h: Habitat, decline: bool },
    /// Decision: move up in column `a` (the returned hummingbird's) or `b`
    /// (the covered one's) (Step::Group).
    Column { p: Seat, a: u8, b: u8 },
    /// Decision: advance any 1 token not on its last space (Step::Group): the
    /// "advance" benefit, or a token that would go off the end (§AM-3.2).
    Advance { p: Seat },
    /// Decision: move 1 token down 1 space (Step::Group); then tuck 2 from
    /// the deck behind `slot` (Crested Oropendola, §AM-6.1).
    Down { p: Seat, slot: u8 },
}

impl HFrame {
    pub fn mover(&self) -> Option<Seat> {
        match *self {
            HFrame::RowAction { .. } | HFrame::Setup { .. } => None,
            HFrame::Pick { p, .. }
            | HFrame::Attract { p, .. }
            | HFrame::Return { p, .. }
            | HFrame::Column { p, .. }
            | HFrame::Advance { p }
            | HFrame::Down { p, .. } => Some(p),
        }
    }
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

pub fn group(id: u8) -> u8 {
    hum(id).group
}

/// The top hummingbird of garden space `k`, if any.
pub fn garden_top(s: &GameState, k: usize) -> Option<u8> {
    // Set bits in ascending order, keeping the last maximum (as
    // `max_by_key` over `0..N_HUM` would).
    let mut st = s.garden[k] & ((1u128 << N_HUM) - 1) as u64;
    let mut best: Option<(u8, u8)> = None;
    while st != 0 {
        let i = st.trailing_zeros() as u8;
        st &= st - 1;
        let h = s.hum_h[i as usize];
        if best.map_or(true, |(_, bh)| h >= bh) {
            best = Some((i, h));
        }
    }
    best.map(|(i, _)| i)
}

/// The hummingbird pile to draw from: the deck, or the discards reshuffled
/// when it is empty (§AM-2.4).
pub fn hum_pool(s: &GameState) -> u64 {
    if s.hum_deck == 0 {
        s.hum_discard
    } else {
        s.hum_deck
    }
}

/// Attract choices for `p`: tops of garden stacks of the allowed groups that
/// `p` did not return this turn ("no takebacks", §AM-2.5), and the deck
/// (only when every group is allowed: a deck draw cannot be chosen by group,
/// [DECISION] M9).
pub fn attract_options(s: &GameState, p: Seat, groups: u8, out: &mut SmallVec<[Step; 32]>) {
    let ret = s.player(p).hum_returned;
    for k in 0..5 {
        if let Some(t) = garden_top(s, k) {
            if groups >> group(t) & 1 == 1 && ret >> t & 1 == 0 {
                out.push(Step::Garden(k as u8));
            }
        }
    }
    if groups == ALL_GROUPS && hum_pool(s) != 0 {
        out.push(Step::Deck);
    }
}

fn can_attract(s: &GameState, p: Seat, groups: u8) -> bool {
    let mut v = SmallVec::new();
    attract_options(s, p, groups, &mut v);
    !v.is_empty()
}

/// Can `p` act on its space in `h` under `mode` / `groups`?
pub fn habitat_ok(s: &GameState, p: Seat, h: Habitat, mode: HumMode, groups: u8) -> bool {
    let pl = s.player(p);
    if pl.has_hum(h) {
        mode != HumMode::Attract && groups >> group(pl.hum[h as usize]) & 1 == 1
    } else {
        mode != HumMode::Return && can_attract(s, p, groups)
    }
}

/// Could `p` take any hummingbird action of this kind now?
pub fn any_ok(s: &GameState, p: Seat, habs: u8, mode: HumMode, groups: u8) -> bool {
    HABITATS.iter().any(|&h| habs >> h as u8 & 1 == 1 && habitat_ok(s, p, h, mode, groups))
}

/// A token's point value (AE p.5).
pub fn token_value(pos: u8) -> i32 {
    crate::data::TRACK_VALUE[pos as usize] as i32
}

/// `p`'s hummingbird track points (§AM-3.4).
pub fn track_points(pl: &Player) -> i32 {
    pl.track.iter().map(|&x| token_value(x)).sum()
}

/// [hummingbird] spaces `pl`'s tokens ever reached or passed (Hummingbird
/// Counter, "reached or exceeded": a token moved down by Crested Oropendola
/// keeps what it reached, `Player::track_max`).
pub fn icons_reached(pl: &Player) -> u32 {
    (0..N_HUM_GROUPS as u8)
        .map(|g| (1..=pl.track_max[g as usize]).filter(|&x| track_icon(pl.track_side, g, x)).count() as u32)
        .sum()
}

// ---------------------------------------------------------------------------
// Effects
// ---------------------------------------------------------------------------

fn push(s: &mut GameState, f: HFrame) {
    s.stack.push(Frame::Hum(f));
}

/// Begin a hummingbird action (or `left` of them) by `p`: straight to the
/// space when only one habitat fits and no decline is offered.
pub fn start(s: &mut GameState, p: Seat, habs: u8, mode: HumMode, groups: u8, decline: bool, left: u8) {
    push(s, HFrame::Pick { p, habs, mode, groups, decline, left });
}

fn place_on_mat(s: &mut GameState, p: Seat, h: Habitat, id: u8) {
    debug_assert!(!s.player(p).has_hum(h));
    s.player_mut(p).hum[h as usize] = id;
}

/// The benefit of hummingbird `id` just attracted to `p`'s space in `h`
/// (AE p.3). Optional benefits that only help `p` are applied (Q11).
fn benefit(s: &mut GameState, p: Seat, h: Habitat, id: u8) {
    let lay = |s: &mut GameState| {
        s.stack.push(Frame::Power(PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false, decline: Decline::IfHurt }))
    };
    let draw = |s: &mut GameState| {
        s.stack.push(Frame::DrawCards { p, left: 1, min_id: 0, eot: false, stop: false, to: DrawTo::Hand })
    };
    match hum(id).benefit {
        HumBenefit::Card => draw(s),
        HumBenefit::Nectar => power::gain(s, p, Food::Nectar, 1),
        HumBenefit::Egg => lay(s),
        HumBenefit::Row => match h {
            // The die comes from the shared feeder: declinable (Q11, M4).
            Habitat::Forest => s.stack.push(Frame::Power(power::fg(p, crate::data::powers::ANY_FOOD, true))),
            Habitat::Grassland => lay(s),
            Habitat::Wetland => draw(s),
        },
        HumBenefit::Advance => {
            if s.player(p).track.iter().any(|&x| x < TRACK_TOP) {
                push(s, HFrame::Advance { p });
            }
        }
    }
}

/// Move `p`'s token of group `g` up one space (§AM-3.2): off the end, move
/// another token instead; landing on a [hummingbird] space gives another
/// hummingbird action, in any habitat.
pub fn advance(s: &mut GameState, p: Seat, g: u8) {
    let pl = s.player(p);
    if pl.track[g as usize] >= TRACK_TOP {
        if pl.track.iter().any(|&x| x < TRACK_TOP) {
            push(s, HFrame::Advance { p });
        }
        return;
    }
    let side = pl.track_side;
    let pos = pl.track[g as usize] + 1;
    s.player_mut(p).track[g as usize] = pos;
    let m = &mut s.player_mut(p).track_max[g as usize];
    *m = (*m).max(pos);
    if track_icon(side, g, pos) {
        push(s, HFrame::Pick { p, habs: ALL_HABS, mode: HumMode::Any, groups: ALL_GROUPS, decline: true, left: 1 });
    }
}

fn take_from_pool(s: &mut GameState, id: u8) {
    if s.hum_deck == 0 {
        s.hum_deck = s.hum_discard;
        s.hum_discard = 0;
    }
    assert!(s.hum_deck >> id & 1 == 1, "hummingbird not in the deck");
    s.hum_deck &= !(1 << id);
    if s.hum_deck == 0 {
        s.hum_deck = s.hum_discard;
        s.hum_discard = 0;
    }
}

fn put_in_garden(s: &mut GameState, k: usize, id: u8) {
    let h = garden_top(s, k).map(|t| s.hum_h[t as usize] + 1).unwrap_or(1);
    s.garden[k] |= 1 << id;
    s.hum_h[id as usize] = h;
}

fn take_from_garden(s: &mut GameState, k: usize) -> u8 {
    let id = garden_top(s, k).expect("garden stack");
    s.garden[k] &= !(1 << id);
    s.hum_h[id as usize] = 0;
    id
}

/// Discard every hummingbird in the garden (round end, §AM-2.4).
pub fn sweep_garden(s: &mut GameState) {
    for k in 0..5 {
        s.hum_discard |= s.garden[k];
        let mut st = s.garden[k];
        while st != 0 {
            let i = st.trailing_zeros() as usize;
            s.hum_h[i] = 0;
            st &= st - 1;
        }
        s.garden[k] = 0;
    }
}

/// The first empty garden space to refill, if a hummingbird can be drawn.
pub fn garden_hole(s: &GameState) -> Option<u8> {
    if hum_pool(s) == 0 {
        return None;
    }
    (0..5u8).find(|&k| s.garden[k as usize] == 0)
}

// ---------------------------------------------------------------------------
// Chance
// ---------------------------------------------------------------------------

pub fn draw_outcomes(s: &GameState) -> Vec<(Outcome, f64)> {
    let pool = hum_pool(s);
    if pool == 0 {
        return vec![(Outcome::Nothing, 1.0)];
    }
    let p = 1.0 / pool.count_ones() as f64;
    (0..N_HUM as u8).filter(|&i| pool >> i & 1 == 1).map(|i| (Outcome::Hum(i), p)).collect()
}

pub fn apply_draw(s: &mut GameState, dest: HumDest, id: u8) {
    take_from_pool(s, id);
    match dest {
        HumDest::Garden(k) => put_in_garden(s, k as usize, id),
        HumDest::Mat { p, h } => place_on_mat(s, p, h, id),
        HumDest::Attract { p, h } => {
            place_on_mat(s, p, h, id);
            benefit(s, p, h, id);
        }
        HumDest::Look { .. } => s.hum_limbo |= 1 << id,
    }
}

pub fn track_outcomes() -> Vec<(Outcome, f64)> {
    let n = TRACK_SIDES.len();
    (0..n).map(|k| (Outcome::Count(k as u8), 1.0 / n as f64)).collect()
}

// ---------------------------------------------------------------------------
// Decisions
// ---------------------------------------------------------------------------

pub fn legal(s: &GameState, f: &HFrame, out: &mut SmallVec<[Step; 32]>) {
    match *f {
        HFrame::RowAction { .. } | HFrame::Setup { .. } => {}
        HFrame::Pick { p, habs, mode, groups, decline, .. } => {
            for h in HABITATS {
                if habs >> h as u8 & 1 == 1 && habitat_ok(s, p, h, mode, groups) {
                    out.push(Step::Habitat(h));
                }
            }
            if decline && !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        HFrame::Attract { p, groups, decline, .. } => {
            attract_options(s, p, groups, out);
            if decline && !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        HFrame::Return { decline, .. } => {
            // Empty garden spaces are interchangeable: only the first is offered.
            let mut empty = false;
            for k in 0..5 {
                if s.garden[k] != 0 {
                    out.push(Step::Garden(k as u8));
                } else if !empty {
                    empty = true;
                    out.push(Step::Garden(k as u8));
                }
            }
            if decline {
                out.push(Step::Stop);
            }
        }
        HFrame::Column { a, b, .. } => {
            out.push(Step::Group(a));
            out.push(Step::Group(b));
        }
        HFrame::Advance { p } => {
            for g in 0..N_HUM_GROUPS as u8 {
                if s.player(p).track[g as usize] < TRACK_TOP {
                    out.push(Step::Group(g));
                }
            }
        }
        HFrame::Down { p, .. } => {
            for g in 0..N_HUM_GROUPS as u8 {
                if s.player(p).track[g as usize] > 0 {
                    out.push(Step::Group(g));
                }
            }
        }
    }
}

pub fn apply(s: &mut GameState, f: HFrame, step: Step) {
    match (f, step) {
        (HFrame::Pick { p, habs, mode, groups, left, .. }, Step::Habitat(h)) => {
            if left > 1 {
                push(s, HFrame::Pick { p, habs, mode, groups, decline: true, left: left - 1 });
            }
            if s.player(p).has_hum(h) {
                push(s, HFrame::Return { p, h, decline: false });
            } else {
                push(s, HFrame::Attract { p, h, groups, decline: false });
            }
        }
        (HFrame::Pick { .. }, Step::Stop) => {}
        (HFrame::Attract { p, h, .. }, Step::Garden(k)) => {
            let id = take_from_garden(s, k as usize);
            place_on_mat(s, p, h, id);
            benefit(s, p, h, id);
        }
        (HFrame::Attract { p, h, .. }, Step::Deck) => {
            s.stack.push(Frame::DrawHum { dest: HumDest::Attract { p, h } });
        }
        (HFrame::Attract { .. }, Step::Stop) => {}
        (HFrame::Return { p, h, .. }, Step::Garden(k)) => {
            let id = s.player(p).hum[h as usize];
            let covered = garden_top(s, k as usize);
            s.player_mut(p).hum[h as usize] = NO_HUM;
            s.player_mut(p).hum_returned |= 1 << id;
            put_in_garden(s, k as usize, id);
            let a = group(id);
            match covered.map(group) {
                Some(b) if b != a => {
                    let tr = s.player(p).track;
                    if tr[a as usize] >= TRACK_TOP || tr[b as usize] >= TRACK_TOP {
                        // Choosing the finished column moves any token of
                        // the player's choice, the other one included: the
                        // same choices as `Advance` (DESIGN §3.1).
                        if tr.iter().any(|&x| x < TRACK_TOP) {
                            push(s, HFrame::Advance { p });
                        }
                    } else {
                        push(s, HFrame::Column { p, a, b });
                    }
                }
                _ => advance(s, p, a),
            }
        }
        (HFrame::Return { .. }, Step::Stop) => {}
        (HFrame::Column { p, .. } | HFrame::Advance { p }, Step::Group(g)) => advance(s, p, g),
        (HFrame::Down { p, slot }, Step::Group(g)) => {
            // Moving down triggers nothing (B:Crested Oropendola 20260713).
            s.player_mut(p).track[g as usize] -= 1;
            for _ in 0..2 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot } });
            }
        }
        (f, st) => panic!("step {st:?} does not apply to {f:?}"),
    }
}

/// Automatic hummingbird frames; also skips decisions with no legal step.
/// Returns true if it popped the frame.
pub fn settle(s: &mut GameState, f: HFrame) -> bool {
    match f {
        HFrame::Setup { k } => {
            s.stack.pop();
            let n = s.n();
            if k < 5 {
                push(s, HFrame::Setup { k: k + 1 });
                s.stack.push(Frame::DrawHum { dest: HumDest::Garden(k) });
            } else if k < 5 + n {
                let p = Seat(k - 5);
                push(s, HFrame::Setup { k: k + 1 });
                s.stack.push(Frame::PickTrack { p });
                s.stack.push(Frame::DrawHum { dest: HumDest::Mat { p, h: Habitat::Grassland } });
            }
            true
        }
        HFrame::RowAction { p, h } => {
            s.stack.pop();
            // The action is taken whenever it can be ([DECISION] M4, revised:
            // AE p.4 "you will take a hummingbird action"; Q11's declines
            // are for benefits). Attracting with nothing to attract skips.
            if s.player(p).has_hum(h) {
                push(s, HFrame::Return { p, h, decline: false });
            } else {
                push(s, HFrame::Attract { p, h, groups: ALL_GROUPS, decline: false });
            }
            true
        }
        _ => {
            let mut out = SmallVec::new();
            legal(s, &f, &mut out);
            if out.is_empty() {
                s.stack.pop();
                true
            } else {
                false
            }
        }
    }
}

/// Point the pending end-of-row hummingbird action at habitat `h`: the cube
/// moved there with Great Kiskadee's family (§AM-6.6).
pub fn retarget_row_action(s: &mut GameState, p: Seat, h: Habitat) {
    for f in s.stack.iter_mut_from_top() {
        if let Frame::Hum(HFrame::RowAction { p: q, h: x }) = f {
            if *q == p {
                *x = h;
                return;
            }
        }
    }
}

/// Every hummingbird id (for invariants).
pub fn all_hums() -> u64 {
    (1u64 << N_HUM) - 1
}

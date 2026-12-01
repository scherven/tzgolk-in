//! Bird powers at run time (RULES-CORE §5).
//!
//! `data::powers` says *what* each bird's power is; this module turns a power
//! into frames on the pending stack. Conventions:
//! - Optionality is asked once, up front: `OfferBrown` for brown powers and
//!   `OfferPink` for pink ones (RULES-CORE §5.2). The frames that follow don't
//!   offer a second "stop" that would duplicate that "no".
//! - Declines (RULES-CORE §5.2, Q11/Q12): a decline is offered wherever it can
//!   affect other players — every recipient of an all-player or fewest-player
//!   feeder gain may decline its die, and Oystercatcher is optional. A benefit
//!   that only helps its taker (a named food from the supply, a cache, an egg
//!   on your own bird, other white powers) is applied without asking.
//! - A decision frame with no legal step is skipped (`settle`), e.g. "lay an egg
//!   on a bowl bird" when you have no bowl bird with room.

use crate::cardset::CardSet;
use crate::data::powers::{core_power, Power, TuckBenefit, ANY_FOOD};
use crate::data::{bird, Nest, PowerColor, N_BIRDS};
use crate::frame::*;
use crate::ids::*;
use crate::state::*;
use smallvec::SmallVec;
use std::sync::OnceLock;

pub const NOSLOT: u8 = u8::MAX;

/// Per-card power table, built once from `data::powers`.
pub fn power_of(c: CardId) -> Power {
    static TABLE: OnceLock<Vec<Power>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..N_BIRDS)
            .map(|i| {
                let b = &crate::data::BIRDS[i];
                if b.set == crate::data::Set::Core {
                    core_power(b.name).unwrap_or_else(|| panic!("core bird {} has no encoding", b.name))
                } else {
                    Power::None // expansions: not yet encoded
                }
            })
            .collect()
    })[c.0 as usize]
}

fn slot_index(h: Habitat, c: usize) -> u8 {
    (h as usize * ROW_LEN + c) as u8
}

pub fn slot_of(i: u8) -> (Habitat, usize) {
    (Habitat::from_index(i as usize / ROW_LEN), i as usize % ROW_LEN)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum EggThen {
    Wild(u8),
    Draw2,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FirstKind {
    /// Hummingbirds: every player gains 1 die.
    EachGains,
    /// Hermit Thrush: the tied players gain 1 die.
    FewestGain,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PFrame {
    /// Decision: take a die whose food is in `mask` (dual face: inv or seed), or
    /// reset when uniform. Stop only when no die qualifies ("if available").
    /// `decline`: this seat may decline its die even when one qualifies
    /// (recipients of all-player and fewest-player powers, Q11/Q12).
    FeederGain { p: Seat, mask: u8, cache_slot: u8, decline: bool },
    /// Decision: cache the food just gained on `slot` (Yes) or keep it (No).
    CacheChoice { p: Seat, slot: u8, food: Food },
    /// Decision: gain `left` food from the supply, types in `mask`, non-decreasing.
    GainChoice { p: Seat, left: u8, mask: u8, min: u8 },
    /// Decision: discard an egg from one of your birds (not `exclude`), then `then`.
    PickEgg { p: Seat, exclude: u8, then: EggThen },
    /// Decision: lay 1 egg on one of your birds matching `nest` (any if None),
    /// not `exclude`; `second`: then you may lay one more on a different bird.
    LayNest { p: Seat, nest: Option<Nest>, exclude: u8, second: bool },
    /// Decision: tuck a card from hand behind `slot`, then the benefit.
    TuckHand { p: Seat, slot: u8, then: Option<TuckBenefit> },
    /// Decision: move the bird at (h, c) to another habitat.
    MoveBird { p: Seat, h: Habitat, c: u8 },
    /// Decision: which bird in `h` to repeat.
    RepeatPick { p: Seat, h: Habitat, c: u8, predator: bool },
    TradeGive { p: Seat },
    TradeGet { p: Seat, gave: Food },
    /// Decision: who goes first among the seats in `mask`.
    ChooseFirst { p: Seat, kind: FirstKind, mask: u8 },
    /// Decision: reset the feeder first (if uniform) or take all `food` now.
    GainAll { p: Seat, food: Food },
    /// Auto: take every die showing `food` (after an optional reset).
    GainAllTake { p: Seat, food: Food },
    /// Decision: draw the next Oystercatcher card from the tray or the deck.
    PoolDraw { p: Seat, left: u8, min_id: u16 },
    /// Decision: seat `owner + k` picks a card from the pool (k == n: the owner's extra).
    PoolPick { owner: Seat, k: u8 },
    /// Decision: keep one of the bonus cards held aside.
    BonusKeep { p: Seat },
    /// Decision: use this WHEN PLAYED power? Only asked where using it can
    /// help opponents (Oystercatcher, Q11).
    OfferWhite { p: Seat, h: Habitat, c: u8 },
    /// Decision: use the pink power at `slot` of `q`?
    OfferPink { q: Seat, slot: u8, trig: PinkTrigger },
    /// Auto: a pink power with nothing to choose.
    PinkAuto { q: Seat, slot: u8 },
}

impl PFrame {
    /// The seat deciding, or None for an automatic frame.
    pub fn mover(&self) -> Option<Seat> {
        Some(match *self {
            PFrame::FeederGain { p, .. }
            | PFrame::CacheChoice { p, .. }
            | PFrame::GainChoice { p, .. }
            | PFrame::PickEgg { p, .. }
            | PFrame::LayNest { p, .. }
            | PFrame::TuckHand { p, .. }
            | PFrame::MoveBird { p, .. }
            | PFrame::RepeatPick { p, .. }
            | PFrame::TradeGive { p }
            | PFrame::TradeGet { p, .. }
            | PFrame::ChooseFirst { p, .. }
            | PFrame::GainAll { p, .. }
            | PFrame::PoolDraw { p, .. }
            | PFrame::BonusKeep { p }
            | PFrame::OfferWhite { p, .. } => p,
            // The picker depends on the player count: use `power::mover`.
            PFrame::PoolPick { .. } => return None,
            PFrame::OfferPink { q, .. } => q,
            PFrame::GainAllTake { .. } | PFrame::PinkAuto { .. } => return None,
        })
    }
}

/// The seat deciding at a power frame (needs the player count for PoolPick).
pub fn mover(s: &GameState, pf: &PFrame) -> Option<Seat> {
    match *pf {
        PFrame::PoolPick { owner, k } => Some(Seat((owner.0 + k) % s.n())),
        _ => pf.mover(),
    }
}

// ---------------------------------------------------------------------------
// Usability (RULES-CORE §5.4: costs must be payable; plus "would do nothing")
// ---------------------------------------------------------------------------

fn has_room(pl: &Player, nest: Option<Nest>, exclude: u8) -> bool {
    pl.birds().any(|(h, c, sl)| {
        let b = bird(CardId(sl.bird));
        slot_index(h, c) != exclude && sl.eggs < b.egg_limit && nest.map_or(true, |n| b.nest.matches(n))
    })
}

fn any_card_to_draw(s: &GameState) -> bool {
    !s.deck.is_empty() || !s.discard.is_empty() || s.tray_cards().next().is_some()
}

fn deck_nonempty(s: &GameState) -> bool {
    !s.deck.is_empty() || !s.discard.is_empty()
}

fn feeder_offers(s: &GameState, mask: u8) -> bool {
    FACES.iter().any(|&f| s.feeder[f as usize] > 0 && CORE_FOODS.iter().any(|&fd| mask >> fd as u8 & 1 == 1 && f.gives(fd)))
}

fn dice_outside(s: &GameState) -> u8 {
    5 - s.feeder_count()
}

/// Is the brown power of the bird at (p, h, c) usable right now?
pub fn brown_usable(s: &GameState, p: Seat, h: Habitat, c: usize) -> bool {
    let pl = s.player(p);
    let Some(card) = pl.slot(h, c).card() else { return false };
    if bird(card).color != PowerColor::Brown {
        return false;
    }
    let me = slot_index(h, c);
    match power_of(card) {
        Power::GainFeeder { mask, .. } => feeder_offers(s, mask) || s.feeder_uniform(),
        Power::GainSupply { .. } | Power::AllGainSupply { .. } | Power::CacheSupply { .. } => true,
        Power::EggForWild { .. } => pl.birds().any(|(hh, cc, sl)| slot_index(hh, cc) != me && sl.eggs > 0),
        Power::FoodForTuck2 { food } => pl.food[food as usize] > 0 && deck_nonempty(s),
        Power::EggForDraw2 => pl.total_eggs() > 0 && any_card_to_draw(s),
        Power::Draw { .. } | Power::DrawThenDiscardEot { .. } => any_card_to_draw(s),
        Power::AllDrawDeck => deck_nonempty(s),
        Power::EachGainFeeder | Power::FewestGainFeeder { .. } | Power::FewestDraw { .. } => true,
        Power::AllLay { .. } => true,
        Power::LayAny => has_room(pl, None, NOSLOT),
        Power::LayThis => pl.slot(h, c).eggs < bird(card).egg_limit,
        Power::Hunt { .. } => deck_nonempty(s),
        Power::RollOutside { .. } => dice_outside(s) > 0,
        Power::Move => c + 1 == pl.birds_in(h) && HABITATS.iter().any(|&o| o != h && pl.birds_in(o) < ROW_LEN),
        Power::RepeatBrown => repeat_targets(s, p, h, c, false).next().is_some(),
        Power::RepeatPredator => repeat_targets(s, p, h, c, true).next().is_some(),
        Power::Trade => pl.total_food() > 0,
        Power::TuckThen(_) => !pl.hand.is_empty(),
        _ => false,
    }
}

fn is_repeat(pw: Power) -> bool {
    matches!(pw, Power::RepeatBrown | Power::RepeatPredator)
}

/// Birds in `h` that the repeater at column `c` may repeat (RULES-CORE §5.11, Q6).
fn repeat_targets(s: &GameState, p: Seat, h: Habitat, c: usize, predator: bool) -> impl Iterator<Item = usize> + '_ {
    let pl = s.player(p);
    (0..pl.birds_in(h)).filter(move |&t| {
        if t == c {
            return false;
        }
        let card = CardId(pl.slot(h, t).bird);
        let b = bird(card);
        b.color == PowerColor::Brown
            && !is_repeat(power_of(card))
            && (!predator || b.predator)
            && brown_usable(s, p, h, t)
    })
}

// ---------------------------------------------------------------------------
// Starting a power
// ---------------------------------------------------------------------------

fn push(s: &mut GameState, pf: PFrame) {
    s.stack.push(Frame::Power(pf));
}

/// Push frames in the order they should resolve (first resolves first).
fn push_in_order(s: &mut GameState, frames: &[Frame]) {
    for f in frames.iter().rev() {
        s.stack.push(*f);
    }
}

fn lay_this(s: &mut GameState, p: Seat, slot: u8) {
    let (h, c) = slot_of(slot);
    let sl = s.player_mut(p).slot_mut(h, c);
    if sl.eggs < bird(CardId(sl.bird)).egg_limit {
        sl.eggs += 1;
    }
}

/// Seats with the fewest birds in `h`, as a bitmask.
fn fewest_mask(s: &GameState, h: Habitat) -> u8 {
    let min = s.seats().map(|q| s.player(q).birds_in(h)).min().unwrap();
    s.seats().filter(|&q| s.player(q).birds_in(h) == min).fold(0, |m, q| m | 1 << q.0)
}

/// Push the frames that resolve the brown power at (p, h, c). Also used by
/// repeat powers: the target re-runs its own power on itself (§5.11).
pub fn push_brown(s: &mut GameState, p: Seat, h: Habitat, c: usize) {
    let card = s.player(p).slot(h, c).card().expect("bird");
    let me = slot_index(h, c);
    match power_of(card) {
        Power::GainFeeder { mask, may_cache } => {
            let cache_slot = if may_cache { me } else { NOSLOT };
            push(s, PFrame::FeederGain { p, mask, cache_slot, decline: false });
        }
        Power::GainSupply { food, n } => s.player_mut(p).food[food as usize] += n,
        Power::AllGainSupply { food } => {
            for q in 0..s.n() as usize {
                s.players[q].food[food as usize] += 1;
            }
        }
        Power::CacheSupply { food } => s.player_mut(p).slot_mut(h, c).cached[food as usize] += 1,
        Power::EggForWild { n } => push(s, PFrame::PickEgg { p, exclude: me, then: EggThen::Wild(n) }),
        Power::FoodForTuck2 { food } => {
            s.player_mut(p).food[food as usize] -= 1;
            for _ in 0..2 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot: me } });
            }
        }
        Power::EggForDraw2 => push(s, PFrame::PickEgg { p, exclude: NOSLOT, then: EggThen::Draw2 }),
        Power::Draw { n } => s.stack.push(Frame::DrawCards { p, left: n, min_id: 0, eot: false, stop: false }),
        Power::DrawThenDiscardEot { n } => {
            s.stack.push(Frame::DrawCards { p, left: n, min_id: 0, eot: true, stop: false })
        }
        Power::AllDrawDeck => {
            let order: SmallVec<[Frame; 5]> =
                s.seats_from(p).map(|q| Frame::DrawDeck { dest: DrawDest::Hand(q) }).collect();
            push_in_order(s, &order);
        }
        Power::EachGainFeeder => {
            let all = (1u8 << s.n()) - 1;
            push(s, PFrame::ChooseFirst { p, kind: FirstKind::EachGains, mask: all });
        }
        Power::FewestGainFeeder { h: fh } => {
            let mask = fewest_mask(s, fh);
            if mask.count_ones() == 1 {
                let q = Seat(mask.trailing_zeros() as u8);
                push(s, PFrame::FeederGain { p: q, mask: ANY_FOOD, cache_slot: NOSLOT, decline: true });
            } else {
                push(s, PFrame::ChooseFirst { p, kind: FirstKind::FewestGain, mask });
            }
        }
        Power::FewestDraw { h: fh } => {
            let mask = fewest_mask(s, fh);
            let order: SmallVec<[Frame; 5]> = s
                .seats_from(p)
                .filter(|q| mask >> q.0 & 1 == 1)
                .map(|q| Frame::DrawCards { p: q, left: 1, min_id: 0, eot: false, stop: false })
                .collect();
            push_in_order(s, &order);
        }
        Power::AllLay { nest } => {
            let order: SmallVec<[Frame; 5]> = s
                .seats_from(p)
                .map(|q| Frame::Power(PFrame::LayNest { p: q, nest: Some(nest), exclude: NOSLOT, second: q == p }))
                .collect();
            push_in_order(s, &order);
        }
        Power::LayAny => push(s, PFrame::LayNest { p, nest: None, exclude: NOSLOT, second: false }),
        Power::LayThis => lay_this(s, p, me),
        Power::Hunt { below } => s.stack.push(Frame::DrawDeck { dest: DrawDest::Hunt { p, slot: me, below } }),
        Power::RollOutside { food } => s.stack.push(Frame::RollOutside { p, slot: me, food }),
        Power::Move => push(s, PFrame::MoveBird { p, h, c: c as u8 }),
        Power::RepeatBrown => push(s, PFrame::RepeatPick { p, h, c: c as u8, predator: false }),
        Power::RepeatPredator => push(s, PFrame::RepeatPick { p, h, c: c as u8, predator: true }),
        Power::Trade => push(s, PFrame::TradeGive { p }),
        Power::TuckThen(b) => push(s, PFrame::TuckHand { p, slot: me, then: Some(b) }),
        pw => panic!("push_brown on non-brown power {pw:?}"),
    }
}

/// Push the frames for the WHEN PLAYED power of the bird just placed at (p, h, c).
pub fn push_when_played(s: &mut GameState, p: Seat, h: Habitat, c: usize) {
    let card = s.player(p).slot(h, c).card().expect("bird");
    if bird(card).color != PowerColor::White {
        return;
    }
    match power_of(card) {
        Power::GainAllFeeder { food } => push(s, PFrame::GainAll { p, food }),
        Power::GainSupply { food, n } => s.player_mut(p).food[food as usize] += n,
        Power::Draw { n } => s.stack.push(Frame::DrawCards { p, left: n, min_id: 0, eot: false, stop: false }),
        Power::DraftPlayersPlusOne => push(s, PFrame::OfferWhite { p, h, c: c as u8 }),
        Power::DrawTray => {
            for k in 0..3 {
                if s.tray[k] != NO_BIRD {
                    let cd = CardId(s.tray[k]);
                    s.tray[k] = NO_BIRD;
                    let pl = s.player_mut(p);
                    pl.hand.insert(cd);
                    pl.hand_public.insert(cd);
                }
            }
        }
        Power::LayEachNest { nest } => {
            for (bh, bc) in s.player(p).birds().map(|(bh, bc, _)| (bh, bc)).collect::<SmallVec<[(Habitat, usize); 15]>>() {
                if bird(CardId(s.player(p).slot(bh, bc).bird)).nest.matches(nest) {
                    lay_this(s, p, slot_index(bh, bc));
                }
            }
        }
        Power::BonusDraw2Keep1 => {
            push(s, PFrame::BonusKeep { p });
            s.stack.push(Frame::DrawBonus { p, to_limbo: true });
            s.stack.push(Frame::DrawBonus { p, to_limbo: true });
        }
        Power::PlayAnother(target) => {
            let th = target.unwrap_or(h);
            s.stack.push(Frame::PlayPick { p, src: PlaySrc::Extra(th) });
        }
        pw => panic!("push_when_played on non-white power {pw:?}"),
    }
}

// ---------------------------------------------------------------------------
// Pink windows (RULES-CORE §5.6)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PinkTrigger {
    LayAction,
    FoodAction,
    Play(Habitat),
    Predator,
}

fn pink_matches(s: &GameState, q: Seat, slot: u8, t: PinkTrigger) -> Option<bool /* auto */> {
    let (h, c) = slot_of(slot);
    let pl = s.player(q);
    let card = pl.slot(h, c).card()?;
    match (power_of(card), t) {
        (Power::PinkLayOnLayAction { nest, another }, PinkTrigger::LayAction) => {
            has_room(pl, Some(nest), if another { slot } else { NOSLOT }).then_some(false)
        }
        (Power::PinkShrike, PinkTrigger::FoodAction) => s.action_rodent.then_some(true),
        (Power::PinkPlayGain { h: ph, .. }, PinkTrigger::Play(th)) => (ph == th).then_some(true),
        (Power::PinkPlayTuck { h: ph }, PinkTrigger::Play(th)) => (ph == th && !pl.hand.is_empty()).then_some(false),
        (Power::PinkPredator, PinkTrigger::Predator) => Some(false),
        _ => None,
    }
}

/// Open pink windows for every opponent of the active player, in turn order
/// starting to the active player's left.
pub fn open_pinks(s: &mut GameState, t: PinkTrigger) {
    let active = s.active;
    let mut frames: SmallVec<[Frame; 8]> = SmallVec::new();
    for q in s.seats_from(active.next(s.n())).filter(|&q| q != active).collect::<SmallVec<[Seat; 5]>>() {
        let pl = s.player(q);
        for (h, c, sl) in pl.birds() {
            if bird(CardId(sl.bird)).color != PowerColor::Pink {
                continue;
            }
            let slot = slot_index(h, c);
            if pl.pink_spent >> slot & 1 == 1 {
                continue;
            }
            match pink_matches(s, q, slot, t) {
                Some(true) => frames.push(Frame::Power(PFrame::PinkAuto { q, slot })),
                Some(false) => frames.push(Frame::Power(PFrame::OfferPink { q, slot, trig: t })),
                None => {}
            }
        }
    }
    push_in_order(s, &frames);
}

pub fn open_pink_after_action(s: &mut GameState, action: ActionKind) {
    match action {
        ActionKind::LayEggs => open_pinks(s, PinkTrigger::LayAction),
        ActionKind::GainFood => open_pinks(s, PinkTrigger::FoodAction),
        _ => {}
    }
}

pub fn open_pink_after_play(s: &mut GameState, h: Habitat) {
    open_pinks(s, PinkTrigger::Play(h));
}

fn start_pink(s: &mut GameState, q: Seat, slot: u8) {
    let (h, c) = slot_of(slot);
    s.player_mut(q).pink_spent |= 1 << slot;
    let card = s.player(q).slot(h, c).card().expect("bird");
    match power_of(card) {
        Power::PinkLayOnLayAction { nest, another } => {
            push(s, PFrame::LayNest { p: q, nest: Some(nest), exclude: if another { slot } else { NOSLOT }, second: false })
        }
        Power::PinkShrike => s.player_mut(q).slot_mut(h, c).cached[Food::Rodent as usize] += 1,
        Power::PinkPlayGain { food, .. } => s.player_mut(q).food[food as usize] += 1,
        Power::PinkPlayTuck { .. } => push(s, PFrame::TuckHand { p: q, slot, then: None }),
        Power::PinkPredator => {
            push(s, PFrame::FeederGain { p: q, mask: ANY_FOOD, cache_slot: NOSLOT, decline: false })
        }
        pw => panic!("start_pink on {pw:?}"),
    }
}

/// A predator power succeeded (RULES-CORE §5.12–5.13).
pub fn predator_succeeded(s: &mut GameState) {
    open_pinks(s, PinkTrigger::Predator);
}

// ---------------------------------------------------------------------------
// Decisions
// ---------------------------------------------------------------------------

pub fn legal(s: &GameState, pf: &PFrame, out: &mut SmallVec<[Step; 32]>) {
    match *pf {
        PFrame::FeederGain { mask, decline, .. } => {
            for face in FACES {
                if s.feeder[face as usize] == 0 {
                    continue;
                }
                for fd in CORE_FOODS {
                    if mask >> fd as u8 & 1 == 1 && face.gives(fd) {
                        out.push(Step::Die(face, fd));
                    }
                }
            }
            let can_take = !out.is_empty();
            if s.feeder_uniform() {
                out.push(Step::Reset);
            }
            if !can_take || decline {
                out.push(Step::Stop);
            }
        }
        PFrame::CacheChoice { .. } => {
            out.push(Step::Yes);
            out.push(Step::No);
        }
        PFrame::GainChoice { mask, min, .. } => {
            for fd in CORE_FOODS {
                if fd as u8 >= min && mask >> fd as u8 & 1 == 1 {
                    out.push(Step::Food(fd));
                }
            }
        }
        PFrame::PickEgg { p, exclude, .. } => {
            for (h, c, sl) in s.player(p).birds() {
                if sl.eggs > 0 && slot_index(h, c) != exclude {
                    out.push(Step::Slot(h, c as u8));
                }
            }
        }
        PFrame::LayNest { p, nest, exclude, .. } => {
            for (h, c, sl) in s.player(p).birds() {
                let b = bird(CardId(sl.bird));
                if slot_index(h, c) != exclude && sl.eggs < b.egg_limit && nest.map_or(true, |n| b.nest.matches(n)) {
                    out.push(Step::Slot(h, c as u8));
                }
            }
        }
        PFrame::TuckHand { p, .. } => {
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
        }
        PFrame::MoveBird { p, h, .. } => {
            for o in HABITATS {
                if o != h && s.player(p).birds_in(o) < ROW_LEN {
                    out.push(Step::Habitat(o));
                }
            }
        }
        PFrame::RepeatPick { p, h, c, predator } => {
            for t in repeat_targets(s, p, h, c as usize, predator) {
                out.push(Step::Slot(h, t as u8));
            }
        }
        PFrame::TradeGive { p } => {
            for fd in CORE_FOODS {
                if s.player(p).food[fd as usize] > 0 {
                    out.push(Step::Food(fd));
                }
            }
        }
        PFrame::TradeGet { gave, .. } => {
            for fd in CORE_FOODS {
                if fd != gave {
                    out.push(Step::Food(fd));
                }
            }
        }
        PFrame::ChooseFirst { mask, .. } => {
            for q in s.seats() {
                if mask >> q.0 & 1 == 1 {
                    out.push(Step::Seat(q));
                }
            }
        }
        PFrame::GainAll { .. } => {
            if s.feeder_uniform() {
                out.push(Step::Reset);
            }
            out.push(Step::Yes);
        }
        PFrame::PoolDraw { min_id, .. } => {
            for cd in s.tray_cards() {
                if cd.0 >= min_id {
                    out.push(Step::Card(cd));
                }
            }
            if deck_nonempty(s) {
                out.push(Step::Deck);
            }
        }
        PFrame::PoolPick { owner, k } => {
            for cd in s.limbo.iter() {
                out.push(Step::Card(cd));
            }
            let picker = Seat((owner.0 + k) % s.n());
            if picker != owner && !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::BonusKeep { .. } => {
            for b in s.bonus_limbo.iter() {
                out.push(Step::Bonus(b));
            }
        }
        PFrame::OfferPink { .. } | PFrame::OfferWhite { .. } => {
            out.push(Step::Yes);
            out.push(Step::No);
        }
        PFrame::GainAllTake { .. } | PFrame::PinkAuto { .. } => {}
    }
}

fn tuck_from_hand(s: &mut GameState, p: Seat, slot: u8, cd: CardId) {
    let (h, c) = slot_of(slot);
    let was_public = s.player(p).hand_public.contains(cd);
    let pl = s.player_mut(p);
    pl.hand.remove(cd);
    pl.hand_public.remove(cd);
    pl.slot_mut(h, c).tucked += 1;
    s.tucked.insert(cd);
    if was_public {
        s.tucked_public.insert(cd);
    } else {
        s.player_mut(p).seen.insert(cd); // only the tucker knows it
    }
}

pub fn apply(s: &mut GameState, pf: PFrame, step: Step) {
    match (pf, step) {
        (PFrame::FeederGain { p, cache_slot, .. }, Step::Die(face, fd)) => {
            s.feeder[face as usize] -= 1;
            s.player_mut(p).food[fd as usize] += 1;
            if cache_slot != NOSLOT {
                push(s, PFrame::CacheChoice { p, slot: cache_slot, food: fd });
            }
            if s.feeder_count() == 0 {
                s.stack.push(Frame::RollFeeder);
            }
        }
        (PFrame::FeederGain { p, mask, cache_slot, .. }, Step::Reset) => {
            // Q14: a reset is part of gaining food, so a recipient who resets
            // must then take a die if one qualifies (Stop stays available only
            // when none does, "if available").
            push(s, PFrame::FeederGain { p, mask, cache_slot, decline: false });
            s.stack.push(Frame::RollFeeder);
        }
        (PFrame::FeederGain { .. }, Step::Stop) => {}
        (PFrame::CacheChoice { p, slot, food }, Step::Yes) => {
            let (h, c) = slot_of(slot);
            let pl = s.player_mut(p);
            pl.food[food as usize] -= 1;
            pl.slot_mut(h, c).cached[food as usize] += 1;
        }
        (PFrame::CacheChoice { .. }, Step::No) => {}
        (PFrame::GainChoice { p, left, mask, .. }, Step::Food(fd)) => {
            s.player_mut(p).food[fd as usize] += 1;
            if left > 1 {
                push(s, PFrame::GainChoice { p, left: left - 1, mask, min: fd as u8 });
            }
        }
        (PFrame::PickEgg { p, then, .. }, Step::Slot(h, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs -= 1;
            match then {
                EggThen::Wild(n) => push(s, PFrame::GainChoice { p, left: n, mask: ANY_FOOD, min: 0 }),
                EggThen::Draw2 => s.stack.push(Frame::DrawCards { p, left: 2, min_id: 0, eot: false, stop: false }),
            }
        }
        (PFrame::LayNest { p, nest, second, .. }, Step::Slot(h, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs += 1;
            if second {
                push(s, PFrame::LayNest { p, nest, exclude: slot_index(h, c as usize), second: false });
            }
        }
        (PFrame::TuckHand { p, slot, then }, Step::Card(cd)) => {
            tuck_from_hand(s, p, slot, cd);
            match then {
                None => {}
                Some(TuckBenefit::Draw) => {
                    s.stack.push(Frame::DrawCards { p, left: 1, min_id: 0, eot: false, stop: false })
                }
                Some(TuckBenefit::LayAny) => push(s, PFrame::LayNest { p, nest: None, exclude: NOSLOT, second: false }),
                Some(TuckBenefit::LayThis) => lay_this(s, p, slot),
                Some(TuckBenefit::Gain(mask)) => {
                    if mask.count_ones() == 1 {
                        s.player_mut(p).food[mask.trailing_zeros() as usize] += 1;
                    } else {
                        push(s, PFrame::GainChoice { p, left: 1, mask, min: 0 });
                    }
                }
            }
        }
        (PFrame::MoveBird { p, h, c }, Step::Habitat(to)) => {
            let pl = s.player_mut(p);
            let moved = *pl.slot(h, c as usize);
            *pl.slot_mut(h, c as usize) = MatSlot::EMPTY;
            pl.row_len[h as usize] -= 1;
            let col = pl.birds_in(to);
            *pl.slot_mut(to, col) = moved;
            pl.row_len[to as usize] += 1;
            // Pink "spent" marks follow the bird (core pink birds never move,
            // but keep the bookkeeping honest).
            let from = slot_index(h, c as usize);
            let dest = slot_index(to, col);
            if pl.pink_spent >> from & 1 == 1 {
                pl.pink_spent &= !(1 << from);
                pl.pink_spent |= 1 << dest;
            }
        }
        (PFrame::RepeatPick { p, h, .. }, Step::Slot(_, t)) => push_brown(s, p, h, t as usize),
        (PFrame::TradeGive { p }, Step::Food(fd)) => {
            s.player_mut(p).food[fd as usize] -= 1;
            push(s, PFrame::TradeGet { p, gave: fd });
        }
        (PFrame::TradeGet { p, .. }, Step::Food(fd)) => s.player_mut(p).food[fd as usize] += 1,
        (PFrame::ChooseFirst { mask, .. }, Step::Seat(first)) => {
            let order: SmallVec<[Frame; 5]> = s
                .seats_from(first)
                .filter(|q| mask >> q.0 & 1 == 1)
                .map(|q| Frame::Power(PFrame::FeederGain { p: q, mask: ANY_FOOD, cache_slot: NOSLOT, decline: true }))
                .collect();
            push_in_order(s, &order);
        }
        (PFrame::GainAll { p, food }, Step::Reset) => {
            push(s, PFrame::GainAllTake { p, food });
            s.stack.push(Frame::RollFeeder);
        }
        (PFrame::GainAll { p, food }, Step::Yes) => gain_all(s, p, food),
        (PFrame::PoolDraw { p, left, .. }, Step::Card(cd)) => {
            let k = s.tray.iter().position(|&b| b == cd.0).expect("tray card");
            s.tray[k] = NO_BIRD;
            s.limbo.insert(cd);
            pool_next(s, p, left - 1, cd.0 + 1);
        }
        (PFrame::PoolDraw { p, left, .. }, Step::Deck) => {
            pool_next(s, p, left - 1, 0);
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Pool });
        }
        (PFrame::PoolPick { owner, k }, Step::Card(cd)) => {
            let picker = Seat((owner.0 + k) % s.n());
            s.limbo.remove(cd);
            let pl = s.player_mut(picker);
            pl.hand.insert(cd);
            pl.hand_public.insert(cd);
            pool_pick_next(s, owner, k);
        }
        (PFrame::PoolPick { owner, k }, Step::Stop) => pool_pick_next(s, owner, k),
        (PFrame::BonusKeep { p }, Step::Bonus(b)) => {
            s.player_mut(p).bonus.insert(b);
            s.bonus_limbo.remove(b);
            s.bonus_discard.0 |= s.bonus_limbo.0;
            s.bonus_limbo = Default::default();
            s.player_mut(p).bonus_seen = Default::default();
        }
        (PFrame::OfferPink { q, slot, .. }, Step::Yes) => start_pink(s, q, slot),
        (PFrame::OfferPink { .. }, Step::No) => {}
        (PFrame::OfferWhite { p, .. }, Step::Yes) => {
            let n = s.n() + 1;
            push(s, PFrame::PoolDraw { p, left: n, min_id: 0 });
        }
        (PFrame::OfferWhite { .. }, Step::No) => {}
        (pf, st) => panic!("step {st:?} does not apply to {pf:?}"),
    }
}

fn pool_next(s: &mut GameState, p: Seat, left: u8, min_id: u16) {
    if left > 0 {
        push(s, PFrame::PoolDraw { p, left, min_id });
    } else {
        push(s, PFrame::PoolPick { owner: p, k: 0 });
    }
}

/// After pick k: the next seat picks; after every seat has picked once, the
/// owner takes the extra card (k == n); anything left is discarded (Q7).
fn pool_pick_next(s: &mut GameState, owner: Seat, k: u8) {
    let n = s.n();
    if k + 1 < n {
        push(s, PFrame::PoolPick { owner, k: k + 1 });
    } else if k + 1 == n {
        // The owner's extra card.
        push(s, PFrame::PoolPick { owner, k: n });
    } else {
        let rest = s.limbo;
        s.discard = s.discard.union(&rest);
        s.limbo = CardSet::EMPTY;
    }
}

fn gain_all(s: &mut GameState, p: Seat, food: Food) {
    let mut gained = 0u8;
    for face in FACES {
        if face.gives(food) {
            gained += s.feeder[face as usize];
            s.feeder[face as usize] = 0;
        }
    }
    s.player_mut(p).food[food as usize] += gained;
    if s.feeder_count() == 0 {
        s.stack.push(Frame::RollFeeder); // refill, but the power is over (Q7)
    }
}

// ---------------------------------------------------------------------------
// Automatic frames and skipping empty decisions
// ---------------------------------------------------------------------------

/// Called by `engine::settle` with a power frame on top. Returns true if it
/// handled (popped) the frame and settling should continue.
pub fn settle(s: &mut GameState, pf: PFrame) -> bool {
    match pf {
        PFrame::GainAllTake { p, food } => {
            s.stack.pop();
            gain_all(s, p, food);
            true
        }
        PFrame::PinkAuto { q, slot } => {
            s.stack.pop();
            start_pink(s, q, slot);
            true
        }
        // Re-check a pink when its turn comes: an earlier pink of the same
        // player may have used up what it needed. Not offering it keeps it
        // unspent (Q5).
        PFrame::OfferPink { q, slot, trig } if pink_matches(s, q, slot, trig).is_none() => {
            s.stack.pop();
            true
        }
        PFrame::GainAll { p, food } if !s.feeder_uniform() => {
            // Nothing to choose: take now.
            s.stack.pop();
            gain_all(s, p, food);
            true
        }
        _ => {
            let mut out = SmallVec::new();
            legal(s, &pf, &mut out);
            if out.is_empty() {
                // Nothing possible: the power does nothing here.
                s.stack.pop();
                if let PFrame::PoolPick { owner, k } = pf {
                    pool_pick_next(s, owner, k);
                }
                if let PFrame::PoolDraw { p, .. } = pf {
                    pool_next(s, p, 0, 0);
                }
                true
            } else {
                false
            }
        }
    }
}

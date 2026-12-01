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
use crate::data::powers::{
    core_power, european_power, nest_bit, BonusThen, PlayPayment, Power, TuckBenefit, ANY_FOOD,
};
use crate::data::{bird, Nest, PowerColor, Set, N_BIRDS};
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
                match b.set {
                    Set::Core => core_power(b.name).unwrap_or_else(|| panic!("core bird {} has no encoding", b.name)),
                    Set::European => european_power(b.name)
                        .unwrap_or_else(|| panic!("european bird {} has no encoding", b.name)),
                    _ => Power::None, // later expansions: not yet encoded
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
    /// Decision: lay 1 egg on one of your birds whose nest is in `nests`
    /// (bit = `Nest`; 0 = any bird; star nests always match), not `exclude`;
    /// `second`: then you may lay one more on a different bird.
    LayNest { p: Seat, nests: u8, exclude: u8, second: bool },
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

    // ---- European (RULES-EUROPEAN §EU-7) ------------------------------------
    /// Decision: remove 1 die from the feeder (or reset first when uniform).
    RemoveDie { p: Seat },
    /// Decision: the player to steal food in `mask` from; the food is cached on
    /// `slot`, or goes to the supply if `slot == NOSLOT`.
    StealPick { p: Seat, mask: u8, slot: u8 },
    /// Decision: which food to steal from `q`.
    StealFood { p: Seat, q: Seat, mask: u8, slot: u8 },
    /// Decision: the food type every player gains (Bluethroat).
    AllGainPick { p: Seat },
    /// Decision: cache 1 [seed] from the supply on a bird in `h` (column >=
    /// `min_c`), or Stop once `n >= 1` birds got one (Eurasian Nutcracker).
    CacheOnBirds { p: Seat, h: Habitat, min_c: u8, left: u8, n: u8 },
    /// Decision: take a tray card that can live in a habitat of `habs`.
    TrayPick { p: Seat, habs: u8 },
    /// Decision: a bird in `h` (column >= `min_c`) to tuck a hand card behind,
    /// or Stop once `n >= 1` (Chaffinch family). Cards go in ascending id.
    TuckBehind { p: Seat, h: Habitat, min_c: u8, left: u8, min_id: u16, n: u8, draw: bool },
    /// Decision: the hand card (id >= `min_id`) to tuck behind `slot`.
    TuckCardTo { p: Seat, slot: u8, min_id: u16 },
    /// Decision: tuck a hand card (id >= `min_id`) behind `slot`, or Stop once
    /// `n >= 1`; then draw `n` (Ruff, Hooded Crow, Greater Flamingo).
    TuckSelf { p: Seat, slot: u8, left: u8, min_id: u16, n: u8 },
    /// Decision: choose a card of `GameState::drawn`: `tuck` → tuck it behind
    /// `slot` and keep the rest (Audouin's Gull); else keep it and discard the
    /// rest (Red Knot).
    DrawnPick { p: Seat, slot: u8, tuck: bool },
    /// Decision: pay for "play another bird in `h`" (§EU-7.7).
    PayForPlay { p: Seat, pay: PlayPayment, h: Habitat },
    /// Decision: place the bird at (h, c) sideways (Yes) or upright (No).
    Sideways { p: Seat, h: Habitat, c: u8 },
    /// Decision: `Action(1)` gain a die, `Action(2)` lay an egg, `Action(3)`
    /// draw a card; `opts` = bits of the allowed ones.
    BonusChoice { p: Seat, opts: u8 },
    /// Decision: a habitat with birds and no eggs (Lesser Whitethroat).
    TealHabitat { p: Seat },
    /// Decision: lay 1 egg on a bird in `h` (column >= `min_c`), or Stop once
    /// `n >= 1`.
    LayEach { p: Seat, h: Habitat, min_c: u8, n: u8 },
    /// Decision: discard a food in `mask` (types non-decreasing from `min`),
    /// or Stop once `n >= 1`; then tuck `n` cards from the deck behind `slot`.
    DiscardTuck { p: Seat, slot: u8, mask: u8, left: u8, min: u8, n: u8 },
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
            | PFrame::OfferWhite { p, .. }
            | PFrame::RemoveDie { p }
            | PFrame::StealPick { p, .. }
            | PFrame::StealFood { p, .. }
            | PFrame::AllGainPick { p }
            | PFrame::CacheOnBirds { p, .. }
            | PFrame::TrayPick { p, .. }
            | PFrame::TuckBehind { p, .. }
            | PFrame::TuckCardTo { p, .. }
            | PFrame::TuckSelf { p, .. }
            | PFrame::DrawnPick { p, .. }
            | PFrame::PayForPlay { p, .. }
            | PFrame::Sideways { p, .. }
            | PFrame::BonusChoice { p, .. }
            | PFrame::TealHabitat { p }
            | PFrame::LayEach { p, .. }
            | PFrame::DiscardTuck { p, .. } => p,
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
// Food helpers: spendable caches (RULES-EUROPEAN §EU-3.2) and "gained this
// turn" (§EU-3.3)
// ---------------------------------------------------------------------------

fn euro(s: &GameState) -> bool {
    s.cfg.has_set(Set::European)
}

fn is_spendable(card: u16) -> bool {
    power_of(CardId(card)) == Power::CacheSpendable
}

/// [seed] cached on Coal Tit / Eurasian Nuthatch: spendable at any time.
pub fn spendable_seed(s: &GameState, p: Seat) -> u32 {
    if !euro(s) {
        return 0;
    }
    s.player(p)
        .birds()
        .filter(|(_, _, sl)| is_spendable(sl.bird))
        .map(|(_, _, sl)| sl.cached[Food::Seed as usize] as u32)
        .sum()
}

/// Food `p` can spend: the supply, plus spendable cached [seed].
pub fn avail(s: &GameState, p: Seat, f: Food) -> u32 {
    let n = s.player(p).food[f as usize] as u32;
    if f == Food::Seed {
        n + spendable_seed(s, p)
    } else {
        n
    }
}

/// The food `p` can spend, as a payment supply (RULES-CORE §4.3, §EU-3.2).
pub fn eff_food(s: &GameState, p: Seat) -> [u8; N_FOOD] {
    let mut f = s.player(p).food;
    f[Food::Seed as usize] += spendable_seed(s, p) as u8;
    f
}

/// Spend 1 `f`: from the supply first, then from a spendable cache
/// ([DECISION] §EU-3.2: the supply is always used first).
pub fn spend(s: &mut GameState, p: Seat, f: Food) {
    let pl = s.player_mut(p);
    if pl.food[f as usize] > 0 {
        pl.food[f as usize] -= 1;
        return;
    }
    assert_eq!(f, Food::Seed, "spending food that is not there");
    for h in HABITATS {
        for c in 0..pl.birds_in(h) {
            let sl = pl.slot_mut(h, c);
            if is_spendable(sl.bird) && sl.cached[Food::Seed as usize] > 0 {
                sl.cached[Food::Seed as usize] -= 1;
                return;
            }
        }
    }
    panic!("no spendable seed");
}

/// `p` gains `n` of `f` into the supply (tracked for European Robin).
pub fn gain(s: &mut GameState, p: Seat, f: Food, n: u8) {
    s.player_mut(p).food[f as usize] += n;
    note_gained(s, p, f);
}

fn note_gained(s: &mut GameState, p: Seat, f: Food) {
    if p == s.active && !s.round_end {
        s.turn_gained |= 1 << f as u8;
    }
}

// ---------------------------------------------------------------------------
// Usability (RULES-CORE §5.4: costs must be payable; plus "would do nothing")
// ---------------------------------------------------------------------------

/// Does a bird with nest `n` match the nest mask (0 = any bird)?
fn nest_ok(n: Nest, nests: u8) -> bool {
    nests == 0 || (n != Nest::NoNest && (n == Nest::Wild || nests & nest_bit(n) != 0))
}

fn has_room(pl: &Player, nests: u8, exclude: u8) -> bool {
    pl.birds().any(|(h, c, sl)| {
        let b = bird(CardId(sl.bird));
        slot_index(h, c) != exclude && sl.eggs < b.egg_limit && nest_ok(b.nest, nests)
    })
}

fn room_at(pl: &Player, h: Habitat, c: usize) -> u8 {
    let sl = pl.slot(h, c);
    bird(CardId(sl.bird)).egg_limit.saturating_sub(sl.eggs)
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

/// The most action cubes any other player has on the `h` row (§EU-2.2).
/// [DECISION] "Choose 1 other player" powers with a count-only benefit take
/// the best player (a smaller count is never better: the powers allow less).
fn max_other_cubes(s: &GameState, p: Seat, h: Habitat) -> u8 {
    s.seats().filter(|&q| q != p).map(|q| s.player(q).cubes_on[1 + h as usize]).max().unwrap_or(0)
}

fn predators(pl: &Player) -> u8 {
    pl.birds().filter(|(_, _, sl)| bird(CardId(sl.bird)).predator).count() as u8
}

fn tray_living(s: &GameState, habs: u8) -> impl Iterator<Item = CardId> + '_ {
    s.tray_cards().filter(move |&c| bird(c).habitats & habs != 0)
}

fn steal_victims(s: &GameState, p: Seat, mask: u8) -> impl Iterator<Item = Seat> + '_ {
    s.seats()
        .filter(move |&q| q != p && CORE_FOODS.iter().any(|&f| mask >> f as u8 & 1 == 1 && s.player(q).food[f as usize] > 0))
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
        Power::FoodForTuck2 { food } => avail(s, p, food) > 0 && deck_nonempty(s),
        Power::EggForDraw2 => pl.total_eggs() > 0 && any_card_to_draw(s),
        Power::Draw { .. } | Power::DrawThenDiscardEot { .. } => any_card_to_draw(s),
        Power::AllDrawDeck => deck_nonempty(s),
        Power::EachGainFeeder | Power::FewestGainFeeder { .. } | Power::FewestDraw { .. } => true,
        Power::AllLay { .. } => true,
        Power::LayAny => has_room(pl, 0, NOSLOT),
        Power::LayThis => pl.slot(h, c).eggs < bird(card).egg_limit,
        Power::Hunt { .. } => deck_nonempty(s),
        Power::RollOutside { .. } | Power::RollOutsideLay { .. } | Power::RollOutsideEach { .. } => dice_outside(s) > 0,
        Power::Move => c + 1 == pl.birds_in(h) && HABITATS.iter().any(|&o| o != h && pl.spaces_in(o) < ROW_LEN),
        Power::RepeatBrown => repeat_targets(s, p, h, c, false).next().is_some(),
        Power::RepeatPredator => repeat_targets(s, p, h, c, true).next().is_some(),
        Power::Trade => CORE_FOODS.iter().any(|&f| avail(s, p, f) > 0),
        Power::TuckThen(_) => !pl.hand.is_empty(),
        // ---- European ----
        Power::CacheSpendable | Power::ResetGain { .. } | Power::RemoveDieGainSeed | Power::AllGainChosen => true,
        Power::GainAllFeeder { food } => feeder_offers(s, 1 << food as u8) || s.feeder_uniform(),
        Power::Steal { mask, .. } => steal_victims(s, p, mask).next().is_some(),
        Power::GainAlreadyGained => s.turn_gained & ANY_FOOD != 0,
        Power::CacheOnForestBirds => pl.food[Food::Seed as usize] > 0 && pl.birds_in(Habitat::Forest) > 0,
        Power::DiscardForLay2 { food } => avail(s, p, food) > 0 && room_at(pl, h, c) > 0,
        Power::LayColumn => {
            let col = pl.space_of(h, c);
            HABITATS.iter().any(|&r| pl.bird_at_space(r, col).is_some_and(|b| room_at(pl, r, b) > 0))
        }
        Power::TrayRefresh => s.tray_cards().next().is_some() || deck_nonempty(s),
        Power::TrayTakeLiving { h: lh } => tray_living(s, 1 << lh as u8).next().is_some(),
        Power::DrawOthersDeck { .. } => any_card_to_draw(s),
        Power::DrawAsidePerEmpty => pl.spaces_in(h) < ROW_LEN && any_card_to_draw(s),
        Power::TuckBehindBirds { .. } => !pl.hand.is_empty(),
        Power::TuckPerCubes { h: ch } => !pl.hand.is_empty() && max_other_cubes(s, p, ch) > 0,
        Power::DeckDraw2Tuck1 => deck_nonempty(s),
        Power::PayThenPlay { pay, h: ph } => !pay_options(s, p, pay, ph).is_empty(),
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

/// The payment steps of a "pay X, then play another bird in `h`" power after
/// which some bird in hand can still be played there (§EU-7.7). Paying for a
/// play that cannot happen is legal but strictly dominated, so it is pruned.
fn pay_options(s: &GameState, p: Seat, pay: PlayPayment, h: Habitat) -> SmallVec<[Step; 16]> {
    let mut out = SmallVec::new();
    let can_after = |t: &GameState| {
        t.player(p).hand.iter().any(|c| crate::engine::playable(t, p, c, PlaySrc::Extra(h)))
    };
    match pay {
        PlayPayment::AnyFood => {
            for f in CORE_FOODS {
                if avail(s, p, f) > 0 {
                    let mut t = *s;
                    spend(&mut t, p, f);
                    if can_after(&t) {
                        out.push(Step::Food(f));
                    }
                }
            }
        }
        PlayPayment::Card => {
            for c in s.player(p).hand.iter() {
                let mut t = *s;
                t.player_mut(p).hand.remove(c);
                if can_after(&t) {
                    out.push(Step::Card(c));
                }
            }
        }
        PlayPayment::Egg => {
            for (bh, bc, sl) in s.player(p).birds() {
                if sl.eggs > 0 {
                    let mut t = *s;
                    t.player_mut(p).slot_mut(bh, bc).eggs -= 1;
                    if can_after(&t) {
                        out.push(Step::Slot(bh, bc as u8));
                    }
                }
            }
        }
    }
    out
}

/// Is the round-end (teal) power of the bird at (p, h, c) usable now (§EU-2.1)?
pub fn teal_usable(s: &GameState, p: Seat, h: Habitat, c: usize) -> bool {
    let pl = s.player(p);
    let Some(card) = pl.slot(h, c).card() else { return false };
    if bird(card).color != PowerColor::Teal {
        return false;
    }
    let me = slot_index(h, c);
    match power_of(card) {
        Power::TealCubesLay { h: ch } => max_other_cubes(s, p, ch) > 0 && room_at(pl, h, c) > 0,
        Power::TealCubesCache { h: ch } => max_other_cubes(s, p, ch) > 0,
        Power::TealCachePerPredator => s.seats().any(|q| predators(s.player(q)) > 0),
        Power::TealLayPerNest { nest } => {
            room_at(pl, h, c) > 0
                && pl.birds().any(|(bh, bc, sl)| slot_index(bh, bc) != me && bird(CardId(sl.bird)).nest.matches(nest))
        }
        Power::TealLayHabitatNoEggs => HABITATS.iter().any(|&r| habitat_no_eggs(pl, r)),
        Power::TealResetGainAll { .. } => true,
        Power::TealTuckDraw { .. } => !pl.hand.is_empty(),
        Power::TuckPerCubes { h: ch } => !pl.hand.is_empty() && max_other_cubes(s, p, ch) > 0,
        Power::TealDiscardTuck { mask } => {
            deck_nonempty(s) && CORE_FOODS.iter().any(|&f| mask >> f as u8 & 1 == 1 && avail(s, p, f) > 0)
        }
        Power::TealPlayIfAllActions => {
            pl.cubes_on.iter().all(|&k| k > 0)
                && pl.hand.iter().any(|cd| crate::engine::playable(s, p, cd, PlaySrc::Any))
        }
        _ => false,
    }
}

/// A habitat with at least one bird, no eggs, and room for one (§EU-7.4).
fn habitat_no_eggs(pl: &Player, h: Habitat) -> bool {
    let n = pl.birds_in(h);
    n > 0 && (0..n).all(|c| pl.slot(h, c).eggs == 0) && (0..n).any(|c| room_at(pl, h, c) > 0)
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
    lay_up_to(s, p, slot, 1);
}

fn lay_up_to(s: &mut GameState, p: Seat, slot: u8, n: u8) {
    let (h, c) = slot_of(slot);
    let sl = s.player_mut(p).slot_mut(h, c);
    let room = bird(CardId(sl.bird)).egg_limit.saturating_sub(sl.eggs);
    sl.eggs += n.min(room);
}

fn draw_cards(p: Seat, n: u8) -> Frame {
    Frame::DrawCards { p, left: n, min_id: 0, eot: false, stop: false, to: DrawTo::Hand }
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
        Power::GainSupply { food, n } => gain(s, p, food, n),
        Power::AllGainSupply { food } => {
            for q in 0..s.n() {
                gain(s, Seat(q), food, 1);
            }
        }
        Power::CacheSupply { food } => s.player_mut(p).slot_mut(h, c).cached[food as usize] += 1,
        Power::EggForWild { n } => push(s, PFrame::PickEgg { p, exclude: me, then: EggThen::Wild(n) }),
        Power::FoodForTuck2 { food } => {
            spend(s, p, food);
            for _ in 0..2 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot: me } });
            }
        }
        Power::EggForDraw2 => push(s, PFrame::PickEgg { p, exclude: NOSLOT, then: EggThen::Draw2 }),
        Power::Draw { n } => s.stack.push(draw_cards(p, n)),
        Power::DrawThenDiscardEot { n } => s.stack.push(Frame::DrawCards {
            p,
            left: n,
            min_id: 0,
            eot: true,
            stop: false,
            to: DrawTo::Hand,
        }),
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
            let order: SmallVec<[Frame; 5]> =
                s.seats_from(p).filter(|q| mask >> q.0 & 1 == 1).map(|q| draw_cards(q, 1)).collect();
            push_in_order(s, &order);
        }
        Power::AllLay { nest } => {
            let order: SmallVec<[Frame; 5]> = s
                .seats_from(p)
                .map(|q| Frame::Power(PFrame::LayNest { p: q, nests: nest_bit(nest), exclude: NOSLOT, second: q == p }))
                .collect();
            push_in_order(s, &order);
        }
        Power::LayAny => push(s, PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false }),
        Power::LayThis => lay_this(s, p, me),
        Power::Hunt { below } => s.stack.push(Frame::DrawDeck { dest: DrawDest::Hunt { p, slot: me, below } }),
        Power::RollOutside { food } => {
            s.stack.push(Frame::RollOutside { p, slot: me, food, effect: OutsideEffect::Cache1 })
        }
        Power::Move => push(s, PFrame::MoveBird { p, h, c: c as u8 }),
        Power::RepeatBrown => push(s, PFrame::RepeatPick { p, h, c: c as u8, predator: false }),
        Power::RepeatPredator => push(s, PFrame::RepeatPick { p, h, c: c as u8, predator: true }),
        Power::Trade => push(s, PFrame::TradeGive { p }),
        Power::TuckThen(b) => push(s, PFrame::TuckHand { p, slot: me, then: Some(b) }),
        // ---- European ----
        Power::CacheSpendable => {
            note_gained(s, p, Food::Seed);
            s.player_mut(p).slot_mut(h, c).cached[Food::Seed as usize] += 1;
        }
        Power::GainAllFeeder { food } => push(s, PFrame::GainAll { p, food }),
        Power::ResetGain { mask } => {
            push(s, PFrame::FeederGain { p, mask, cache_slot: NOSLOT, decline: false });
            s.stack.push(Frame::RollFeeder);
        }
        Power::RemoveDieGainSeed => push(s, PFrame::RemoveDie { p }),
        Power::Steal { mask, cache } => push(s, PFrame::StealPick { p, mask, slot: if cache { me } else { NOSLOT } }),
        Power::GainAlreadyGained => {
            let mask = s.turn_gained & ANY_FOOD;
            if mask.count_ones() == 1 {
                gain(s, p, Food::from_index(mask.trailing_zeros() as usize), 1);
            } else {
                push(s, PFrame::GainChoice { p, left: 1, mask, min: 0 });
            }
        }
        Power::AllGainChosen => push(s, PFrame::AllGainPick { p }),
        Power::CacheOnForestBirds => {
            push(s, PFrame::CacheOnBirds { p, h: Habitat::Forest, min_c: 0, left: 5, n: 0 })
        }
        Power::DiscardForLay2 { food } => {
            spend(s, p, food);
            lay_up_to(s, p, me, 2);
        }
        Power::LayColumn => {
            let col = s.player(p).space_of(h, c);
            for r in HABITATS {
                if let Some(b) = s.player(p).bird_at_space(r, col) {
                    lay_this(s, p, slot_index(r, b));
                }
            }
        }
        Power::RollOutsideLay { food } => {
            s.stack.push(Frame::RollOutside { p, slot: me, food, effect: OutsideEffect::LayEgg })
        }
        Power::RollOutsideEach { food } => {
            s.stack.push(Frame::RollOutside { p, slot: me, food, effect: OutsideEffect::CacheEach })
        }
        Power::TrayRefresh => {
            for k in 0..3 {
                if s.tray[k] != NO_BIRD {
                    s.discard.insert(CardId(s.tray[k]));
                    s.tray[k] = NO_BIRD;
                }
            }
            push(s, PFrame::TrayPick { p, habs: 0b111 });
            for k in (0..3).rev() {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k) });
            }
        }
        Power::TrayTakeLiving { h: lh } => push(s, PFrame::TrayPick { p, habs: 1 << lh as u8 }),
        Power::DrawOthersDeck { n } => {
            let mut order: SmallVec<[Frame; 5]> = SmallVec::new();
            order.push(draw_cards(p, n));
            for q in s.seats_from(p).skip(1) {
                order.push(Frame::DrawDeck { dest: DrawDest::Hand(q) });
            }
            push_in_order(s, &order);
        }
        Power::DrawAsidePerEmpty => {
            let n = (ROW_LEN - s.player(p).spaces_in(h)) as u8;
            s.aside_keeps += 1;
            s.stack.push(Frame::DrawCards { p, left: n, min_id: 0, eot: false, stop: false, to: DrawTo::Aside });
        }
        Power::TuckBehindBirds { max, draw } => {
            push(s, PFrame::TuckBehind { p, h, min_c: 0, left: max, min_id: 0, n: 0, draw })
        }
        Power::TuckPerCubes { h: ch } => {
            let n = max_other_cubes(s, p, ch);
            push(s, PFrame::TuckSelf { p, slot: me, left: n, min_id: 0, n: 0 });
        }
        Power::DeckDraw2Tuck1 => {
            s.drawn_owner = p;
            push(s, PFrame::DrawnPick { p, slot: me, tuck: true });
            for _ in 0..2 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
        }
        Power::PayThenPlay { pay, h: ph } => push(s, PFrame::PayForPlay { p, pay, h: ph }),
        pw => panic!("push_brown on non-brown power {pw:?}"),
    }
}

/// Push the frames for the WHEN PLAYED power of the bird just placed at (p, h, c).
pub fn push_when_played(s: &mut GameState, p: Seat, h: Habitat, c: usize) {
    let card = s.player(p).slot(h, c).card().expect("bird");
    if bird(card).color != PowerColor::White {
        return;
    }
    let me = slot_index(h, c);
    match power_of(card) {
        Power::GainAllFeeder { food } => push(s, PFrame::GainAll { p, food }),
        Power::GainSupply { food, n } => gain(s, p, food, n),
        Power::Draw { n } => s.stack.push(draw_cards(p, n)),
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
        // ---- European ----
        // Cost alternatives: already resolved while playing (§EU-7.1, §EU-7.2).
        Power::PlayOnTop | Power::PayRodentsWithCards => {}
        Power::Sideways => {
            // Only where 2 spaces are free; in the 5th column it is played
            // upright, forgoing the power (§EU-4.1).
            if s.player(p).space_of(h, c) + 2 <= ROW_LEN {
                push(s, PFrame::Sideways { p, h, c: c as u8 });
            }
        }
        Power::BonusThen(then) => {
            let next = match then {
                BonusThen::Draw3Keep1 => {
                    s.drawn_owner = p;
                    push(s, PFrame::DrawnPick { p, slot: me, tuck: false });
                    Frame::DrawCards { p, left: 3, min_id: 0, eot: false, stop: false, to: DrawTo::Drawn }
                }
                BonusThen::Die => Frame::Power(PFrame::FeederGain { p, mask: ANY_FOOD, cache_slot: NOSLOT, decline: false }),
                BonusThen::CardOrEgg => Frame::Power(PFrame::BonusChoice { p, opts: 0b1100 }),
                BonusThen::DieEggOrCard => Frame::Power(PFrame::BonusChoice { p, opts: 0b1110 }),
            };
            s.stack.push(next);
            s.stack.push(Frame::DrawBonus { p, to_limbo: false });
        }
        pw => panic!("push_when_played on non-white power {pw:?}"),
    }
}

/// Push the frames for the ROUND END power of the bird at (p, h, c) (§EU-2.1).
pub fn push_teal(s: &mut GameState, p: Seat, h: Habitat, c: usize) {
    let card = s.player(p).slot(h, c).card().expect("bird");
    let me = slot_index(h, c);
    match power_of(card) {
        Power::TealCubesLay { h: ch } => {
            let n = max_other_cubes(s, p, ch);
            lay_up_to(s, p, me, n);
        }
        Power::TealCubesCache { h: ch } => {
            // [DECISION] §EU-7.3: cached food scores 1 point wherever it sits;
            // only [seed] on a spendable-cache bird is worth more, so the
            // food is cached as [seed] there if possible, else on this bird.
            let n = max_other_cubes(s, p, ch);
            let pl = s.player(p);
            let target = pl.birds().find(|(_, _, sl)| is_spendable(sl.bird)).map(|(bh, bc, _)| (bh, bc)).unwrap_or((h, c));
            s.player_mut(p).slot_mut(target.0, target.1).cached[Food::Seed as usize] += n;
        }
        Power::TealCachePerPredator => {
            let n = s.seats().map(|q| predators(s.player(q))).max().unwrap_or(0);
            s.player_mut(p).slot_mut(h, c).cached[Food::Rodent as usize] += n;
        }
        Power::TealLayPerNest { nest } => {
            let n = s
                .player(p)
                .birds()
                .filter(|&(bh, bc, sl)| slot_index(bh, bc) != me && bird(CardId(sl.bird)).nest.matches(nest))
                .count() as u8;
            lay_up_to(s, p, me, n);
        }
        Power::TealLayHabitatNoEggs => push(s, PFrame::TealHabitat { p }),
        Power::TealResetGainAll { food } => {
            push(s, PFrame::GainAllTake { p, food });
            s.stack.push(Frame::RollFeeder);
        }
        Power::TealTuckDraw { max } => push(s, PFrame::TuckSelf { p, slot: me, left: max, min_id: 0, n: 0 }),
        Power::TuckPerCubes { h: ch } => {
            let n = max_other_cubes(s, p, ch);
            push(s, PFrame::TuckSelf { p, slot: me, left: n, min_id: 0, n: 0 });
        }
        Power::TealDiscardTuck { mask } => push(s, PFrame::DiscardTuck { p, slot: me, mask, left: 5, min: 0, n: 0 }),
        Power::TealPlayIfAllActions => s.stack.push(Frame::PlayPick { p, src: PlaySrc::Any }),
        pw => panic!("push_teal on {pw:?}"),
    }
}

// ---------------------------------------------------------------------------
// Pink windows (RULES-CORE §5.6, RULES-EUROPEAN §EU-3.4)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PinkTrigger {
    LayAction,
    FoodAction,
    Play(Habitat),
    Predator,
    /// A player tucked a card for any reason (§EU-3.4).
    Tuck,
}

fn pink_matches(s: &GameState, q: Seat, slot: u8, t: PinkTrigger) -> Option<bool /* auto */> {
    let (h, c) = slot_of(slot);
    let pl = s.player(q);
    let card = pl.slot(h, c).card()?;
    match (power_of(card), t) {
        (Power::PinkLayOnLayAction { nest, another }, PinkTrigger::LayAction) => {
            has_room(pl, nest_bit(nest), if another { slot } else { NOSLOT }).then_some(false)
        }
        (Power::PinkShrike, PinkTrigger::FoodAction) => s.action_rodent.then_some(true),
        (Power::PinkPlayGain { h: ph, .. }, PinkTrigger::Play(th)) => (ph == th).then_some(true),
        (Power::PinkPlayTuck { h: ph }, PinkTrigger::Play(th)) => (ph == th && !pl.hand.is_empty()).then_some(false),
        (Power::PinkPredator, PinkTrigger::Predator) => Some(false),
        // ---- European ----
        (Power::PinkLayOnLayActionNests { nests }, PinkTrigger::LayAction) => has_room(pl, nests, slot).then_some(false),
        (Power::PinkFoodActionEot { .. }, PinkTrigger::FoodAction) => Some(false),
        (Power::PinkTuckDeck, PinkTrigger::Tuck) => deck_nonempty(s).then_some(true),
        (Power::PinkTuckHandDrawEot, PinkTrigger::Tuck) => (!pl.hand.is_empty()).then_some(false),
        _ => None,
    }
}

/// Open pink windows, in turn order starting to the active player's left,
/// for every player other than the active player who `eligible` admits.
/// Pink powers never trigger while round-end powers resolve (§EU-2.1).
fn open_pinks_for(s: &mut GameState, t: PinkTrigger, eligible: impl Fn(Seat) -> bool) {
    if s.round_end {
        return;
    }
    let active = s.active;
    let mut frames: SmallVec<[Frame; 8]> = SmallVec::new();
    for q in s.seats_from(active.next(s.n())).filter(|&q| q != active && eligible(q)).collect::<SmallVec<[Seat; 5]>>() {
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

/// Open pink windows for every opponent of the active player.
pub fn open_pinks(s: &mut GameState, t: PinkTrigger) {
    open_pinks_for(s, t, |_| true);
}

/// `actor` tucked a card for any reason (§EU-3.4). The pink windows open
/// once the power that tucked has finished (`open_tuck_pinks`, called by the
/// engine at the next power boundary). Only European pinks trigger on tucks,
/// so core-only games skip this.
pub fn tucked_by(s: &mut GameState, actor: Seat) {
    if euro(s) && !s.round_end {
        s.pending_tuck |= 1 << actor.0;
    }
}

/// Open the tuck windows: every player but the active player who is not
/// the only one that tucked. One window per pink bird, however many cards
/// were tucked (B:European Goldfinch 20200531).
pub fn open_tuck_pinks(s: &mut GameState) {
    let actors = s.pending_tuck;
    s.pending_tuck = 0;
    open_pinks_for(s, PinkTrigger::Tuck, |q| actors & !(1 << q.0) != 0);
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
        Power::PinkLayOnLayAction { nest, another } => push(
            s,
            PFrame::LayNest { p: q, nests: nest_bit(nest), exclude: if another { slot } else { NOSLOT }, second: false },
        ),
        Power::PinkShrike => s.player_mut(q).slot_mut(h, c).cached[Food::Rodent as usize] += 1,
        Power::PinkPlayGain { food, .. } => gain(s, q, food, 1),
        Power::PinkPlayTuck { .. } => push(s, PFrame::TuckHand { p: q, slot, then: None }),
        Power::PinkPredator => {
            push(s, PFrame::FeederGain { p: q, mask: ANY_FOOD, cache_slot: NOSLOT, decline: false })
        }
        // ---- European ----
        Power::PinkLayOnLayActionNests { nests } => {
            push(s, PFrame::LayNest { p: q, nests, exclude: slot, second: false })
        }
        // Used now; the die is taken at the end of the turn (§EU-3.4).
        Power::PinkFoodActionEot { .. } => s.player_mut(q).eot_pink |= 1 << slot,
        Power::PinkTuckDeck => s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p: q, slot } }),
        Power::PinkTuckHandDrawEot => {
            push(s, PFrame::TuckHand { p: q, slot, then: Some(TuckBenefit::DrawAtEndOfTurn) })
        }
        pw => panic!("start_pink on {pw:?}"),
    }
}

/// Push the end-of-turn effect of the pink power at `slot` of `q` (§EU-3.4).
pub fn push_eot_pink(s: &mut GameState, q: Seat, slot: u8) {
    let (h, c) = slot_of(slot);
    let card = s.player(q).slot(h, c).card().expect("bird");
    match power_of(card) {
        Power::PinkFoodActionEot { mask } => {
            push(s, PFrame::FeederGain { p: q, mask, cache_slot: NOSLOT, decline: false })
        }
        Power::PinkTuckHandDrawEot => s.stack.push(draw_cards(q, 1)),
        pw => panic!("push_eot_pink on {pw:?}"),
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
        PFrame::LayNest { p, nests, exclude, .. } => {
            for (h, c, sl) in s.player(p).birds() {
                let b = bird(CardId(sl.bird));
                if slot_index(h, c) != exclude && sl.eggs < b.egg_limit && nest_ok(b.nest, nests) {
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
                if o != h && s.player(p).spaces_in(o) < ROW_LEN {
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
                if avail(s, p, fd) > 0 {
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
        // ---- European ----
        PFrame::RemoveDie { .. } => {
            for face in FACES {
                if s.feeder[face as usize] > 0 {
                    // The food on a removed die is irrelevant: one id per face.
                    let fd = if face == Face::InvertebrateSeed { Food::Invertebrate } else { Food::from_index(face as usize) };
                    out.push(Step::Die(face, fd));
                }
            }
            if s.feeder_uniform() {
                out.push(Step::Reset);
            }
        }
        PFrame::StealPick { p, mask, .. } => {
            for q in steal_victims(s, p, mask) {
                out.push(Step::Seat(q));
            }
        }
        PFrame::StealFood { q, mask, .. } => {
            for fd in CORE_FOODS {
                if mask >> fd as u8 & 1 == 1 && s.player(q).food[fd as usize] > 0 {
                    out.push(Step::Food(fd));
                }
            }
        }
        PFrame::AllGainPick { .. } => {
            for fd in CORE_FOODS {
                out.push(Step::Food(fd));
            }
        }
        PFrame::CacheOnBirds { p, h, min_c, n, .. } => {
            let pl = s.player(p);
            if pl.food[Food::Seed as usize] > 0 {
                for c in min_c as usize..pl.birds_in(h) {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::TrayPick { habs, .. } => {
            for cd in tray_living(s, habs) {
                out.push(Step::Card(cd));
            }
        }
        PFrame::TuckBehind { p, h, min_c, min_id, n, .. } => {
            let pl = s.player(p);
            if pl.hand.iter().any(|cd| cd.0 >= min_id) {
                for c in min_c as usize..pl.birds_in(h) {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::TuckCardTo { p, min_id, .. } => {
            for cd in s.player(p).hand.iter().filter(|cd| cd.0 >= min_id) {
                out.push(Step::Card(cd));
            }
        }
        PFrame::TuckSelf { p, min_id, n, .. } => {
            for cd in s.player(p).hand.iter().filter(|cd| cd.0 >= min_id) {
                out.push(Step::Card(cd));
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::DrawnPick { .. } => {
            for cd in s.drawn.iter() {
                out.push(Step::Card(cd));
            }
        }
        PFrame::PayForPlay { p, pay, h } => out.extend(pay_options(s, p, pay, h)),
        PFrame::Sideways { .. } => {
            out.push(Step::Yes);
            out.push(Step::No);
        }
        PFrame::BonusChoice { p, opts } => {
            if opts & 0b0010 != 0 {
                out.push(Step::Action(1));
            }
            if opts & 0b0100 != 0 && has_room(s.player(p), 0, NOSLOT) {
                out.push(Step::Action(2));
            }
            if opts & 0b1000 != 0 && any_card_to_draw(s) {
                out.push(Step::Action(3));
            }
        }
        PFrame::TealHabitat { p } => {
            for h in HABITATS {
                if habitat_no_eggs(s.player(p), h) {
                    out.push(Step::Habitat(h));
                }
            }
        }
        PFrame::LayEach { p, h, min_c, n } => {
            let pl = s.player(p);
            for c in min_c as usize..pl.birds_in(h) {
                if room_at(pl, h, c) > 0 {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::DiscardTuck { p, mask, min, n, .. } => {
            // Only while a card is left to tuck for the next discard: paying
            // food for a tuck that cannot happen is strictly dominated.
            if s.deck.len() + s.discard.len() > n as u32 {
                for fd in CORE_FOODS {
                    if fd as u8 >= min && mask >> fd as u8 & 1 == 1 && avail(s, p, fd) > 0 {
                        out.push(Step::Food(fd));
                    }
                }
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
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
    tucked_by(s, p);
}

fn do_steal(s: &mut GameState, p: Seat, q: Seat, f: Food, slot: u8) {
    // Stealing is not "gaining" (§EU-3.3); having food stolen is not a
    // benefit, so the victim has no say (G20221121b).
    s.player_mut(q).food[f as usize] -= 1;
    if slot == NOSLOT {
        s.player_mut(p).food[f as usize] += 1;
    } else {
        let (h, c) = slot_of(slot);
        s.player_mut(p).slot_mut(h, c).cached[f as usize] += 1;
    }
    // The victim gains 1 die of their choice; they may decline it (Q11).
    push(s, PFrame::FeederGain { p: q, mask: ANY_FOOD, cache_slot: NOSLOT, decline: true });
}

pub fn apply(s: &mut GameState, pf: PFrame, step: Step) {
    match (pf, step) {
        (PFrame::FeederGain { p, cache_slot, .. }, Step::Die(face, fd)) => {
            s.feeder[face as usize] -= 1;
            gain(s, p, fd, 1);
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
            gain(s, p, fd, 1);
            if left > 1 {
                push(s, PFrame::GainChoice { p, left: left - 1, mask, min: fd as u8 });
            }
        }
        (PFrame::PickEgg { p, then, .. }, Step::Slot(h, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs -= 1;
            match then {
                EggThen::Wild(n) => push(s, PFrame::GainChoice { p, left: n, mask: ANY_FOOD, min: 0 }),
                EggThen::Draw2 => s.stack.push(draw_cards(p, 2)),
            }
        }
        (PFrame::LayNest { p, nests, second, .. }, Step::Slot(h, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs += 1;
            if second {
                push(s, PFrame::LayNest { p, nests, exclude: slot_index(h, c as usize), second: false });
            }
        }
        (PFrame::TuckHand { p, slot, then }, Step::Card(cd)) => {
            tuck_from_hand(s, p, slot, cd);
            match then {
                None => {}
                Some(TuckBenefit::Draw) => s.stack.push(draw_cards(p, 1)),
                Some(TuckBenefit::LayAny) => push(s, PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false }),
                Some(TuckBenefit::LayThis) => lay_this(s, p, slot),
                Some(TuckBenefit::Gain(mask)) => {
                    if mask.count_ones() == 1 {
                        gain(s, p, Food::from_index(mask.trailing_zeros() as usize), 1);
                    } else {
                        push(s, PFrame::GainChoice { p, left: 1, mask, min: 0 });
                    }
                }
                Some(TuckBenefit::DrawAtEndOfTurn) => s.player_mut(p).eot_pink |= 1 << slot,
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
            spend(s, p, fd);
            push(s, PFrame::TradeGet { p, gave: fd });
        }
        (PFrame::TradeGet { p, .. }, Step::Food(fd)) => gain(s, p, fd, 1),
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
        // ---- European ----
        (PFrame::RemoveDie { p }, Step::Die(face, _)) => {
            s.feeder[face as usize] -= 1;
            gain(s, p, Food::Seed, 1);
            if s.feeder_count() == 0 {
                s.stack.push(Frame::RollFeeder);
            }
        }
        (PFrame::RemoveDie { p }, Step::Reset) => {
            push(s, PFrame::RemoveDie { p });
            s.stack.push(Frame::RollFeeder);
        }
        (PFrame::StealPick { p, mask, slot }, Step::Seat(q)) => {
            let foods: SmallVec<[Food; 5]> =
                CORE_FOODS.iter().copied().filter(|&f| mask >> f as u8 & 1 == 1 && s.player(q).food[f as usize] > 0).collect();
            if foods.len() == 1 {
                do_steal(s, p, q, foods[0], slot);
            } else {
                push(s, PFrame::StealFood { p, q, mask, slot });
            }
        }
        (PFrame::StealFood { p, q, slot, .. }, Step::Food(f)) => do_steal(s, p, q, f, slot),
        (PFrame::AllGainPick { p }, Step::Food(f)) => {
            for q in s.seats_from(p).collect::<SmallVec<[Seat; 5]>>() {
                gain(s, q, f, 1);
            }
        }
        (PFrame::CacheOnBirds { p, h, left, n, .. }, Step::Slot(_, c)) => {
            let pl = s.player_mut(p);
            pl.food[Food::Seed as usize] -= 1;
            pl.slot_mut(h, c as usize).cached[Food::Seed as usize] += 1;
            if left > 1 {
                push(s, PFrame::CacheOnBirds { p, h, min_c: c + 1, left: left - 1, n: n + 1 });
            }
        }
        (PFrame::CacheOnBirds { .. }, Step::Stop) => {}
        (PFrame::TrayPick { p, .. }, Step::Card(cd)) => {
            let k = s.tray.iter().position(|&b| b == cd.0).expect("tray card");
            s.tray[k] = NO_BIRD;
            let pl = s.player_mut(p);
            pl.hand.insert(cd);
            pl.hand_public.insert(cd);
        }
        (PFrame::TuckBehind { p, h, left, min_id, n, draw, .. }, Step::Slot(_, c)) => {
            let slot = slot_index(h, c as usize);
            if left > 1 {
                push(s, PFrame::TuckBehind { p, h, min_c: c + 1, left: left - 1, min_id, n: n + 1, draw });
            } else if draw {
                s.stack.push(draw_cards(p, 1));
            }
            push(s, PFrame::TuckCardTo { p, slot, min_id });
        }
        (PFrame::TuckBehind { p, draw, .. }, Step::Stop) => {
            if draw {
                s.stack.push(draw_cards(p, 1));
            }
        }
        (PFrame::TuckCardTo { p, slot, .. }, Step::Card(cd)) => {
            // Cards go in ascending id across the whole power (they commute).
            if let Some(Frame::Power(PFrame::TuckBehind { min_id, .. })) = s.stack.top_mut() {
                *min_id = cd.0 + 1;
            }
            tuck_from_hand(s, p, slot, cd);
        }
        (PFrame::TuckSelf { p, slot, left, n, .. }, Step::Card(cd)) => {
            if left > 1 {
                push(s, PFrame::TuckSelf { p, slot, left: left - 1, min_id: cd.0 + 1, n: n + 1 });
            } else {
                s.stack.push(draw_cards(p, n + 1));
            }
            tuck_from_hand(s, p, slot, cd);
        }
        (PFrame::TuckSelf { p, n, .. }, Step::Stop) => s.stack.push(draw_cards(p, n)),
        (PFrame::DrawnPick { p, slot, tuck }, Step::Card(cd)) => {
            let rest = s.drawn.minus(&CardSet::from_one(cd));
            let public = s.held_public;
            s.drawn = CardSet::EMPTY;
            s.held_public = s.held_public.minus(&rest).minus(&CardSet::from_one(cd));
            if tuck {
                // Audouin's Gull: tuck the chosen card, keep the rest.
                let (h, c) = slot_of(slot);
                s.player_mut(p).slot_mut(h, c).tucked += 1;
                s.tucked.insert(cd);
                if public.contains(cd) {
                    s.tucked_public.insert(cd);
                } else {
                    s.player_mut(p).seen.insert(cd);
                }
                for k in rest.iter() {
                    s.player_mut(p).hand.insert(k);
                    if public.contains(k) {
                        s.player_mut(p).hand_public.insert(k);
                    }
                }
                tucked_by(s, p);
            } else {
                // Red Knot: keep the chosen card, discard the rest (public).
                s.player_mut(p).hand.insert(cd);
                if public.contains(cd) {
                    s.player_mut(p).hand_public.insert(cd);
                }
                s.discard = s.discard.union(&rest);
            }
        }
        (PFrame::PayForPlay { p, h, .. }, st) => {
            match st {
                Step::Food(f) => spend(s, p, f),
                Step::Card(cd) => {
                    let pl = s.player_mut(p);
                    pl.hand.remove(cd);
                    pl.hand_public.remove(cd);
                    s.discard.insert(cd);
                }
                Step::Slot(bh, bc) => s.player_mut(p).slot_mut(bh, bc as usize).eggs -= 1,
                _ => panic!("bad payment {st:?}"),
            }
            s.stack.push(Frame::PlayPick { p, src: PlaySrc::Extra(h) });
        }
        (PFrame::Sideways { p, h, c }, Step::Yes) => s.player_mut(p).slot_mut(h, c as usize).wide = true,
        (PFrame::Sideways { .. }, Step::No) => {}
        (PFrame::BonusChoice { p, .. }, Step::Action(a)) => match a {
            1 => push(s, PFrame::FeederGain { p, mask: ANY_FOOD, cache_slot: NOSLOT, decline: false }),
            2 => push(s, PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false }),
            _ => s.stack.push(draw_cards(p, 1)),
        },
        (PFrame::TealHabitat { p }, Step::Habitat(h)) => push(s, PFrame::LayEach { p, h, min_c: 0, n: 0 }),
        (PFrame::LayEach { p, h, n, .. }, Step::Slot(_, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs += 1;
            push(s, PFrame::LayEach { p, h, min_c: c + 1, n: n + 1 });
        }
        (PFrame::LayEach { .. }, Step::Stop) => {}
        (PFrame::DiscardTuck { p, slot, mask, left, n, .. }, Step::Food(f)) => {
            spend(s, p, f);
            if left > 1 {
                push(s, PFrame::DiscardTuck { p, slot, mask, left: left - 1, min: f as u8, n: n + 1 });
            } else {
                discard_tuck_finish(s, p, slot, n + 1);
            }
        }
        (PFrame::DiscardTuck { p, slot, n, .. }, Step::Stop) => discard_tuck_finish(s, p, slot, n),
        (pf, st) => panic!("step {st:?} does not apply to {pf:?}"),
    }
}

fn discard_tuck_finish(s: &mut GameState, p: Seat, slot: u8, n: u8) {
    for _ in 0..n {
        s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot } });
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
    if gained > 0 {
        note_gained(s, p, food);
    }
    if s.feeder_count() == 0 {
        s.stack.push(Frame::RollFeeder); // refill, but the power is over (Q7)
    }
}

// ---------------------------------------------------------------------------
// Automatic frames and skipping empty decisions
// ---------------------------------------------------------------------------

fn pink_spent(s: &GameState, q: Seat, slot: u8) -> bool {
    s.player(q).pink_spent >> slot & 1 == 1
}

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
            if !pink_spent(s, q, slot) {
                start_pink(s, q, slot);
            }
            true
        }
        // Re-check a pink when its turn comes: an earlier pink of the same
        // player may have used up what it needed, or the bird may have fired
        // from another window opened meanwhile (tuck windows, §EU-3.4). Not
        // offering it keeps it unspent (Q5).
        PFrame::OfferPink { q, slot, trig } if pink_spent(s, q, slot) || pink_matches(s, q, slot, trig).is_none() => {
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
                match pf {
                    PFrame::PoolPick { owner, k } => pool_pick_next(s, owner, k),
                    PFrame::PoolDraw { p, .. } => pool_next(s, p, 0, 0),
                    // Ran out of cards or food part-way: finish with what was done.
                    PFrame::TuckBehind { p, n, draw: true, .. } if n > 0 => s.stack.push(draw_cards(p, 1)),
                    PFrame::TuckSelf { p, n, .. } if n > 0 => s.stack.push(draw_cards(p, n)),
                    PFrame::DiscardTuck { p, slot, n, .. } => discard_tuck_finish(s, p, slot, n),
                    _ => {}
                }
                true
            } else {
                false
            }
        }
    }
}

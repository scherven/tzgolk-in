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
//!   on your own bird, other white powers) is applied without asking. Eggs
//!   become declinable egg by egg while an egg can hurt (`egg_can_hurt`,
//!   [DECISION] E17).
//! - A decision frame with no legal step is skipped (`settle`), e.g. "lay an egg
//!   on a bowl bird" when you have no bowl bird with room.

use crate::cardset::CardSet;
use crate::data::powers::{
    americas_power, asia_power, core_power, promo_power, european_power, nest_bit, oceania_power, BonusThen, HumKind, NeighborThen, OtherKind,
    PerDiscard, PlayPayment, Power, Side, TuckBenefit, ANY_FOOD,
};
use crate::data::{bird, Goal, Nest, PowerColor, Set, N_BIRDS};
use crate::frame::*;
use crate::ids::*;
use crate::state::*;
use smallvec::SmallVec;
use std::sync::OnceLock;

pub const NOSLOT: u8 = u8::MAX;

#[path = "power_oceania.rs"]
mod oceania;
pub use oceania::{adjacent, neighbor, push_yellow, push_yellow_power, yellow_power_usable, yellow_usable};
use oceania::*;

#[path = "power_asia.rs"]
mod asia;
pub use asia::{hunt_pass, over_ok, roll_distribution, roll_result, roll_sample, white_targets};
use asia::*;

#[path = "power_americas.rs"]
mod americas;
pub use americas::push_brown_cube;
use americas::*;

#[path = "power_promos.rs"]
pub mod promos;
pub use promos::{discard_top, XFrame};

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
                    Set::Oceania => oceania_power(b.name)
                        .unwrap_or_else(|| panic!("oceania bird {} has no encoding", b.name)),
                    Set::Asia => asia_power(b.name).unwrap_or_else(|| panic!("asia bird {} has no encoding", b.name)),
                    Set::Americas => americas_power(b.name)
                        .unwrap_or_else(|| panic!("americas bird {} has no encoding", b.name)),
                    _ => promo_power(b.name).unwrap_or_else(|| panic!("promo bird {} has no encoding", b.name)),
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
    /// Gain 1 of this food from the supply (Graceful Prinia, RULES-ASIA §AS-5.1).
    Gain(Food),
}

/// What happens to a die gained by `PFrame::FeederGain`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GainMode {
    /// Into the supply.
    Normal,
    /// Into the supply; then the player may cache it on `slot` (RULES-CORE §5.14).
    MayCache,
    /// Gained and cached on `slot` ("gain ... and cache it").
    Cache,
    /// Cached on `slot` straight from the feeder ("cache ... from the
    /// birdfeeder"; not "gained", §EU-3.3).
    CacheNoGain,
    /// Into the supply; then the player may give it to another player to lay
    /// up to 3 eggs on `slot` (Black-Shouldered Kite, RULES-OCEANIA §OC-7.5).
    Give,
    /// Cached on `slot` from the feeder (not gained); then every player gains
    /// 1 of that food from the supply (Savanna Hawk, RULES-AMERICAS §AM-6.4).
    CacheShare,
}

/// What a "gain all [food]" from a freshly reset feeder does next (§OC-7).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AllMode {
    /// The player may cache any of it on `slot` (predator).
    MayCache,
    /// The player may convert any of it into tucks from the deck (Black Noddy).
    Tuck,
    /// Keep half (rounded up), give the rest to the other players (Emu).
    Share,
}

/// What a `DrawnChoose` choice does with `GameState::drawn` (§OC-7.2, §OC-7.4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DrawnMode {
    /// Keep 1, give the other to another player (Pink-Eared Duck).
    KeepGive,
    /// Keep 1 that can live in `h` (hand or tucked); discard the rest (Grey Teal).
    Living(Habitat),
    /// Keep 1 (hand or tucked); discard the other (Australian Ibis).
    Any,
}

/// Which tray card a `TrayTuck` may take.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TrayKind {
    /// The smallest wingspan (a star wingspan may count as smallest).
    Smallest,
    /// Wingspan below this (star counts); a predator power.
    Below(u16),
    /// Any card.
    Any,
    /// A bird whose food cost shows a food in the mask (Green Bee-Eater, §AS-5.4).
    CostHas(u8),
}

/// Where a `LayWhere` egg may go.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum EggCond {
    /// A bird orthogonally adjacent to `slot` (RULES-OCEANIA §OC-1.8).
    Adjacent(u8),
    /// A bird with wingspan below this (star counts).
    Below(u16),
    /// Another bird in the column of `slot` (Common Iora, RULES-ASIA §AS-5.3).
    Column(u8),
    /// Another bird than `exclude` with a nest (in `nests`, 0: any) and
    /// wingspan below `below` (0: any), up to `over` over its egg limit
    /// (Asian Koel, Violet Cuckoo, §AS-3.5).
    Over { nests: u8, below: u16, over: u8, exclude: u8 },
    /// A bird with no egg (American Golden-Plover, RULES-AMERICAS §AM-6.5).
    NoEggs,
    /// Another bird in the row of `slot` (Shiny Cowbird, §AM-6.10).
    RowOther(u8),
    /// Any bird (Red-Breasted Meadowlark).
    Any,
}

/// When a `LayNest` egg may be declined.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Decline {
    /// Never: an offer just asked for this one egg (brown / pink "no").
    Never,
    /// When an egg can hurt (`egg_can_hurt`, [DECISION] E17); otherwise the
    /// egg is a self-only benefit, applied without asking (Q11).
    IfHurt,
    /// Always: the card or a ruling grants the choice (Brolga, Noisy Miner,
    /// [DECISION] O22).
    Always,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FirstKind {
    /// Hummingbirds: every player gains 1 die.
    EachGains,
    /// Hermit Thrush: the tied players gain 1 die.
    FewestGain,
    /// Every player may take a hummingbird action of this kind (Americas,
    /// RULES-AMERICAS §AM-6.1).
    Hum(HumKind),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PFrame {
    /// Decision: take a die whose food is in `mask` (dual face: inv or seed), or
    /// reset when uniform. Stop only when no die qualifies ("if available").
    /// `decline`: this seat may decline its die even when one qualifies
    /// (recipients of all-player and fewest-player powers, Q11/Q12).
    /// `mode` says what happens to the gained food (`slot`: the power's bird);
    /// `pred`: a predator power, so a gain is a success (RULES-OCEANIA §OC-7.5).
    FeederGain { p: Seat, mask: u8, slot: u8, mode: GainMode, decline: bool, pred: bool },
    /// Decision: cache the food just gained on `slot` (Yes) or keep it (No).
    CacheChoice { p: Seat, slot: u8, food: Food },
    /// Decision: gain `left` food from the supply, types in `mask`, non-decreasing.
    GainChoice { p: Seat, left: u8, mask: u8, min: u8 },
    /// Decision: discard an egg from one of your birds (not `exclude`), then `then`.
    PickEgg { p: Seat, exclude: u8, then: EggThen },
    /// Decision: lay 1 egg on one of your birds whose nest is in `nests`
    /// (bit = `Nest`; 0 = any bird; star nests always match), not `exclude`;
    /// `second`: then you may lay one more on a different bird. `decline`:
    /// when the egg may be declined (Stop).
    LayNest { p: Seat, nests: u8, exclude: u8, second: bool, decline: Decline },
    /// Decision: tuck a card from hand behind `slot`, then the benefit.
    /// `depth`: the copy depth the power was activated at (a copied Nanday
    /// Parakeet's copy may not copy a copy power, O17/M26).
    TuckHand { p: Seat, slot: u8, then: Option<TuckBenefit>, depth: u8 },
    /// Decision: move the bird at (h, c) to another habitat.
    MoveBird { p: Seat, h: Habitat, c: u8 },
    /// Decision: which bird in `h` to repeat.
    RepeatPick { p: Seat, h: Habitat, c: u8, predator: bool },
    TradeGive { p: Seat, h: Habitat },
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
    /// affect opponents (Q11): Oystercatcher; Masked Lapwing's reset; Red
    /// Wattlebird's [nectar] and Welcome Swallow / Australasian Pipit's tucks
    /// when they would open another player's pink ([DECISION] O28).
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

    // ---- Oceania (RULES-OCEANIA §OC-7) --------------------------------------
    /// Decision: the other player for a "choose 1 other player" power.
    ChooseOther { p: Seat, slot: u8, kind: OtherKind },
    /// Decision: gain `gain` (Food(gain)) or discard `give` to gain `get`.
    GainOrTrade { p: Seat, gain: Food, give: Food, get: Food },
    /// Decision: discard a food in `mask` (types non-decreasing from `min`, at
    /// most `left` more), or Stop (once `n >= 1`, or at once if `zero_ok`);
    /// then `per` for each discarded food.
    DiscardEach { p: Seat, slot: u8, mask: u8, left: u8, min: u8, n: u8, per: PerDiscard, zero_ok: bool },
    /// Decision: reset the feeder first (if uniform), or take every die
    /// showing `food` now (Emu, RULES-CORE §5.18 / Q7).
    ShareAsk { p: Seat, food: Food },
    /// Auto: take every die showing `food`, then `mode`.
    GainAllX { p: Seat, slot: u8, food: Food, mode: AllMode, pred: bool },
    /// Decision: the next player (seat >= `min`) to receive 1 `food` of the
    /// ones being shared (Emu).
    ShareGive { p: Seat, food: Food, left: u8, min: u8 },
    /// Decision: convert one more gained `food` into a tuck from the deck
    /// (at most `left` more), or Stop (Black Noddy).
    ConvertTuck { p: Seat, slot: u8, food: Food, left: u8, n: u8 },
    /// Decision: cache one more of the `left` just-gained `food` on `slot`, or Stop.
    CacheSome { p: Seat, slot: u8, food: Food, left: u8 },
    /// Decision: take a die giving a food type not yet gained (`got`), or Stop
    /// (Masked Lapwing).
    LapwingPick { p: Seat, got: u8 },
    /// Decision: a card of `GameState::drawn` (see `DrawnMode`).
    DrawnChoose { p: Seat, slot: u8, mode: DrawnMode },
    /// Decision: put the one card left in `drawn` into the hand (Yes) or
    /// tuck it behind `slot` (No). Frames never name a hidden card, so that
    /// determinization stays consistent.
    HandOrTuck { p: Seat, slot: u8 },
    /// Decision: the player who receives the one card left in `drawn`.
    GiveCard { p: Seat },
    /// Decision: reset (Reset) or refill (Deck) the tray first, or neither (Stop).
    TrayPrep { p: Seat },
    /// Decision: take a tray card with a nest in `nests`.
    TrayNestPick { p: Seat, nests: u8 },
    /// Decision: tuck a tray card (see `TrayKind`) behind `slot`.
    TrayTuck { p: Seat, slot: u8, kind: TrayKind },
    /// Decision: a `nest` bird whose eggs to discard for tucks, or Stop
    /// (Blyth's Hornbill).
    EggsForTucksPick { p: Seat, slot: u8, nests: u8 },
    /// Decision: tuck a hand card (id >= `min_id`) behind `slot`, or Stop once
    /// `n >= 1`; then gain 1 [seed] if `n >= 1` (Maned Duck).
    TuckSelfSeed { p: Seat, slot: u8, left: u8, min_id: u16, n: u8 },
    /// Auto: a predator succeeded if `slot` now holds more cached `food` than `before`.
    PredCheck { p: Seat, slot: u8, food: Food, before: u8 },
    /// Decision: discard 1 egg from a bird in `h` for 1 food of `mask`, or Stop.
    EggForWildOpt { p: Seat, h: Habitat, mask: u8 },
    /// Decision: lay 1 egg on a bird meeting `cond`.
    LayWhere { p: Seat, cond: EggCond },
    /// Decision: a bird in the `left`/right neighbour's forest whose brown
    /// power to copy, as if printed on the bird at (h, c) (`depth`: copies
    /// deep, loop guard).
    CopyPick { p: Seat, h: Habitat, c: u8, left: bool, row: Habitat, depth: u8 },
    /// Decision: give `food` (just gained) to another player, or Stop to keep
    /// it; giving lays up to 3 eggs on `slot` (Black-Shouldered Kite).
    GiveFood { p: Seat, slot: u8, food: Food },
    /// Decision: the player who receives 1 [nectar] (Red-Winged Parrot).
    GiveNectarTo { p: Seat, slot: u8 },
    /// Decision: lay 2 eggs on `slot` (Action(2)) or gain 2 dice (Action(1)).
    ParrotChoice { p: Seat, slot: u8 },
    /// Decision: a bonus card to discard, or Stop (North Island Brown Kiwi).
    BonusDiscard1 { p: Seat },
    /// Decision: keep a bonus card held aside (id >= `min`, `left` more); the
    /// rest are discarded after the last keep.
    BonusKeepN { p: Seat, left: u8, min: u8 },
    /// Decision: discard a bonus card from hand (id >= `min`, `left` more).
    BonusDiscardN { p: Seat, left: u8, min: u8 },
    /// Decision: keep a card of the bonus discard pile (Wrybill).
    BonusFromDiscard { p: Seat },
    /// Decision: discard an egg from a [forest] bird (slot >= `min_slot`),
    /// `left` to go; then play a bird in [grassland] (Magpie-Lark).
    ForestEggs { p: Seat, left: u8, min_slot: u8 },
    /// Decision: cache a food in `mask` (types non-decreasing from `min`) from
    /// the supply on `slot`, `left` more at most, or Stop.
    CacheFromSupply { p: Seat, slot: u8, mask: u8, left: u8, min: u8 },

    // ---- partial benefits (RULES-CORE §5.3) -------------------------------
    /// Decision, only when an egg can hurt ([DECISION] E17): lay 1 more egg
    /// on `slot` (`left` more at most), or Stop (at once if `zero_ok`, else
    /// once `n >= 1`).
    LaySome { p: Seat, slot: u8, left: u8, n: u8, zero_ok: bool },
    /// Decision, only when an egg can hurt (E17): lay 1 egg on one of the
    /// birds in `slots` (bit = slot index; picked in ascending order, they
    /// commute), or Stop (at once if `zero_ok`, else once `n >= 1`).
    LayPick { p: Seat, slots: u16, n: u8, zero_ok: bool },
    /// Decision ([DECISION] E4): the [seed] just spent came from the supply
    /// (No) or from a spendable cache (Yes: the supply token comes back and
    /// a cached [seed] goes instead). Only asked when the choice can matter.
    SeedSource { p: Seat },

    // ---- Asia (RULES-ASIA §AS-3, §AS-5) --------------------------------------
    /// Decision: choose the `k` dice to roll for "roll any die" (§AS-3.1): a
    /// feeder die (faces non-decreasing from `min`; `picked` so far), or Stop
    /// (the rest come from outside the feeder); No declines (`decline`, before
    /// the first pick). Then `n` dice are rolled for `use_` / `mask`.
    DicePick { p: Seat, slot: u8, k: u8, picked: u8, min: u8, n: u8, mask: u8, use_: RollUse, decline: bool },
    /// Decision: roll again (Yes) or stop and keep the `k` foods in `got` (No)
    /// (push your luck, §AS-3.2).
    LuckMore { p: Seat, slot: u8, n: u8, mask: u8, k: u8, got: u16 },
    /// Auto: check the cards drawn by Eurasian Eagle-Owl's power (§AS-3.3).
    OwlCheck { p: Seat, slot: u8 },
    /// Decision: draw another card (Yes) or stop and tuck them (No).
    OwlMore { p: Seat, slot: u8 },
    /// Decision: deal the cards of `drawn` (Mandarin Duck family): stage 0
    /// keep one, 1 tuck one behind `slot`, 2 choose a player, 3 give them one
    /// (`to`); the rest are discarded.
    DrawnDeal { p: Seat, slot: u8, stage: u8, give: bool, to: Seat },
    /// Decision: tuck a card of `drawn` (id >= `min_id`) behind `slot`, `left`
    /// more; the rest go to the hand (Smew).
    DrawnTuckN { p: Seat, slot: u8, left: u8, min_id: u16 },
    /// Decision: discard a resource for a bonus draw (Crested Ibis family):
    /// key < 6 food, < 21 an egg on slot key-6, else card key-21; keys
    /// non-decreasing from `min_key`; Stop before the first declines.
    ResourcePay { p: Seat, left: u8, min_key: u16 },
    /// Decision: the neighbour whose WHEN PLAYED power the bird at (h, c)
    /// copies, or Stop (Rose-Ringed Parakeet, §AS-3.9).
    CopyWhiteSeat { p: Seat, h: Habitat, c: u8 },
    /// Decision: the bird of `q` whose WHEN PLAYED power to copy.
    CopyWhitePick { p: Seat, h: Habitat, c: u8, q: Seat },
    /// Decision: the bonus card of `q` that `p` copies (`k`: which copy, §AS-3.8).
    BonusCopy { p: Seat, q: Seat, k: u8 },
    /// Decision: the bonus card to score now (§AS-3.7).
    ScoreBonus { p: Seat, slot: u8, swap: bool },
    /// Decision: the nest type (Action(t)) of Common Tailorbird's group.
    TailorNest { p: Seat },
    /// Decision: the group of nest type `nest` (named by its first slot).
    TailorGroup { p: Seat, nest: u8 },
    /// Decision: discard a tray card (id >= `min_id`), or Stop once `n >= 1`;
    /// then refill the tray and lay 1 egg on `slot` if `hit` (Black Drongo).
    TrayDiscard { p: Seat, slot: u8, predator: bool, min_id: u16, n: u8, hit: bool },
    /// Decision: cache a food from the supply here, or tuck a hand card here (Rook).
    RookPick { p: Seat, slot: u8 },
    /// Decision: gain 1 [seed] (Food) or tuck 1 from the deck (Deck) (Munia).
    MuniaPick { p: Seat, slot: u8 },
    /// Decision: the food to cache from the supply (Large-Billed Crow).
    CrowCache { p: Seat, slot: u8 },
    /// Decision: tuck a hand card behind `slot`, or Stop.
    MayTuck { p: Seat, slot: u8 },
    /// Decision: the hand card to discard for an egg on `slot` (Little Ringed Plover).
    CardForLay { p: Seat, slot: u8 },
    /// Decision: the player to give a hand card to (Satyr Tragopan, Red Avadavat).
    GiveSeat { p: Seat, slot: u8, lay: bool },
    /// Decision: the hand card given to `q`; then 2 eggs on `slot` or 2 cards.
    GiveHandCard { p: Seat, q: Seat, slot: u8, lay: bool },
    /// Decision: discard 1 egg to draw 1 from the deck, or Stop (Sarus Crane).
    EggForCard { p: Seat },
    /// Decision: discard 1 `food` from the supply to lay 1 egg, or Stop (Zebra Dove).
    DiscardForEgg { p: Seat, food: Food },
    /// Decision: cache 1 `food` from the supply on a bird in `h` (Yes) or not.
    CacheOpt { p: Seat, h: Habitat, food: Food },
    /// Decision: a bird in `h` to tuck a hand card under, or Stop; then
    /// `CacheOpt` (Great Hornbill).
    HornbillTuck { p: Seat, h: Habitat, food: Food },
    /// Decision: discard a hand card to gain 1 `food`, or Stop (Sri Lanka Frogmouth).
    CardForFood { p: Seat, food: Food },
    /// Decision: gain a food in `mask` (>= `min`) and cache it on `slot`
    /// (`cache_left` more), or Stop; then gain the rest of `left` (Eurasian Treecreeper).
    CacheGain { p: Seat, slot: u8, left: u8, cache_left: u8, min: u8, mask: u8 },
    /// Decision: cache a food (>= `min`) from the supply on one more of the
    /// birds in `slots`, or Stop once `n >= 1` (House Crow).
    CacheSpread { p: Seat, slots: u16, min: u8, n: u8 },
    /// Decision: the next predator whose brown power to activate, or Stop
    /// (Oriental Bay-Owl; `done` by slot).
    BayOwlPick { p: Seat, slot: u8, done: u16 },
    /// Decision: move 1 cached [fish] from `slot` to the supply (Yes) or not.
    MoveFish { p: Seat, slot: u8 },
    /// Decision: tuck a hand card (id >= `min_id`) behind `slot`, `left` more,
    /// or Stop once `n >= need`; then `then` if `n >= 1`.
    TuckUpTo { p: Seat, slot: u8, left: u8, min_id: u16, n: u8, need: u8, then: Option<TuckBenefit> },
    /// Decision: the habitat of the `left`/right neighbour's mat the bird at
    /// (h, c) moves to (Spotted Dove, Blue Rock-Thrush, §AS-3.6).
    NeighborHabitat { p: Seat, h: Habitat, c: u8, left: bool },

    // ---- Americas (RULES-AMERICAS §AM-6) --------------------------------------
    /// Decision: the habitat the bird at (h, c) moves to with the action
    /// cube (Great Kiskadee family, §AM-6.6).
    CubeMove { p: Seat, h: Habitat, c: u8 },
    /// Decision: the next bird in `h` whose brown power to activate, or Stop
    /// (Toco Toucan; `done` by slot).
    RowPick { p: Seat, h: Habitat, done: u16 },
    /// Decision: the other player whose `row` (3: any habitat) the bird at
    /// (h, c) copies a brown power from (Blue-Black Grassquit).
    CopySeat { p: Seat, h: Habitat, c: u8, row: u8, depth: u8 },
    /// Decision: the bird of `q` (in `row`, 3: any) whose brown power the
    /// bird at (h, c) copies.
    CopyAt { p: Seat, h: Habitat, c: u8, q: Seat, row: u8, depth: u8 },
    /// Auto: cache every die showing a food of `mask` on `slot`, after a reset.
    CacheAllTake { p: Seat, slot: u8, mask: u8 },
    /// Decision: reset the feeder first (Yes) or not (No) (Great Potoo).
    PotooAsk { p: Seat },
    /// Auto: Red-Legged Seriema's take, after its reset.
    SeriemaTake { p: Seat, slot: u8 },
    /// Decision: a card with [invertebrate] in its cost to discard, from the
    /// tray or the hand (Limpkin).
    LimpkinPick { p: Seat, slot: u8 },
    /// Decision: a hand bird with wingspan below `below` to tuck behind `slot`.
    TuckSmall { p: Seat, slot: u8, below: u16 },
    /// Decision: tuck 1 from the deck (Deck) or start tucking from hand (Card).
    GrackleStart { p: Seat, slot: u8 },
    /// Decision: reset the tray first (Yes) or not (No) (Scarlet Ibis).
    IbisPrep { p: Seat, slot: u8 },
    /// Decision: tuck a hand card (Card) or discard a tucked card to draw 3
    /// (Yes) (Southern Screamer).
    ScreamerPick { p: Seat, slot: u8 },
    /// Decision: the bird whose cached food to discard (Rufous-Collared Sparrow).
    CachedPick { p: Seat, slot: u8 },
    /// Decision: which cached food of the bird at `from` to discard.
    CachedFood { p: Seat, slot: u8, from: u8 },
    /// Decision: move eggs onto this bird (Yes) or off it (No) (Firewood-Gatherer).
    FirewoodDir { p: Seat, slot: u8 },
    /// Decision: the next bird (slot >= `min_slot`) an egg comes from
    /// (`into`) or goes to, `left` more, or Stop once `n >= 1`.
    FirewoodMove { p: Seat, slot: u8, into: bool, left: u8, min_slot: u8, n: u8 },
    /// Decision: discard 1 more [seed] for 1 egg here (Yes) or not (Variable Seedeater).
    PayForEgg { p: Seat, slot: u8 },
    /// Decision: an egg to discard (Slot) for cards; `stage` 1: the optional
    /// second egg (Stop) (Sungrebe).
    EggDraw { p: Seat, stage: u8 },
    /// Decision: discard a hand card (id >= `min_id`), `left` more, or Stop
    /// once `n >= 1`; then draw `n` (Inca Tern).
    CardsForCards { p: Seat, left: u8, min_id: u16, n: u8 },
    /// Decision: the tray card with the largest wingspan (Snowy Albatross).
    TrayLargest { p: Seat },
    /// Decision: a tray card to take in a trade, or Stop (Wattled Jacana).
    JacanaTake { p: Seat },
    /// Decision: the hand card put into tray slot `k` for it.
    JacanaGive { p: Seat, k: u8, took: u16 },
    /// Decision: the food type (Great Curassow, Oilbird: `all` without it).
    FoodPick { p: Seat, oilbird: bool },
    /// Decision: the player to give 1 `food` to, for 2 (Tropical Royal Flycatcher).
    GiveForTwo { p: Seat, food: Food },
    /// Decision: tuck a card of `drawn` (id >= `min_id`) behind `slot`, or
    /// Stop; the rest go to the hand (Amazonian Parrotlet, Rockhopper family).
    DrawnTuckSome { p: Seat, slot: u8, min_id: u16 },
    /// Decision: keep a card of `drawn` (id >= `min_id`), `left` more; the
    /// rest are discarded, or one may first be tucked behind `slot` (the
    /// owner's Sunbittern; then the next player after `p` draws, up to `owner`).
    DrawnKeepN { p: Seat, owner: Seat, slot: u8, left: u8, min_id: u16 },
    /// Decision: tuck 1 of the cards left in `drawn` behind `slot`, or Stop
    /// (Sunbittern); the rest are discarded.
    DrawnTuckOpt { p: Seat, slot: u8 },
    /// Decision: `q` keeps 1 of their 2 drawn cards; the other goes to
    /// `owner` (`GameState::gift`) (Yellow Warbler).
    WarblerKeep { q: Seat, owner: Seat },
    /// Auto: `p` draws 2 from the deck for its Yellow Warbler.
    WarblerCollect { p: Seat },
    /// Decision: `p` keeps a card of `drawn` and `gift` (id >= `min_id`),
    /// `left` more; the rest are discarded.
    WarblerFinal { p: Seat, left: u8, min_id: u16 },
    /// Auto: check the hummingbirds Bat Falcon looked at.
    BatCheck { p: Seat, slot: u8 },
    /// Decision: seat `owner + k` keeps a bonus card from the revealed draw
    /// (Titicaca Grebe); the owner keeps the last.
    BonusDraft { owner: Seat, k: u8 },
    /// Decision: lay 1 egg here (Yes) or draw 1 from the deck (No), `left`
    /// more (Southern Lapwing).
    EggOrCard { p: Seat, slot: u8, left: u8 },
    /// Decision: an adjacent bird (slot >= `min_slot`) to tuck a hand card
    /// behind, or Stop once `n >= 1`; then draw `n` (White-Throated Magpie-Jay).
    AdjTuck { p: Seat, slot: u8, min_slot: u8, min_id: u16, n: u8 },

    // ---- promo packs (RULES-PROMOS §PR-6) -------------------------------------
    /// A promo power's frame: see `promos::XFrame`.
    Promo(promos::XFrame),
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
            | PFrame::TradeGive { p, .. }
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
            | PFrame::DiscardTuck { p, .. }
            | PFrame::ChooseOther { p, .. }
            | PFrame::GainOrTrade { p, .. }
            | PFrame::DiscardEach { p, .. }
            | PFrame::ShareAsk { p, .. }
            | PFrame::ShareGive { p, .. }
            | PFrame::ConvertTuck { p, .. }
            | PFrame::CacheSome { p, .. }
            | PFrame::LapwingPick { p, .. }
            | PFrame::DrawnChoose { p, .. }
            | PFrame::HandOrTuck { p, .. }
            | PFrame::GiveCard { p, .. }
            | PFrame::TrayPrep { p }
            | PFrame::TrayNestPick { p, .. }
            | PFrame::TrayTuck { p, .. }
            | PFrame::EggsForTucksPick { p, .. }
            | PFrame::TuckSelfSeed { p, .. }
            | PFrame::EggForWildOpt { p, .. }
            | PFrame::LayWhere { p, .. }
            | PFrame::CopyPick { p, .. }
            | PFrame::GiveFood { p, .. }
            | PFrame::GiveNectarTo { p, .. }
            | PFrame::ParrotChoice { p, .. }
            | PFrame::BonusDiscard1 { p }
            | PFrame::BonusKeepN { p, .. }
            | PFrame::BonusDiscardN { p, .. }
            | PFrame::BonusFromDiscard { p }
            | PFrame::ForestEggs { p, .. }
            | PFrame::CacheFromSupply { p, .. }
            | PFrame::LaySome { p, .. }
            | PFrame::LayPick { p, .. }
            | PFrame::SeedSource { p }
            | PFrame::DicePick { p, .. }
            | PFrame::LuckMore { p, .. }
            | PFrame::OwlMore { p, .. }
            | PFrame::DrawnDeal { p, .. }
            | PFrame::DrawnTuckN { p, .. }
            | PFrame::ResourcePay { p, .. }
            | PFrame::CopyWhiteSeat { p, .. }
            | PFrame::CopyWhitePick { p, .. }
            | PFrame::BonusCopy { p, .. }
            | PFrame::ScoreBonus { p, .. }
            | PFrame::TailorNest { p }
            | PFrame::TailorGroup { p, .. }
            | PFrame::TrayDiscard { p, .. }
            | PFrame::RookPick { p, .. }
            | PFrame::MuniaPick { p, .. }
            | PFrame::CrowCache { p, .. }
            | PFrame::MayTuck { p, .. }
            | PFrame::CardForLay { p, .. }
            | PFrame::GiveSeat { p, .. }
            | PFrame::GiveHandCard { p, .. }
            | PFrame::EggForCard { p }
            | PFrame::DiscardForEgg { p, .. }
            | PFrame::CacheOpt { p, .. }
            | PFrame::HornbillTuck { p, .. }
            | PFrame::CardForFood { p, .. }
            | PFrame::CacheGain { p, .. }
            | PFrame::CacheSpread { p, .. }
            | PFrame::BayOwlPick { p, .. }
            | PFrame::MoveFish { p, .. }
            | PFrame::TuckUpTo { p, .. }
            | PFrame::NeighborHabitat { p, .. }
            | PFrame::CubeMove { p, .. }
            | PFrame::RowPick { p, .. }
            | PFrame::CopySeat { p, .. }
            | PFrame::CopyAt { p, .. }
            | PFrame::PotooAsk { p }
            | PFrame::LimpkinPick { p, .. }
            | PFrame::TuckSmall { p, .. }
            | PFrame::GrackleStart { p, .. }
            | PFrame::IbisPrep { p, .. }
            | PFrame::ScreamerPick { p, .. }
            | PFrame::CachedPick { p, .. }
            | PFrame::CachedFood { p, .. }
            | PFrame::FirewoodDir { p, .. }
            | PFrame::FirewoodMove { p, .. }
            | PFrame::PayForEgg { p, .. }
            | PFrame::EggDraw { p, .. }
            | PFrame::CardsForCards { p, .. }
            | PFrame::TrayLargest { p }
            | PFrame::JacanaTake { p }
            | PFrame::JacanaGive { p, .. }
            | PFrame::FoodPick { p, .. }
            | PFrame::GiveForTwo { p, .. }
            | PFrame::DrawnTuckSome { p, .. }
            | PFrame::DrawnKeepN { p, .. }
            | PFrame::DrawnTuckOpt { p, .. }
            | PFrame::EggOrCard { p, .. }
            | PFrame::AdjTuck { p, .. }
            | PFrame::WarblerFinal { p, .. } => p,
            PFrame::WarblerKeep { q, .. } => q,
            PFrame::Promo(x) => return x.mover(),
            PFrame::BonusDraft { .. } => return None,
            // The picker depends on the player count: use `power::mover`.
            PFrame::PoolPick { .. } => return None,
            PFrame::OfferPink { q, .. } => q,
            PFrame::GainAllTake { .. }
            | PFrame::PinkAuto { .. }
            | PFrame::GainAllX { .. }
            | PFrame::PredCheck { .. }
            | PFrame::OwlCheck { .. }
            | PFrame::CacheAllTake { .. }
            | PFrame::SeriemaTake { .. }
            | PFrame::WarblerCollect { .. }
            | PFrame::BatCheck { .. } => return None,
        })
    }
}

/// The seat deciding at a power frame (needs the player count for PoolPick).
pub fn mover(s: &GameState, pf: &PFrame) -> Option<Seat> {
    match *pf {
        PFrame::PoolPick { owner, k } | PFrame::BonusDraft { owner, k } => Some(Seat((owner.0 + k) % s.n())),
        PFrame::Promo(ref x) => promos::promo_mover(s, x),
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
    matches!(power_of(CardId(card)), Power::CacheSpendable | Power::Grosbeak)
}

/// Can `f` cached on the bird `sl` be spent now? `power`: to pay for a bird
/// power (Ivory Gull's food, RULES-PROMOS §PR-2.6), not to play a bird.
fn cache_spendable(sl: &MatSlot, f: Food, power: bool) -> bool {
    match power_of(CardId(sl.bird)) {
        Power::CacheSpendable | Power::Grosbeak => f == Food::Seed,
        Power::Kiwi => f == Food::Invertebrate && sl.eggs > 0,
        Power::IvoryGull => power,
        _ => false,
    }
}

/// Spendable caches exist in this game (European; promo Canada / NZ).
fn spend_caches(s: &GameState) -> bool {
    euro(s) || s.cfg.has_set(Set::PromoCa) || s.cfg.has_set(Set::PromoNz)
}

/// Spendable cached `f` of `p` (`power`: for a bird power's cost).
fn spendable(s: &GameState, p: Seat, f: Food, power: bool) -> u32 {
    if !spend_caches(s) {
        return 0;
    }
    s.player(p)
        .birds()
        .filter(|(_, _, sl)| cache_spendable(sl, f, power))
        .map(|(_, _, sl)| sl.cached[f as usize] as u32)
        .sum()
}

/// [seed] cached on Coal Tit / Eurasian Nuthatch / Pine Grosbeak: spendable at any time.
pub fn spendable_seed(s: &GameState, p: Seat) -> u32 {
    if !spend_caches(s) {
        return 0;
    }
    s.player(p)
        .birds()
        .filter(|(_, _, sl)| is_spendable(sl.bird))
        .map(|(_, _, sl)| sl.cached[Food::Seed as usize] as u32)
        .sum()
}

/// Food `p` can spend on a bird power's cost: the supply plus spendable caches.
pub fn avail(s: &GameState, p: Seat, f: Food) -> u32 {
    s.player(p).food[f as usize] as u32 + spendable(s, p, f, true)
}

/// The food `p` can spend, as a payment supply (RULES-CORE §4.3, §EU-3.2).
pub fn eff_food(s: &GameState, p: Seat) -> [u8; N_FOOD] {
    let mut out = s.player(p).food;
    if spend_caches(s) {
        // One pass over the birds (hot: every playability check).
        for (_, _, sl) in s.player(p).birds() {
            if sl.cached_total() == 0 {
                continue;
            }
            match power_of(CardId(sl.bird)) {
                Power::CacheSpendable | Power::Grosbeak => out[Food::Seed as usize] += sl.cached[Food::Seed as usize],
                Power::Kiwi if sl.eggs > 0 => out[Food::Invertebrate as usize] += sl.cached[Food::Invertebrate as usize],
                _ => {}
            }
        }
    }
    out
}

/// Food cached on Rock Ptarmigan, spendable as any food but [nectar] when
/// playing a bird (RULES-PROMOS §PR-2.6).
pub fn ptarmigan_wild(s: &GameState, p: Seat) -> u8 {
    if !s.cfg.has_set(Set::PromoCa) {
        return 0;
    }
    s.player(p)
        .birds()
        .filter(|(_, _, sl)| power_of(CardId(sl.bird)) == Power::Ptarmigan)
        .map(|(_, _, sl)| sl.cached_total())
        .sum::<u32>()
        .min(255) as u8
}

/// Spend 1 `f`: from the supply first, then from a spendable cache
/// ([DECISION] E4, §EU-3.2). When both hold [seed] and the source can
/// matter (`seed_source_matters`), a `SeedSource` decision follows that may
/// switch the payment to the cache. Spent [nectar] goes to the "spent
/// nectar" space of `row` (RULES-OCEANIA §OC-2.3).
pub fn spend(s: &mut GameState, p: Seat, f: Food, row: Habitat) {
    if s.player(p).food[f as usize] > 0 {
        s.player_mut(p).food[f as usize] -= 1;
        // The spent-nectar spaces exist only with Oceania (AE p.7).
        if f == Food::Nectar && s.cfg.oceania() {
            s.player_mut(p).spent_nectar[row as usize] += 1;
        }
        if f == Food::Seed && spendable_seed(s, p) > 0 && seed_source_matters(s, p) {
            push(s, PFrame::SeedSource { p });
        }
        return;
    }
    if f == Food::Seed && spendable_seed(s, p) > 0 {
        take_cached_seed(s, p);
        return;
    }
    // Other spendable caches (promos, [DECISION] P15: no source choice).
    assert!(take_cached(s, p, f, true), "spending food that is not there");
}

/// Spend 1 `f` to play a bird: as `spend`, but never Ivory Gull's food, and
/// a Rock Ptarmigan token pays when nothing else can.
pub fn spend_for_bird(s: &mut GameState, p: Seat, f: Food, row: Habitat) {
    if s.player(p).food[f as usize] > 0 || (f == Food::Seed && spendable_seed(s, p) > 0) {
        spend(s, p, f, row);
        return;
    }
    if take_cached(s, p, f, false) {
        return;
    }
    // A Rock Ptarmigan token, as any food: its most plentiful type goes.
    let pl = s.player_mut(p);
    for h in HABITATS {
        for c in 0..pl.birds_in(h) {
            let sl = pl.slot_mut(h, c);
            if power_of(CardId(sl.bird)) == Power::Ptarmigan && sl.cached_total() > 0 {
                let i = (0..N_FOOD).max_by_key(|&i| (sl.cached[i], i)).unwrap();
                sl.cached[i] -= 1;
                return;
            }
        }
    }
    panic!("spending food that is not there");
}

/// Take 1 `f` from a spendable cache (not Coal Tit [seed]: `take_cached_seed`).
fn take_cached(s: &mut GameState, p: Seat, f: Food, power: bool) -> bool {
    let pl = s.player_mut(p);
    for h in HABITATS {
        for c in 0..pl.birds_in(h) {
            let sl = pl.slot_mut(h, c);
            if cache_spendable(sl, f, power) && sl.cached[f as usize] > 0 {
                sl.cached[f as usize] -= 1;
                return true;
            }
        }
    }
    false
}

fn take_cached_seed(s: &mut GameState, p: Seat) {
    let pl = s.player_mut(p);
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

/// Can paying [seed] from a spendable cache rather than the supply be the
/// better choice for `p` ([DECISION] E4, revised)? The cache costs 1 point
/// and keeps 1 supply token. Points outrank the tie-break, and a smaller
/// supply is otherwise never worse (steals; Nutcracker / Zebra Dove style
/// "spend from the supply" effects at best convert the token back into the
/// point), except when:
/// - a "food in supply" goal is still to be scored;
/// - Asia is in the game: Winter Feeder scores food in the supply at game end
///   (B:Winter Feeder 20250524, cached [seed] does not count);
/// - the cache may later be discarded: a Common Buzzard family bird played
///   on top of `p`'s caching bird (§EU-7.1) or a Southern Cassowary replacing
///   it (§OC-7.9). Such a card counts while it is not known to be out of
///   reach (on a mat or publicly tucked) and can live in the habitat of one
///   of `p`'s caching birds. Public information only, so the legal steps do
///   not depend on what `p` cannot see.
fn seed_source_matters(s: &GameState, p: Seat) -> bool {
    let r = s.round as usize;
    if r < 4 && s.goals[r..].contains(&Goal::FoodInSupply) {
        return true;
    }
    if s.cfg.asia() {
        return true;
    }
    let habitats = s
        .player(p)
        .birds()
        .filter(|(_, _, sl)| is_spendable(sl.bird) && sl.cached[Food::Seed as usize] > 0)
        .fold(0u8, |m, (h, _, _)| m | 1 << h as u8);
    cache_discarders().iter().any(|&cd| {
        let b = bird(cd);
        let reach = if power_of(cd) == Power::ReplaceForest { 1 << Habitat::Forest as u8 } else { b.habitats };
        s.cfg.has_set(b.set)
            && reach & habitats != 0
            && !s.tucked_public.contains(cd)
            && !s.seats().any(|q| s.player(q).birds().any(|(_, _, sl)| sl.bird == cd.0))
    })
}

/// Birds whose play discards one of the player's own birds with its cache:
/// Common Buzzard family (`PlayOnTop`, §EU-7.1), Southern Cassowary
/// (`ReplaceForest`, §OC-7.9).
fn cache_discarders() -> &'static [CardId] {
    static IDS: OnceLock<Vec<CardId>> = OnceLock::new();
    IDS.get_or_init(|| {
        (0..N_BIRDS as u16)
            .map(CardId)
            .filter(|&c| matches!(power_of(c), Power::PlayOnTop | Power::ReplaceForest))
            .collect()
    })
}

/// Can one more egg on one of `p`'s birds lower `p`'s score ([DECISION]
/// E17)? An egg is never worse except against:
/// - a "birds with no eggs" goal still to be scored (this round, at its
///   round end, or a later round; RULES-EUROPEAN §EU-5.1);
/// - a Lesser Whitethroat / Black Redstart round-end power ("a habitat with
///   no eggs", §EU-7.4) on `p`'s mat or in `p`'s hand, before the last round
///   end.
/// When it can, every power-driven egg may be declined one egg at a time
/// (RULES-CORE §5.3, G20200404); otherwise eggs are laid without asking (Q11).
pub fn egg_can_hurt(s: &GameState, p: Seat) -> bool {
    if !euro(s) || s.round >= 4 {
        return false;
    }
    let r = s.round as usize;
    if s.goals[r..].contains(&Goal::BirdsNoEggs) {
        return true;
    }
    let pl = s.player(p);
    let whitethroat = |c: CardId| power_of(c) == Power::TealLayHabitatNoEggs;
    pl.birds().any(|(_, _, sl)| whitethroat(CardId(sl.bird))) || pl.hand.iter().any(whitethroat)
}

/// `p` gains `n` of `f` into the supply (tracked for European Robin and
/// Spangled Drongo).
pub fn gain(s: &mut GameState, p: Seat, f: Food, n: u8) {
    s.player_mut(p).food[f as usize] += n;
    note_gained(s, p, f);
}

/// `p` gained food `f` from the birdfeeder (Verditer Flycatcher, RULES-ASIA
/// §AS-3.10): recorded for the active player's turn; a Verditer Flycatcher
/// used earlier this turn and still waiting gains its [fruit] now.
pub fn fed(s: &mut GameState, p: Seat, f: Food) {
    if s.round_end || p != s.active {
        return;
    }
    s.fed_turn |= 1 << f as u8;
    if s.verditer == 1 && f == Food::Invertebrate {
        s.verditer = 2;
        gain(s, p, Food::Fruit, 1);
    }
}

/// Lay `n` eggs on the bird at (h, c) of `p` (no limit check here: callers
/// check room, §AS-3.5 may go over). Eggs on the active player's birds are
/// recorded for "laid an egg on this bird this turn" (Grandala, §AS-3.10).
pub fn add_egg(s: &mut GameState, p: Seat, h: Habitat, c: usize, n: u8) {
    if n == 0 {
        return;
    }
    s.player_mut(p).slot_mut(h, c).eggs += n;
    if p == s.active && !s.round_end {
        s.laid_turn |= 1 << slot_index(h, c);
    }
}

fn note_gained(s: &mut GameState, p: Seat, f: Food) {
    if !s.round_end {
        if p == s.active {
            s.turn_gained |= 1 << f as u8;
        }
        // "When another player gains [nectar]" (RULES-OCEANIA §OC-7.1): the
        // windows open when the gaining power finishes, like tuck pinks.
        if f == Food::Nectar {
            s.pending_nectar |= 1 << p.0;
        }
        // Eurasian Blue Tit / Song Thrush (RULES-PROMOS §PR-4.1).
        if s.cfg.has_set(Set::PromoUk) {
            match f {
                Food::Seed => s.pending_seed |= 1 << p.0,
                Food::Invertebrate => s.pending_inv |= 1 << p.0,
                _ => {}
            }
        }
    }
}

/// Cache `n` of `f` on the bird at (h, c) of `p`. Tracked for the "another
/// player caches food" pinks (RULES-PROMOS §PR-4.1).
pub fn add_cache(s: &mut GameState, p: Seat, h: Habitat, c: usize, f: Food, n: u8) {
    if n == 0 {
        return;
    }
    s.player_mut(p).slot_mut(h, c).cached[f as usize] += n;
    note_cache(s, p);
}

/// `p` cached food: the "another player caches" windows open at the next
/// power boundary (RULES-PROMOS §PR-4.1).
pub fn note_cache(s: &mut GameState, p: Seat) {
    if s.cfg.cache_pinks() && !s.round_end {
        s.pending_cache |= 1 << p.0;
    }
}

/// A plain "gain 1 die whose food is in `mask`" frame.
pub fn fg(p: Seat, mask: u8, decline: bool) -> PFrame {
    PFrame::FeederGain { p, mask, slot: NOSLOT, mode: GainMode::Normal, decline, pred: false }
}

/// The food types of `mask` that are in play (nectar only with Oceania).
fn foods_in(s: &GameState, mask: u8) -> impl Iterator<Item = Food> + '_ {
    s.cfg.foods().iter().copied().filter(move |&f| mask >> f as u8 & 1 == 1)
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
    FACES.iter().any(|&f| s.feeder[f as usize] > 0 && foods_in(s, mask).any(|fd| f.gives(fd)))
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
        .filter(move |&q| q != p && foods_in(s, mask).any(|f| s.player(q).food[f as usize] > 0))
}

/// Is the brown power of the bird at (p, h, c) usable right now?
pub fn brown_usable(s: &GameState, p: Seat, h: Habitat, c: usize) -> bool {
    let pl = s.player(p);
    let Some(card) = pl.slot(h, c).card() else { return false };
    if bird(card).color != PowerColor::Brown {
        return false;
    }
    brown_power_usable(s, p, h, c, power_of(card), 0)
}

/// Is brown power `pw`, as if printed on the bird at (p, h, c), usable now?
/// (`depth`: how many copy powers deep, RULES-OCEANIA §OC-7.7.)
pub fn brown_power_usable(s: &GameState, p: Seat, h: Habitat, c: usize, pw: Power, depth: u8) -> bool {
    let pl = s.player(p);
    let me = slot_index(h, c);
    let card = CardId(pl.slot(h, c).bird);
    match pw {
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
        Power::Trade => s.cfg.foods().iter().any(|&f| avail(s, p, f) > 0),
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
        Power::DrawAsidePerEmpty => pl.empty_in(h, s.cfg.americas()) > 0 && any_card_to_draw(s),
        Power::TuckBehindBirds { .. } => !pl.hand.is_empty(),
        Power::TuckPerCubes { h: ch } => !pl.hand.is_empty() && max_other_cubes(s, p, ch) > 0,
        Power::DeckDraw2Tuck1 => deck_nonempty(s),
        Power::PayThenPlay { pay, h: ph } => !pay_options(s, p, pay, ph).is_empty(),
        _ => {
            oceania_brown_usable(s, p, h, c, pw, depth)
                || asia_brown_usable(s, p, h, c, pw, depth)
                || americas_brown_usable(s, p, h, c, pw, depth)
        }
    }
}

/// Repeat powers, and (RULES-OCEANIA §OC-7.7, [DECISION] O17) copy powers:
/// a repeat power never targets one of these (Q6 loop guard).
fn is_repeat(pw: Power) -> bool {
    matches!(
        pw,
        Power::RepeatBrown
            | Power::RepeatPredator
            | Power::Copy { .. }
            | Power::CopyAny { .. }
            | Power::TuckThen(TuckBenefit::CopyRight)
            | Power::AdjBrown
            | Power::TrayCopy
            | Power::TuckCopy
            | Power::DrawReveal { then: crate::data::powers::RevealThen::Copy }
    )
}

/// Powers that do nothing when not activated by the action cube itself (a
/// repeat or a copy): Great Kiskadee's family (B:Great Kiskadee 20260713b).
/// Never offered as a repeat, copy or Toco Toucan target.
pub(crate) fn cube_only(pw: Power) -> bool {
    pw == Power::MoveWithCube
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
            && !cube_only(power_of(card))
            && (!predator || b.predator)
            && brown_usable(s, p, h, t)
    })
}

/// The payment steps of a "pay X, then play another bird in `h`" power after
/// which some bird in hand can still be played there (§EU-7.7). Paying for a
/// play that cannot happen is legal but strictly dominated, so it is pruned,
/// except for payments with value of their own (`payment_stands_alone`):
/// [nectar] (it scores on the spent-nectar space, §OC-2.3) and an egg while
/// an egg can hurt (E17). [DECISION] E15.
fn pay_options(s: &GameState, p: Seat, pay: PlayPayment, h: Habitat) -> SmallVec<[Step; 16]> {
    let mut out = SmallVec::new();
    let can_after = |t: &GameState| {
        t.player(p).hand.iter().any(|c| crate::engine::playable(t, p, c, PlaySrc::Extra(h)))
    };
    match pay {
        PlayPayment::AnyFood => {
            for &f in s.cfg.foods() {
                if avail(s, p, f) > 0 {
                    let mut t = *s;
                    spend(&mut t, p, f, h);
                    if f == Food::Nectar || can_after(&t) {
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
            // When an egg can hurt, discarding one can be worth it alone
            // ([DECISION] E15, E17): no pruning then.
            let hurt = egg_can_hurt(s, p);
            for (bh, bc, sl) in s.player(p).birds() {
                if sl.eggs > 0 {
                    let mut t = *s;
                    t.player_mut(p).slot_mut(bh, bc).eggs -= 1;
                    if hurt || can_after(&t) {
                        out.push(Step::Slot(bh, bc as u8));
                    }
                }
            }
        }
    }
    out
}

/// Does a "pay X, then play another bird" payment `st` by `p` have value even
/// if no bird is then played ([DECISION] E15)? [nectar]: it goes to the
/// spent-nectar space and counts for the nectar majority (RULES-OCEANIA
/// §OC-2.3). An egg while an egg can hurt (E17). Such a payment is never
/// pruned and may be followed by Stop.
fn payment_stands_alone(s: &GameState, p: Seat, st: Step) -> bool {
    match st {
        Step::Food(f) => f == Food::Nectar,
        Step::Slot(..) => egg_can_hurt(s, p),
        _ => false,
    }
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
            deck_nonempty(s) && foods_in(s, mask).any(|f| avail(s, p, f) > 0)
        }
        Power::TealPlayIfAllActions => {
            pl.cubes_on.iter().all(|&k| k > 0)
                && pl.hand.iter().any(|cd| crate::engine::playable(s, p, cd, PlaySrc::Any))
        }
        pw => asia_teal_usable(s, p, h, c, pw),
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
    let sl = s.player(p).slot(h, c);
    let room = bird(CardId(sl.bird)).egg_limit.saturating_sub(sl.eggs);
    add_egg(s, p, h, c, n.min(room));
}

/// A power lays up to `n` eggs on `slot` of `p`: at once, or, when an egg
/// can hurt, one at a time with a Stop ([DECISION] E17). `zero_ok`: the
/// player may lay none (false where an offer or pick just asked for this
/// power, so laying none would repeat its "no").
pub fn offer_lay(s: &mut GameState, p: Seat, slot: u8, n: u8, zero_ok: bool) {
    let (h, c) = slot_of(slot);
    let left = room_at(s.player(p), h, c).min(n);
    if left == 0 {
        return;
    }
    if egg_can_hurt(s, p) {
        push(s, PFrame::LaySome { p, slot, left, n: 0, zero_ok });
    } else {
        lay_up_to(s, p, slot, left);
    }
}

/// A power lays 1 egg on each bird of `slots` (bit = slot index): at once,
/// or, when an egg can hurt, bird by bird with a Stop (E17).
fn lay_each(s: &mut GameState, p: Seat, slots: u16, zero_ok: bool) {
    if slots == 0 {
        return;
    }
    if egg_can_hurt(s, p) {
        push(s, PFrame::LayPick { p, slots, n: 0, zero_ok });
    } else {
        for i in 0..15u8 {
            if slots >> i & 1 == 1 {
                lay_this(s, p, i);
            }
        }
    }
}

/// The slots of `p`'s birds that `f` admits, as a bitmask.
fn slots_where(pl: &Player, f: impl Fn(Habitat, usize, &MatSlot) -> bool) -> u16 {
    pl.birds().filter(|&(h, c, sl)| f(h, c, sl)).fold(0, |m, (h, c, _)| m | 1 << slot_index(h, c))
}

fn draw_cards(p: Seat, n: u8) -> Frame {
    Frame::DrawCards { p, left: n, min_id: 0, eot: false, stop: false, to: DrawTo::Hand }
}

/// Seats with the fewest birds in `h`, as a bitmask (hummingbirds count,
/// RULES-AMERICAS §AM-2.7).
fn fewest_mask(s: &GameState, h: Habitat) -> u8 {
    let min = s.seats().map(|q| s.player(q).count_in(h)).min().unwrap();
    s.seats().filter(|&q| s.player(q).count_in(h) == min).fold(0, |m, q| m | 1 << q.0)
}

/// Push the frames that resolve the brown power at (p, h, c). Also used by
/// repeat powers: the target re-runs its own power on itself (§5.11).
pub fn push_brown(s: &mut GameState, p: Seat, h: Habitat, c: usize) {
    let card = s.player(p).slot(h, c).card().expect("bird");
    push_brown_power(s, p, h, c, power_of(card), 0);
}

/// Push brown power `pw` as if printed on the bird at (p, h, c) (copy
/// powers, RULES-OCEANIA §OC-7.7).
pub fn push_brown_power(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power, depth: u8) {
    let me = slot_index(h, c);
    match pw {
        Power::GainFeeder { mask, may_cache } => {
            let cache_slot = if may_cache { me } else { NOSLOT };
            push(s, PFrame::FeederGain { p, mask, slot: cache_slot, mode: if may_cache { GainMode::MayCache } else { GainMode::Normal }, decline: false, pred: false });
        }
        Power::GainSupply { food, n } => gain(s, p, food, n),
        Power::AllGainSupply { food } => {
            for q in 0..s.n() {
                gain(s, Seat(q), food, 1);
            }
        }
        Power::CacheSupply { food } => add_cache(s, p, h, c, food, 1),
        Power::EggForWild { n } => push(s, PFrame::PickEgg { p, exclude: me, then: EggThen::Wild(n) }),
        Power::FoodForTuck2 { food } => {
            spend(s, p, food, h);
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
                push(s, fg(q, ANY_FOOD, true));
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
                .map(|q| Frame::Power(PFrame::LayNest { p: q, nests: nest_bit(nest), exclude: NOSLOT, second: q == p, decline: Decline::IfHurt }))
                .collect();
            push_in_order(s, &order);
        }
        Power::LayAny => push(s, PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false, decline: Decline::Never }),
        Power::LayThis => lay_this(s, p, me),
        Power::Hunt { below } => s.stack.push(Frame::DrawDeck { dest: DrawDest::Hunt { p, slot: me, below } }),
        Power::RollOutside { food } => {
            s.stack.push(Frame::RollOutside { p, slot: me, food, effect: OutsideEffect::Cache1 })
        }
        Power::Move => push(s, PFrame::MoveBird { p, h, c: c as u8 }),
        Power::RepeatBrown => push(s, PFrame::RepeatPick { p, h, c: c as u8, predator: false }),
        Power::RepeatPredator => push(s, PFrame::RepeatPick { p, h, c: c as u8, predator: true }),
        Power::Trade => push(s, PFrame::TradeGive { p, h }),
        Power::TuckThen(b) => push(s, PFrame::TuckHand { p, slot: me, then: Some(b), depth }),
        // ---- European ----
        Power::CacheSpendable => {
            note_gained(s, p, Food::Seed);
            add_cache(s, p, h, c, Food::Seed, 1);
        }
        Power::GainAllFeeder { food } => push(s, PFrame::GainAll { p, food }),
        Power::ResetGain { mask } => {
            push(s, fg(p, mask, false));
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
            offer_lay(s, p, me, 2, false);
            spend(s, p, food, h);
        }
        Power::LayColumn => {
            let col = s.player(p).space_of(h, c);
            let pl = s.player(p);
            let slots = HABITATS
                .iter()
                .filter_map(|&r| pl.bird_at_space(r, col).map(|b| slot_index(r, b)))
                .fold(0u16, |m, i| m | 1 << i);
            lay_each(s, p, slots, false);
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
                    s.discard_push(CardId(s.tray[k]));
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
            // An empty hummingbird space is an empty space (§AM-2.7).
            let n = s.player(p).empty_in(h, s.cfg.americas()) as u8;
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
        pw => push_oceania_brown(s, p, h, c, pw, depth),
    }
}

/// After a bird from a promo play source is placed at (p, h, c): the
/// effect that follows the play (RULES-PROMOS §PR-2.1), resolved after the
/// bird's own WHEN PLAYED power (B:Garden Warbler 20260324).
pub fn promo_after_play(s: &mut GameState, p: Seat, h: Habitat, c: usize, src: PlaySrc) {
    match src {
        PlaySrc::Plus(_, then, me) => push(s, PFrame::Promo(XFrame::PlusAfter { p, h, col: c as u8, me, then })),
        PlaySrc::Drawn(me, true) => {
            // Yellow-Eyed Penguin: 2 [fish] on it if the bird's cost shows [fish].
            if bird(CardId(s.player(p).slot(h, c).bird)).cost.food[Food::Fish as usize] > 0 {
                let (mh, mc) = slot_of(me);
                if mc < s.player(p).birds_in(mh) {
                    add_cache(s, p, mh, mc, Food::Fish, 2);
                }
            }
        }
        _ => {}
    }
}

/// Push the frames for the WHEN PLAYED power of the bird just placed at (p, h, c).
pub fn push_when_played(s: &mut GameState, p: Seat, h: Habitat, c: usize) {
    let card = s.player(p).slot(h, c).card().expect("bird");
    if bird(card).color != PowerColor::White {
        return;
    }
    push_white_power(s, p, h, c, power_of(card), false);
}

/// Push WHEN PLAYED power `pw` as if printed on the bird at (p, h, c).
/// `copied`: a copy (Rose-Ringed Parakeet, RULES-ASIA §AS-3.9), whose pick
/// already offered the decline, so powers that are otherwise offered
/// (`OfferWhite`) run at once.
pub fn push_white_power(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power, copied: bool) {
    let me = slot_index(h, c);
    match pw {
        Power::GainAllFeeder { food } => push(s, PFrame::GainAll { p, food }),
        Power::GainSupply { food, n } => gain(s, p, food, n),
        Power::Draw { n } => s.stack.push(draw_cards(p, n)),
        Power::DraftPlayersPlusOne if copied => {
            let n = s.n() + 1;
            push(s, PFrame::PoolDraw { p, left: n, min_id: 0 });
        }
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
            // White: no offer, so laying none is allowed when an egg can hurt.
            let slots = slots_where(s.player(p), |_, _, sl| bird(CardId(sl.bird)).nest.matches(nest));
            lay_each(s, p, slots, true);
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
        Power::PlayOnTop | Power::PayRodentsWithCards | Power::ReplaceForest => {}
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
                BonusThen::Die => Frame::Power(fg(p, ANY_FOOD, false)),
                BonusThen::CardOrEgg => Frame::Power(PFrame::BonusChoice { p, opts: 0b1100 }),
                BonusThen::DieEggOrCard => Frame::Power(PFrame::BonusChoice { p, opts: 0b1110 }),
            };
            s.stack.push(next);
            s.stack.push(Frame::DrawBonus { p, to_limbo: false });
        }
        pw => push_oceania_white(s, p, h, c, pw, copied),
    }
}

/// Push the frames for the ROUND END power of the bird at (p, h, c) (§EU-2.1).
pub fn push_teal(s: &mut GameState, p: Seat, h: Habitat, c: usize) {
    let card = s.player(p).slot(h, c).card().expect("bird");
    let me = slot_index(h, c);
    match power_of(card) {
        Power::TealCubesLay { h: ch } => {
            let n = max_other_cubes(s, p, ch);
            offer_lay(s, p, me, n, false);
        }
        Power::TealCubesCache { h: ch } => {
            // [DECISION] §EU-7.3: cached food scores 1 point wherever it sits;
            // only [seed] on a spendable-cache bird is worth more, so the
            // food is cached as [seed] there if possible, else on this bird.
            let n = max_other_cubes(s, p, ch);
            let pl = s.player(p);
            let target = pl.birds().find(|(_, _, sl)| is_spendable(sl.bird)).map(|(bh, bc, _)| (bh, bc)).unwrap_or((h, c));
            add_cache(s, p, target.0, target.1, Food::Seed, n);
        }
        Power::TealCachePerPredator => {
            let n = s.seats().map(|q| predators(s.player(q))).max().unwrap_or(0);
            add_cache(s, p, h, c, Food::Rodent, n);
        }
        Power::TealLayPerNest { nest } => {
            let n = s
                .player(p)
                .birds()
                .filter(|&(bh, bc, sl)| slot_index(bh, bc) != me && bird(CardId(sl.bird)).nest.matches(nest))
                .count() as u8;
            offer_lay(s, p, me, n, false);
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
        pw => push_asia_teal(s, p, h, c, pw),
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
    /// A player gained [nectar] in any way (Spangled Drongo, §OC-7.1).
    Nectar,
    /// Another player reset the birdfeeder; it showed the foods in the mask
    /// right after (RULES-AMERICAS §AM-6.10).
    Reset(u8),
    /// The active player tucked a card on their turn (Andean Condor).
    TuckOnTurn,
    /// The active player took the draw-cards action (Magnificent Frigatebird).
    DrawAction,
    /// The active player played a bird with no brown power (Hoatzin).
    PlayNoBrown,
    // ---- promo packs (RULES-PROMOS §PR-4) ----
    /// Another player cached food (Boat-Tailed Grackle, Broadbill).
    Cache,
    /// The active player paid for a mat upgrade: bits as `pending_upgrade`.
    Upgrade(u8),
    /// The active player played this bird (Ovenbird, Grebe, Eurasian Wren).
    Played(u16),
    /// Another player gained this food (Blue Tit, Song Thrush).
    Gain(Food),
    /// Another player drew a bonus card (Eurasian Skylark).
    BonusDraw,
    /// Another player tucked behind a flocking bird (Merlin).
    FlockTuck,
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
        // Its tuck opens other players' tuck windows and shrinks the deck, so
        // declining can affect others (Q11): offered.
        (Power::PinkTuckDeck, PinkTrigger::Tuck) => deck_nonempty(s).then_some(false),
        (Power::PinkTuckHandDrawEot, PinkTrigger::Tuck) => (!pl.hand.is_empty()).then_some(false),
        // ---- Oceania ----
        // Its [nectar] opens other players' Drongo windows (Q11): offered
        // when one of them has an unused one.
        (Power::PinkNectar, PinkTrigger::Nectar) => Some(!other_drongo(s, q)),
        (Power::PinkLaySmall { below }, PinkTrigger::LayAction) => {
            pl.birds().any(|(bh, bc, sl)| small(sl.bird, below) && room_at(pl, bh, bc) > 0).then_some(false)
        }
        (Power::PinkLayThis, PinkTrigger::LayAction) => (room_at(pl, h, c) > 0).then_some(!egg_can_hurt(s, q)),
        (Power::PinkFoodActionEotPred { .. }, PinkTrigger::FoodAction) => Some(false),
        // ---- Asia ----
        (Power::PinkLayOver { nests, below, over }, PinkTrigger::LayAction) => {
            asia_pink_lay_ok(s, q, nests, below, over, slot).then_some(false)
        }
        // ---- Americas ----
        (pw, t) => americas_pink_matches(s, q, slot, pw, t),
    }
}

/// Has a player other than `q` and the active player an unused "another
/// player gains [nectar]" pink (Spangled Drongo) that `q`'s gain would open?
pub(super) fn other_drongo(s: &GameState, q: Seat) -> bool {
    s.seats().filter(|&o| o != q && o != s.active).any(|o| {
        let pl = s.player(o);
        pl.birds().any(|(h, c, sl)| power_of(CardId(sl.bird)) == Power::PinkNectar && pl.pink_spent >> slot_index(h, c) & 1 == 0)
    })
}

/// Open pink windows, in turn order starting to the active player's left,
/// for every player other than the active player who `eligible` admits.
/// Pink powers never trigger while round-end powers resolve (§EU-2.1).
fn open_pinks_for(s: &mut GameState, t: PinkTrigger, eligible: impl Fn(Seat) -> bool) {
    open_pinks_each(s, |q| eligible(q).then_some(t));
}

/// `open_pinks_for` with a trigger per player (None: not eligible).
fn open_pinks_each(s: &mut GameState, trig: impl Fn(Seat) -> Option<PinkTrigger>) {
    if s.round_end {
        return;
    }
    let active = s.active;
    let mut frames: SmallVec<[Frame; 8]> = SmallVec::new();
    for q in s.seats_from(active.next(s.n())).filter(|&q| q != active).collect::<SmallVec<[Seat; 5]>>() {
        let Some(t) = trig(q) else { continue };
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

/// "Another player resets the birdfeeder" windows (RULES-AMERICAS
/// §AM-6.10): each player but the active one sees the foods shown right
/// after the resets made by the other players; opened like the tuck windows.
pub fn open_reset_pinks(s: &mut GameState) {
    let actors = s.pending_reset;
    let foods = s.reset_foods;
    s.pending_reset = 0;
    s.reset_foods = [0; MAX_PLAYERS];
    open_pinks_each(s, |q| {
        let others = actors & !(1 << q.0);
        (others != 0).then(|| {
            PinkTrigger::Reset((0..MAX_PLAYERS).filter(|&a| others >> a & 1 == 1).fold(0u8, |m, a| m | foods[a]))
        })
    });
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
    if (euro(s) || s.cfg.americas() || s.cfg.has_set(Set::PromoEurope)) && !s.round_end {
        s.pending_tuck |= 1 << actor.0;
    }
}

/// Open the tuck windows: every player but the active player who is not
/// the only one that tucked. One window per pink bird, however many cards
/// were tucked (B:European Goldfinch 20200531).
pub fn open_tuck_pinks(s: &mut GameState) {
    let actors = s.pending_tuck;
    s.pending_tuck = 0;
    // "When another player tucks a card on their turn" (Andean Condor,
    // RULES-AMERICAS §AM-6.10): the active player tucked.
    if s.cfg.americas() && actors >> s.active.0 & 1 == 1 {
        open_pinks_for(s, PinkTrigger::TuckOnTurn, |_| true);
    }
    if euro(s) {
        open_pinks_for(s, PinkTrigger::Tuck, |q| actors & !(1 << q.0) != 0);
    }
    // Merlin: tucks behind flocking birds since the last window (§PR-4.1).
    if s.cfg.has_set(Set::PromoEurope) {
        let mut flock = 0u8;
        for q in 0..s.n() as usize {
            let now = flock_tucks(&s.players[q]);
            if now > s.players[q].flock_snap {
                flock |= 1 << q;
            }
            s.players[q].flock_snap = now;
        }
        open_pinks_for(s, PinkTrigger::FlockTuck, |q| flock & !(1 << q.0) != 0);
    }
}

/// Cards tucked behind `pl`'s flocking birds.
pub fn flock_tucks(pl: &Player) -> u8 {
    pl.birds().filter(|(_, _, sl)| bird(CardId(sl.bird)).flocking).map(|(_, _, sl)| sl.tucked as u32).sum::<u32>().min(255) as u8
}

/// Open the promo "another player caches / gains / draws a bonus card /
/// upgrades" windows (RULES-PROMOS §PR-4.1), one kind per call, like the
/// tuck windows. Returns false if none was pending.
pub fn open_promo_pinks(s: &mut GameState) -> bool {
    if s.pending_cache != 0 {
        let a = s.pending_cache;
        s.pending_cache = 0;
        open_pinks_for(s, PinkTrigger::Cache, |q| a & !(1 << q.0) != 0);
    } else if s.pending_seed != 0 {
        let a = s.pending_seed;
        s.pending_seed = 0;
        open_pinks_for(s, PinkTrigger::Gain(Food::Seed), |q| a & !(1 << q.0) != 0);
    } else if s.pending_inv != 0 {
        let a = s.pending_inv;
        s.pending_inv = 0;
        open_pinks_for(s, PinkTrigger::Gain(Food::Invertebrate), |q| a & !(1 << q.0) != 0);
    } else if s.pending_bonus != 0 {
        let a = s.pending_bonus;
        s.pending_bonus = 0;
        open_pinks_for(s, PinkTrigger::BonusDraw, |q| a & !(1 << q.0) != 0);
    } else if s.pending_upgrade != 0 {
        let m = s.pending_upgrade;
        s.pending_upgrade = 0;
        s.upgrade_open = m;
        open_pinks(s, PinkTrigger::Upgrade(m));
    } else {
        return false;
    }
    true
}

/// Open the "another player gains [nectar]" windows (Spangled Drongo,
/// RULES-OCEANIA §OC-7.1), like the tuck windows.
pub fn open_nectar_pinks(s: &mut GameState) {
    let actors = s.pending_nectar;
    s.pending_nectar = 0;
    open_pinks_for(s, PinkTrigger::Nectar, |q| actors & !(1 << q.0) != 0);
}

pub fn open_pink_after_action(s: &mut GameState, action: ActionKind) {
    match action {
        ActionKind::LayEggs => open_pinks(s, PinkTrigger::LayAction),
        ActionKind::GainFood => open_pinks(s, PinkTrigger::FoodAction),
        ActionKind::DrawCards if s.cfg.draw_pinks() => open_pinks(s, PinkTrigger::DrawAction),
        _ => {}
    }
}

pub fn open_pink_after_play(s: &mut GameState, h: Habitat, card: CardId) {
    // A bird with no brown power (Hoatzin, §AM-6.10); the play windows of
    // the habitat open first.
    if s.cfg.americas() && bird(card).color != PowerColor::Brown {
        open_pinks(s, PinkTrigger::PlayNoBrown);
    }
    if s.cfg.has_set(Set::PromoCa) || s.cfg.has_set(Set::PromoEurope) {
        open_pinks(s, PinkTrigger::Played(card.0));
    }
    open_pinks(s, PinkTrigger::Play(h));
}

fn start_pink(s: &mut GameState, q: Seat, slot: u8) {
    let (h, c) = slot_of(slot);
    s.player_mut(q).pink_spent |= 1 << slot;
    let card = s.player(q).slot(h, c).card().expect("bird");
    match power_of(card) {
        Power::PinkLayOnLayAction { nest, another } => push(
            s,
            PFrame::LayNest { p: q, nests: nest_bit(nest), exclude: if another { slot } else { NOSLOT }, second: false, decline: Decline::Never },
        ),
        Power::PinkShrike => add_cache(s, q, h, c, Food::Rodent, 1),
        Power::PinkPlayGain { food, .. } => gain(s, q, food, 1),
        Power::PinkPlayTuck { .. } => push(s, PFrame::TuckHand { p: q, slot, then: None, depth: 0 }),
        Power::PinkPredator => {
            push(s, fg(q, ANY_FOOD, false))
        }
        // ---- European ----
        Power::PinkLayOnLayActionNests { nests } => {
            push(s, PFrame::LayNest { p: q, nests, exclude: slot, second: false, decline: Decline::Never })
        }
        // Used now; the die is taken at the end of the turn (§EU-3.4).
        Power::PinkFoodActionEot { .. } => s.player_mut(q).eot_pink |= 1 << slot,
        Power::PinkTuckDeck => s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p: q, slot } }),
        Power::PinkTuckHandDrawEot => {
            push(s, PFrame::TuckHand { p: q, slot, then: Some(TuckBenefit::DrawAtEndOfTurn), depth: 0 })
        }
        // ---- Oceania ----
        Power::PinkNectar => gain(s, q, Food::Nectar, 1),
        Power::PinkLaySmall { below } => push(s, PFrame::LayWhere { p: q, cond: EggCond::Below(below) }),
        Power::PinkLayThis => lay_this(s, q, slot),
        Power::PinkFoodActionEotPred { .. } => s.player_mut(q).eot_pink |= 1 << slot,
        // ---- Asia ----
        Power::PinkLayOver { nests, below, over } => {
            push(s, PFrame::LayWhere { p: q, cond: EggCond::Over { nests, below, over, exclude: slot } })
        }
        pw => start_americas_pink(s, q, slot, pw, None),
    }
}

/// Push the end-of-turn effect of the pink power at `slot` of `q` (§EU-3.4).
pub fn push_eot_pink(s: &mut GameState, q: Seat, slot: u8) {
    let (h, c) = slot_of(slot);
    let card = s.player(q).slot(h, c).card().expect("bird");
    match power_of(card) {
        Power::PinkFoodActionEot { mask } => {
            push(s, fg(q, mask, false))
        }
        Power::PinkTuckHandDrawEot => s.stack.push(draw_cards(q, 1)),
        // A predator power: a gain is a success (B:Sacred Kingfisher 20241223).
        Power::PinkFoodActionEotPred { mask } => {
            push(s, PFrame::FeederGain { p: q, mask, slot: NOSLOT, mode: GainMode::Normal, decline: false, pred: true })
        }
        // ---- Americas (§AM-6.10) ----
        Power::PinkTuckEotDraw => s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(q) }),
        Power::PinkNoBrownEot => s.stack.push(draw_cards(q, 1)),
        pw => promos::push_promos_eot_pink(s, q, slot, pw),
    }
}

/// A predator power succeeded (RULES-CORE §5.12–5.13).
pub fn predator_succeeded(s: &mut GameState) {
    s.pred_wins = s.pred_wins.wrapping_add(1);
    open_pinks(s, PinkTrigger::Predator);
}

/// `actor`'s predator power succeeded: "another player's" predator pinks of
/// everyone but `actor` (and the active player) open (§OC-7.5).
pub fn predator_succeeded_by(s: &mut GameState, actor: Seat) {
    s.pred_wins = s.pred_wins.wrapping_add(1);
    open_pinks_for(s, PinkTrigger::Predator, |q| q != actor);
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
                for fd in foods_in(s, mask) {
                    if face.gives(fd) {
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
            for fd in foods_in(s, mask) {
                if fd as u8 >= min {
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
        PFrame::LayNest { p, nests, exclude, decline, .. } => {
            for (h, c, sl) in s.player(p).birds() {
                let b = bird(CardId(sl.bird));
                if slot_index(h, c) != exclude && sl.eggs < b.egg_limit && nest_ok(b.nest, nests) {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            let may = match decline {
                Decline::Never => false,
                Decline::IfHurt => egg_can_hurt(s, p),
                Decline::Always => true,
            };
            if may && !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::LaySome { p, slot, left, n, zero_ok } => {
            let (h, c) = slot_of(slot);
            if left > 0 && c < s.player(p).birds_in(h) && room_at(s.player(p), h, c) > 0 {
                out.push(Step::Slot(h, c as u8));
                if zero_ok || n > 0 {
                    out.push(Step::Stop);
                }
            }
        }
        PFrame::LayPick { p, slots, n, zero_ok } => {
            let pl = s.player(p);
            for i in 0..15u8 {
                let (h, c) = slot_of(i);
                if slots >> i & 1 == 1 && c < pl.birds_in(h) && room_at(pl, h, c) > 0 {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            if !out.is_empty() && (zero_ok || n > 0) {
                out.push(Step::Stop);
            }
        }
        PFrame::SeedSource { p } => {
            if spendable_seed(s, p) > 0 {
                out.push(Step::Yes);
            }
            out.push(Step::No);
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
        PFrame::TradeGive { p, .. } => {
            for &fd in s.cfg.foods() {
                if avail(s, p, fd) > 0 {
                    out.push(Step::Food(fd));
                }
            }
        }
        PFrame::TradeGet { gave, .. } => {
            for &fd in s.cfg.foods() {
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
                    let fd = face.foods().0;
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
            for fd in foods_in(s, mask) {
                if s.player(q).food[fd as usize] > 0 {
                    out.push(Step::Food(fd));
                }
            }
        }
        PFrame::AllGainPick { .. } => {
            for &fd in s.cfg.foods() {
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
                for fd in foods_in(s, mask) {
                    if fd as u8 >= min && avail(s, p, fd) > 0 {
                        out.push(Step::Food(fd));
                    }
                }
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        _ => oceania_legal(s, pf, out),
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
        add_cache(s, p, h, c, f, 1);
    }
    // The victim gains 1 die of their choice; they may decline it (Q11).
    push(s, fg(q, ANY_FOOD, true));
}

pub fn apply(s: &mut GameState, pf: PFrame, step: Step) {
    match (pf, step) {
        (PFrame::FeederGain { p, slot, mode, pred, .. }, Step::Die(face, fd)) => {
            s.feeder[face as usize] -= 1;
            if mode != GainMode::CacheNoGain && mode != GainMode::CacheShare {
                fed(s, p, fd);
            }
            if pred {
                // A predator's gain is its success (RULES-OCEANIA §OC-7.5); the
                // pink windows resolve once the rest of the power is done.
                predator_succeeded_by(s, p);
            }
            match mode {
                GainMode::Normal => gain(s, p, fd, 1),
                GainMode::MayCache => {
                    gain(s, p, fd, 1);
                    push(s, PFrame::CacheChoice { p, slot, food: fd });
                }
                GainMode::Cache | GainMode::CacheNoGain => {
                    if mode == GainMode::Cache {
                        note_gained(s, p, fd);
                    }
                    let (h, c) = slot_of(slot);
                    add_cache(s, p, h, c, fd, 1);
                }
                GainMode::Give => {
                    gain(s, p, fd, 1);
                    push(s, PFrame::GiveFood { p, slot, food: fd });
                }
                GainMode::CacheShare => {
                    let (h, c) = slot_of(slot);
                    add_cache(s, p, h, c, fd, 1);
                    for q in s.seats_from(p).collect::<SmallVec<[Seat; 5]>>() {
                        gain(s, q, fd, 1);
                    }
                }
            }
            if s.feeder_count() == 0 {
                s.stack.push(Frame::RollFeeder);
            }
        }
        (PFrame::FeederGain { p, mask, slot, mode, pred, .. }, Step::Reset) => {
            // Q14: a reset is part of gaining food, so a recipient who resets
            // must then take a die if one qualifies (Stop stays available only
            // when none does, "if available").
            push(s, PFrame::FeederGain { p, mask, slot, mode, decline: false, pred });
            s.stack.push(Frame::RollFeeder);
        }
        (PFrame::FeederGain { .. }, Step::Stop) => {}
        (PFrame::CacheChoice { p, slot, food }, Step::Yes) => {
            let (h, c) = slot_of(slot);
            let pl = s.player_mut(p);
            pl.food[food as usize] -= 1;
            pl.slot_mut(h, c).cached[food as usize] += 1;
            note_cache(s, p);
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
                EggThen::Gain(f) => gain(s, p, f, 1),
            }
        }
        (PFrame::LayNest { p, nests, second, .. }, Step::Slot(h, c)) => {
            add_egg(s, p, h, c as usize, 1);
            if second {
                push(s, PFrame::LayNest { p, nests, exclude: slot_index(h, c as usize), second: false, decline: Decline::IfHurt });
            }
        }
        (PFrame::LayNest { .. }, Step::Stop) => {}
        (PFrame::LaySome { p, slot, left, n, zero_ok }, Step::Slot(h, c)) => {
            add_egg(s, p, h, c as usize, 1);
            if left > 1 {
                push(s, PFrame::LaySome { p, slot, left: left - 1, n: n + 1, zero_ok });
            }
        }
        (PFrame::LaySome { .. }, Step::Stop) => {}
        (PFrame::LayPick { p, slots, n, zero_ok }, Step::Slot(h, c)) => {
            add_egg(s, p, h, c as usize, 1);
            let i = slot_index(h, c as usize);
            let rest = slots & !((2u16 << i) - 1);
            if rest != 0 {
                push(s, PFrame::LayPick { p, slots: rest, n: n + 1, zero_ok });
            }
        }
        (PFrame::LayPick { .. }, Step::Stop) => {}
        (PFrame::SeedSource { p }, Step::Yes) => {
            // Pay with the cache instead: the supply token comes back.
            take_cached_seed(s, p);
            s.player_mut(p).food[Food::Seed as usize] += 1;
        }
        (PFrame::SeedSource { .. }, Step::No) => {}
        (PFrame::TuckHand { p, slot, then, depth }, Step::Card(cd)) => {
            tuck_from_hand(s, p, slot, cd);
            match then {
                None => {}
                Some(TuckBenefit::Draw) => s.stack.push(draw_cards(p, 1)),
                // The tuck has its own worth, so the egg may be declined (E17).
                Some(TuckBenefit::LayAny) => push(s, PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false, decline: Decline::IfHurt }),
                Some(TuckBenefit::LayThis) => offer_lay(s, p, slot, 1, true),
                Some(TuckBenefit::Gain(mask)) => {
                    if mask.count_ones() == 1 {
                        gain(s, p, Food::from_index(mask.trailing_zeros() as usize), 1);
                    } else {
                        push(s, PFrame::GainChoice { p, left: 1, mask, min: 0 });
                    }
                }
                Some(TuckBenefit::DrawAtEndOfTurn) => s.player_mut(p).eot_pink |= 1 << slot,
                Some(TuckBenefit::AllGain(f)) => {
                    for q in s.seats_from(p).collect::<SmallVec<[Seat; 5]>>() {
                        gain(s, q, f, 1);
                    }
                }
                Some(TuckBenefit::Feeder(mask)) => push(s, fg(p, mask, false)),
                Some(TuckBenefit::CopyRight) => {
                    // Nanday Parakeet (RULES-AMERICAS §AM-6.12): a copy power.
                    let (h, c) = slot_of(slot);
                    let q = neighbor(s, p, false);
                    push(s, PFrame::CopyAt { p, h, c: c as u8, q, row: 3, depth });
                }
                Some(TuckBenefit::EachGains) => {
                    let all = (1u8 << s.n()) - 1;
                    push(s, PFrame::ChooseFirst { p, kind: FirstKind::EachGains, mask: all });
                }
                Some(TuckBenefit::DiscardTop) => {
                    push(s, PFrame::Promo(XFrame::TopCheck { p, slot, kind: promos::TopKind::Take }))
                }
                Some(TuckBenefit::Lay2ThisOthersLay1) => {
                    // Each other player may lay 1 egg, in turn order (G20260605),
                    // after the owner's eggs.
                    let order: SmallVec<[Frame; 5]> = s
                        .seats_from(p)
                        .skip(1)
                        // "may lay" (printed): always declinable ([DECISION] O22).
                        .map(|q| Frame::Power(PFrame::LayNest { p: q, nests: 0, exclude: NOSLOT, second: false, decline: Decline::Always }))
                        .collect();
                    push_in_order(s, &order);
                    offer_lay(s, p, slot, 2, true);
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
            hornero_moved_onto(pl, to, col);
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
        (PFrame::TradeGive { p, h }, Step::Food(fd)) => {
            spend(s, p, fd, h);
            push(s, PFrame::TradeGet { p, gave: fd });
        }
        (PFrame::TradeGet { p, .. }, Step::Food(fd)) => gain(s, p, fd, 1),
        (PFrame::ChooseFirst { mask, kind, .. }, Step::Seat(first)) => {
            let order: SmallVec<[Frame; 5]> = s
                .seats_from(first)
                .filter(|q| mask >> q.0 & 1 == 1)
                .map(|q| match kind {
                    FirstKind::Hum(k) => all_hum_frame(q, k),
                    _ => Frame::Power(fg(q, ANY_FOOD, true)),
                })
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
        (PFrame::OfferPink { q, slot, trig: PinkTrigger::Reset(m) }, Step::Yes) => {
            s.player_mut(q).pink_spent |= 1 << slot;
            let (h, c) = slot_of(slot);
            let pw = power_of(s.player(q).slot(h, c).card().expect("bird"));
            start_americas_pink(s, q, slot, pw, Some(m));
        }
        (PFrame::OfferPink { q, slot, .. }, Step::Yes) => start_pink(s, q, slot),
        (PFrame::OfferPink { .. }, Step::No) => {}
        (PFrame::OfferWhite { p, h, c }, Step::Yes) => {
            let card = s.player(p).slot(h, c as usize).card().expect("bird");
            match power_of(card) {
                Power::DraftPlayersPlusOne => {
                    let n = s.n() + 1;
                    push(s, PFrame::PoolDraw { p, left: n, min_id: 0 });
                }
                pw => oceania_white_yes(s, p, h, c as usize, pw),
            }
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
            let foods: SmallVec<[Food; 6]> =
                foods_in(s, mask).filter(|&f| s.player(q).food[f as usize] > 0).collect();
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
            note_cache(s, p);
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
            if let Some(Frame::Power(PFrame::TuckBehind { min_id, .. } | PFrame::AdjTuck { min_id, .. })) = s.stack.top_mut() {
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
                s.discard_all(rest);
            }
        }
        (PFrame::PayForPlay { p, h, .. }, st) => {
            let alone = payment_stands_alone(s, p, st);
            match st {
                Step::Food(f) => spend(s, p, f, h),
                Step::Card(cd) => {
                    let pl = s.player_mut(p);
                    pl.hand.remove(cd);
                    pl.hand_public.remove(cd);
                    s.discard_push(cd);
                }
                Step::Slot(bh, bc) => s.player_mut(p).slot_mut(bh, bc as usize).eggs -= 1,
                _ => panic!("bad payment {st:?}"),
            }
            // Paid: Stop only if no bird can be played after all, unless the
            // payment was worth making on its own (E15, E17): then the play
            // is an ordinary optional one.
            let src = if alone { PlaySrc::Extra(h) } else { PlaySrc::Paid(h, 0) };
            s.stack.push(Frame::PlayPick { p, src });
        }
        (PFrame::Sideways { p, h, c }, Step::Yes) => {
            let pl = s.player_mut(p);
            pl.slot_mut(h, c as usize).wide = true;
            hornero_moved_onto(pl, h, c as usize);
        }
        (PFrame::Sideways { .. }, Step::No) => {}
        (PFrame::BonusChoice { p, .. }, Step::Action(a)) => match a {
            1 => push(s, fg(p, ANY_FOOD, false)),
            2 => push(s, PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false, decline: Decline::IfHurt }),
            _ => s.stack.push(draw_cards(p, 1)),
        },
        (PFrame::TealHabitat { p }, Step::Habitat(h)) => push(s, PFrame::LayEach { p, h, min_c: 0, n: 0 }),
        (PFrame::LayEach { p, h, n, .. }, Step::Slot(_, c)) => {
            add_egg(s, p, h, c as usize, 1);
            push(s, PFrame::LayEach { p, h, min_c: c + 1, n: n + 1 });
        }
        (PFrame::LayEach { .. }, Step::Stop) => {}
        (PFrame::DiscardTuck { p, slot, mask, left, n, .. }, Step::Food(f)) => {
            spend(s, p, f, slot_of(slot).0);
            if left > 1 {
                push(s, PFrame::DiscardTuck { p, slot, mask, left: left - 1, min: f as u8, n: n + 1 });
            } else {
                discard_tuck_finish(s, p, slot, n + 1);
            }
        }
        (PFrame::DiscardTuck { p, slot, n, .. }, Step::Stop) => discard_tuck_finish(s, p, slot, n),
        (pf, st) => oceania_apply(s, pf, st),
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
        s.discard_all(rest);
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
        fed(s, p, food);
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
    if let Some(done) = oceania_settle(s, pf) {
        return done;
    }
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
                    pf => oceania_empty(s, pf),
                }
                true
            } else {
                false
            }
        }
    }
}

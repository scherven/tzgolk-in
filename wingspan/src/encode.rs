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
//! counts every player knows (hand sizes, deck size, bonus card counts, cards
//! held aside or drawn), which `determinize` preserves. Opponents' private
//! knowledge (`seen`, `setup_food`, `bonus_seen`) is never read.
//! `tests/encode.rs` checks that a state and its determinizations encode
//! identically, with every implemented expansion.
//!
//! **Seats are rotated**: relative seat 0 is the perspective player, 1 the
//! next seat clockwise, and so on. Values, scores and `Step::Seat` policy ids
//! (`rel_action_id`) use the same rotation.
//!
//! **The pending work is encoded** (`ctx` section): the kind of the top frame
//! and every one of its parameters (the same step ids mean different things
//! in different frames), plus a count of the kinds of the frames below it.
//!
//! **New variants break the build.** `describe` (frames), `goal_kind`,
//! `color_idx`, `nest_idx` and every sub-enum of a frame (`PlaySrc`,
//! `DrawDest`, `PinkTrigger`, ...) are matched exhaustively with no `_` arm,
//! so an expansion that adds a frame, a power sub-mode or a goal cannot
//! compile until it says how the encoder represents it. Adding one changes the
//! layout's meaning: bump `ENCODER_VERSION` (TRAINING.md §0).

use crate::data::powers::{HumKind, OtherKind, PerDiscard, PlayPayment, RevealThen, TuckBenefit};
use crate::cardset::BonusSet;
use crate::power::promos::{LookKind, ResetKind, TopKind, XFrame};
use crate::hum::{HFrame, HumMode};
use crate::data::{bird, BonusCount, Goal, Nest, PowerColor, BONUS_CARDS, BONUS_FLAG_NAMES, N_BONUS};
use crate::determinize::view;
use crate::frame::*;
use crate::ids::*;
use crate::power::{
    slot_of, AllMode, Decline, DrawnMode, EggCond, EggThen, FirstKind, GainMode, PFrame, PinkTrigger, TrayKind,
};
use crate::score;
use crate::state::*;

/// Bumped whenever the meaning of any feature changes. Stored in shards and in
/// exported nets; a mismatch is refused rather than silently misread.
///
/// 1: core engine. 2: European + Oceania (all frames, goals, nectar, sideways
/// birds, cubes per row, held-aside/drawn zones, set config, stack kinds).
/// 3: Asia (its frames and sub-modes, dice rolls, copied bonus cards, eggs
/// laid / food from the feeder this turn, Verditer state, 8 play sources).
/// 4: P_COPYPTS counts a copied Visionary Leader with the true (public) hand
/// size, not the view's visible cards.
/// 5: Americas: hummingbird frames and steps (garden spaces, track groups),
/// the garden / mats / track / Hornero eggs / reset windows, hummingbird
/// card sections, its goals and power frames; 256 frame kinds.
/// 6: promo packs: their power frames (`XFrame`, kinds from `PX0`), play
/// sources, triggers, rolls and reveals; known deck-top and discard-top
/// cards, shared and given bonus cards, cached goal tiles, promo pink
/// windows; 320 frame kinds.
pub const ENCODER_VERSION: u32 = 6;

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

/// Goal kinds (`goal_kind`), with room for later expansions.
pub const N_GOAL_KINDS: usize = 64;
/// Frame kinds (`frame_kind`): top-level frames 0..`PF0`, power frames from
/// `PF0`. Room for later expansions.
pub const N_FRAME_KINDS: usize = 320;
/// First kind id of a `PFrame`.
pub const PF0: usize = 64;
/// First kind of the promo power frames (`XFrame`).
pub const PX0: usize = 200;
/// Sub-variant one-hots (`Ctx::mode`, `mode2`).
pub const N_MODES: usize = 16;
const N_FLAGS: usize = BONUS_FLAG_NAMES.len();
/// `Config::sets` bits encoded (one per `data::Set`).
const N_SET_BITS: usize = 16;

// Global block.
const G_ROUND: usize = 0; // 5
const G_TURNS: usize = G_ROUND + 5; // 1
const G_NPLAY: usize = G_TURNS + 1; // 4 (2..5 players)
const G_FIRST: usize = G_NPLAY + 4; // 5 rel seats
const G_ACTIVE: usize = G_FIRST + 5; // 5
const G_GOALS: usize = G_ACTIVE + 5; // 4 x N_GOAL_KINDS
const G_GOALFOOD: usize = G_GOALS + 4 * N_GOAL_KINDS; // 4 x 6: food mask of a FoodInCost goal
const G_BLUE: usize = G_GOALFOOD + 4 * N_FOOD; // 1
const G_FEEDER: usize = G_BLUE + 1; // N_FACES
const G_OUTSIDE: usize = G_FEEDER + N_FACES; // 1
const G_UNIFORM: usize = G_OUTSIDE + 1; // 1
const G_DECK: usize = G_UNIFORM + 1; // 1
const G_DISCARD: usize = G_DECK + 1; // 1
const G_BDECK: usize = G_DISCARD + 1; // 1
const G_EOT: usize = G_BDECK + 1; // 1
const G_RODENT: usize = G_EOT + 1; // 1
const G_DEPTH: usize = G_RODENT + 1; // 1
const G_SETS: usize = G_DEPTH + 1; // N_SET_BITS
const G_LIMBO: usize = G_SETS + N_SET_BITS; // 1: cards in limbo (count)
const G_ASIDE: usize = G_LIMBO + 1; // 1: cards held aside (count)
const G_ASIDEKEEPS: usize = G_ASIDE + 1; // 1
const G_DRAWN: usize = G_ASIDEKEEPS + 1; // 1: cards drawn for a choice (count)
const G_DRAWNOWNER: usize = G_DRAWN + 1; // 5 rel seats
const G_HELDPUB: usize = G_DRAWNOWNER + 5; // 1
const G_GAINED: usize = G_HELDPUB + 1; // 6: food types gained this turn
const G_PENDTUCK: usize = G_GAINED + N_FOOD; // 5 rel seats
const G_PENDNECTAR: usize = G_PENDTUCK + 5; // 5 rel seats
const G_ROUNDEND: usize = G_PENDNECTAR + 5; // 1
const G_GAMEEND: usize = G_ROUNDEND + 1; // 1
const G_OVER: usize = G_GAMEEND + 1; // 1
const G_TUCKLOST: usize = G_OVER + 1; // 1
const G_BLIMBO: usize = G_TUCKLOST + 1; // 1: bonus cards held aside (count)
const G_BDISCARD: usize = G_BLIMBO + 1; // 1
const G_OCEANIA: usize = G_BDISCARD + 1; // 1: nectar, Oceania dice and mat
const G_LAID: usize = G_OCEANIA + 1; // 15: active player's slots with an egg laid this turn (Asia)
const G_FED: usize = G_LAID + 15; // 6: food types the active player took from the feeder this turn
const G_VERDITER: usize = G_FED + N_FOOD; // 2: Verditer Flycatcher waiting / done this turn
const G_AMERICAS: usize = G_VERDITER + 2; // 1: hummingbirds in play
const G_HUMDECK: usize = G_AMERICAS + 1; // 1: hummingbird deck size
const G_HUMDISC: usize = G_HUMDECK + 1; // 1: hummingbird discard size
const G_GARDEN: usize = G_HUMDISC + 1; // 5: cards per garden stack
const G_PENDRESET: usize = G_GARDEN + 5; // 5 rel seats: reset windows pending
const G_RESETFOODS: usize = G_PENDRESET + 5; // 6: foods those resets showed
const G_GIFT: usize = G_RESETFOODS + N_FOOD; // 1: Yellow Warbler cards given (count)
const G_DECKTOP: usize = G_GIFT + 1; // 1: known cards on top of the deck (count)
const G_DTOPKNOWN: usize = G_DECKTOP + 1; // 1: the discard pile's top is known
const G_SHARED: usize = G_DTOPKNOWN + 1; // 1: shared bonus cards (count)
const G_PROMOPEND: usize = G_SHARED + 1; // 4: cache / seed / inv / bonus windows pending
const G_UPGRADE: usize = G_PROMOPEND + 4; // 8: upgrade bits pending
const G_GOALTAKEN: usize = G_UPGRADE + 8; // 4: rounds whose goal tile was cached
const G_PREDWINS: usize = G_GOALTAKEN + 4; // 1: predator successes (mod 16)
const G_W: usize = G_PREDWINS + 1;

// Per-seat block (5 relative seats).
const P_FOOD: usize = 0; // 6
const P_HAND: usize = P_FOOD + N_FOOD; // 1
const P_HANDPUB: usize = P_HAND + 1; // 1
const P_BONUS: usize = P_HANDPUB + 1; // 1
const P_CUBES: usize = P_BONUS + 1; // 1
const P_ROWS: usize = P_CUBES + 1; // 3 birds per row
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
const P_SPACES: usize = P_PUBSCORE + 1; // 3: spaces covered per row (sideways = 2)
const P_WIDE: usize = P_SPACES + 3; // 1: sideways birds
const P_CUBESON: usize = P_WIDE + 1; // 4: cubes on play / forest / grassland / wetland
const P_SPENT: usize = P_CUBESON + 4; // 3: spent nectar per habitat
const P_NECTARPTS: usize = P_SPENT + 3; // 1: nectar majority points now
const P_EOTPINK: usize = P_NECTARPTS + 1; // 1
const P_CACHEDF: usize = P_EOTPINK + 1; // 6: cached food by type
const P_BONUSPUB: usize = P_CACHEDF + N_FOOD; // 1: publicly known bonus cards
const P_COPIED: usize = P_BONUSPUB + 1; // 1: bonus cards copied from a neighbour (Asia)
const P_COPYPTS: usize = P_COPIED + 1; // 1: their points now
const P_HUMS: usize = P_COPYPTS + 1; // 3: a hummingbird on each habitat's space (Americas)
const P_TRACK: usize = P_HUMS + 3; // 5: space of each group's token
const P_TRACKPTS: usize = P_TRACK + 5; // 1: track points + 15
const P_ICONS: usize = P_TRACKPTS + 1; // 5 x 9: [hummingbird] spaces of each column
const P_HUMRET: usize = P_ICONS + 5 * 9; // 1: hummingbirds returned this turn
const P_HORNERO: usize = P_HUMRET + 1; // 3: Hornero eggs per habitat (on the first empty space)
const P_W: usize = P_HORNERO + 3;

// Per-slot block (5 rel seats x 15 slots; slot = habitat * 5 + bird index).
const S_OCC: usize = 0;
const S_EGGS: usize = 1;
const S_ROOM: usize = 2;
const S_CACHED: usize = 3;
const S_TUCKED: usize = 4;
const S_WIDE: usize = 5;
/// The first mat space the bird covers (differs from its index after a
/// sideways bird).
const S_SPACE: usize = 6;
/// A cached goal tile (Daurian Jackdaw).
const S_GOALTILE: usize = 7;
const S_W: usize = 8;

// Own private block.
const O_BONUSPTS: usize = 0; // N_BONUS_IDS: points this bonus card scores now
const O_BONUSCNT: usize = O_BONUSPTS + N_BONUS_IDS; // N_BONUS_IDS: its count
const O_HANDHAB: usize = O_BONUSCNT + N_BONUS_IDS; // 3: hand birds living in h
const O_PLAYABLE: usize = O_HANDHAB + 3; // 3: hand birds playable into h now
const O_HANDCOST: usize = O_PLAYABLE + 3; // 6: food icons across the hand
const O_HANDPTS: usize = O_HANDCOST + N_FOOD; // 1
const O_SETUPFOOD: usize = O_HANDPTS + 1; // 6
const O_BONUSSCORE: usize = O_SETUPFOOD + N_FOOD; // 1: total bonus points now
const O_HANDWILD: usize = O_BONUSSCORE + 1; // 1: wild icons across the hand
const O_W: usize = O_HANDWILD + 1;

// Decision context: the top frame (see `Ctx`), then the frames below it.
const C_KIND: usize = 0; // N_FRAME_KINDS
const C_SEAT: usize = C_KIND + N_FRAME_KINDS; // 5
const C_SEAT2: usize = C_SEAT + 5; // 5
const C_SEATMASK: usize = C_SEAT2 + 5; // 5
const C_LEFT: usize = C_SEATMASK + 5; // 1
const C_MIN: usize = C_LEFT + 1; // 1
const C_N: usize = C_MIN + 1; // 1
const C_K: usize = C_N + 1; // 1
const C_MINID: usize = C_K + 1; // 1 (id / 4)
const C_MINSLOT: usize = C_MINID + 1; // 16 (one-hot, 15 = none)
const C_SLOT: usize = C_MINSLOT + 16; // 15
const C_SLOT2: usize = C_SLOT + 15; // 15
const C_SLOTS: usize = C_SLOT2 + 15; // 15
const C_HAB: usize = C_SLOTS + 15; // 3
const C_HABS: usize = C_HAB + 3; // 3
const C_FOOD: usize = C_HABS + 3; // 6
const C_FOOD2: usize = C_FOOD + N_FOOD; // 6
const C_FOOD3: usize = C_FOOD2 + N_FOOD; // 6
const C_MASK: usize = C_FOOD3 + N_FOOD; // 6
const C_NESTS: usize = C_MASK + N_FOOD; // 6
const C_BITS: usize = C_NESTS + 6; // 8
const C_PAID: usize = C_BITS + 8; // 6
const C_FLAGS: usize = C_PAID + N_FOOD; // 8
const C_MODE: usize = C_FLAGS + 8; // N_MODES
const C_MODE2: usize = C_MODE + N_MODES; // N_MODES
const C_SRC: usize = C_MODE2 + N_MODES; // 12 PlaySrc kinds
const C_SRCHAB: usize = C_SRC + 12; // 3
const C_SRCDISC: usize = C_SRCHAB + 3; // 1: egg discount
const C_SRCNOEGG: usize = C_SRCDISC + 1; // 1: egg cost ignored
const C_WING: usize = C_SRCNOEGG + 1; // 1: wingspan threshold / 2
const C_SRCCOL: usize = C_WING + 1; // 1: the column of a "this column" play
const C_MOVERREL: usize = C_SRCCOL + 1; // 5
const C_STACK: usize = C_MOVERREL + 5; // N_FRAME_KINDS: kinds of the frames below the top
const C_W: usize = C_STACK + N_FRAME_KINDS;

pub const OFF_GLOBAL: usize = 0;
pub const OFF_SEATS: usize = OFF_GLOBAL + G_W;
pub const OFF_SLOTS: usize = OFF_SEATS + MAX_PLAYERS * P_W;
pub const OFF_OWN: usize = OFF_SLOTS + MAX_PLAYERS * 15 * S_W;
pub const OFF_CTX: usize = OFF_OWN + O_W;
pub const D_USED: usize = OFF_CTX + C_W;
/// The observer's committed plan (crate::plan), one-hot, in the zero tail:
/// a state with no plan encodes exactly as before (old nets unaffected).
pub const OFF_PLAN: usize = D_USED;
/// Dense width, rounded up to a multiple of 8 (the tail is zero unless a plan is set).
pub const D_DENSE: usize = (D_USED + 7) / 8 * 8;

// Card sections: each is `N_CARD_IDS` rows (bird ids) or `N_BONUS_IDS` rows.
pub const SEC_TRAY: usize = 0;
pub const SEC_HAND: usize = 1;
/// Publicly known cards in relative seat r's hand, r = 1..4.
pub const SEC_OPP_PUBLIC: usize = 2; // 4 sections
pub const SEC_DISCARD: usize = 6;
/// Cards in limbo this seat can see (the Oystercatcher pool, ...).
pub const SEC_LIMBO: usize = 7;
/// The card named by the pending decision (the bird being played, the bird
/// whose power it is, ...).
pub const SEC_CTX: usize = 8;
/// Own setup discards already chosen and other cards only this seat knows
/// (`Player::seen`).
pub const SEC_SEEN: usize = 9;
/// Bird on relative seat r's mat in habitat h: section 10 + r*3 + h.
pub const SEC_MAT: usize = 10; // 15 sections
/// Cards held aside this seat can see (`GameState::aside`, §EU-3.5).
pub const SEC_ASIDE: usize = SEC_MAT + MAX_PLAYERS * 3;
/// Cards drawn for a keep/tuck/give choice this seat can see (`GameState::drawn`).
pub const SEC_DRAWN: usize = SEC_ASIDE + 1;
/// Known cards on top of the deck this seat can see (promo, §PR-2.2).
pub const SEC_DECKTOP: usize = SEC_DRAWN + 1;
/// The known top card of the discard pile (§PR-2.4).
pub const SEC_DTOP: usize = SEC_DECKTOP + 1;
pub const N_BIRD_SECS: usize = SEC_DTOP + 1;
/// Own bonus cards (bonus ids).
pub const BSEC_OWN: usize = 0;
/// Bonus cards held aside that this seat has seen (keep-one choices).
pub const BSEC_ASIDE: usize = 1;
/// The bonus discard pile (face up; Wrybill takes from it, §OC-7.6).
pub const BSEC_DISCARD: usize = 2;
/// Publicly known bonus cards of relative seat r, r = 1..4 (`bonus_public`).
pub const BSEC_OPP: usize = 3; // 4 sections
/// Bonus cards relative seat r copies at game end (Greater Adjutant, Indian
/// Vulture, RULES-ASIA §AS-3.8): section `BSEC_COPY + r`.
pub const BSEC_COPY: usize = BSEC_OPP + MAX_PLAYERS - 1; // 5 sections
/// Bonus cards every player scores (Lesser Prairie-Chicken, §PR-3.1).
pub const BSEC_SHARED: usize = BSEC_COPY + MAX_PLAYERS;
/// Bonus cards this seat gave away, still in another hand (§PR-3.4).
pub const BSEC_GAVE: usize = BSEC_SHARED + 1;
pub const N_BONUS_SECS: usize = BSEC_GAVE + 1;
/// Hummingbird card sections (Americas; `N_HUM` rows each): garden stack
/// tops, covered garden cards, relative seat r's space in habitat h
/// (`HSEC_MAT + r*3 + h`), the discard pile, cards being looked at (Bat
/// Falcon), and the ones this seat returned this turn.
pub const HSEC_TOP: usize = 0;
pub const HSEC_UNDER: usize = 1;
pub const HSEC_MAT: usize = 2;
pub const HSEC_DISCARD: usize = HSEC_MAT + MAX_PLAYERS * 3;
pub const HSEC_LIMBO: usize = HSEC_DISCARD + 1;
pub const HSEC_RETURNED: usize = HSEC_LIMBO + 1;
pub const N_HUM_SECS: usize = HSEC_RETURNED + 1;
pub const N_CARD_ROWS: usize =
    N_BIRD_SECS * N_CARD_IDS + N_BONUS_SECS * N_BONUS_IDS + N_HUM_SECS * crate::data::N_HUM;
/// Most card entries one observation can hold. A full discard pile with every
/// set in play could exceed it; the discard pile is then truncated (it is the
/// least decision-relevant section) and `Obs::truncated` says so.
pub const CARD_CAP: usize = 384;
pub const CARD_PAD: u16 = u16::MAX;

const _: () = assert!(N_CARD_ROWS < CARD_PAD as usize, "card rows must fit in u16");
const _: () = assert!(PF0 + 136 <= PX0 && PX0 + 80 <= N_FRAME_KINDS);

const fn bird_row(sec: usize, c: u16) -> u16 {
    (sec * N_CARD_IDS + c as usize) as u16
}
const fn bonus_row(sec: usize, b: u8) -> u16 {
    (N_BIRD_SECS * N_CARD_IDS + sec * N_BONUS_IDS + b as usize) as u16
}
const fn hum_row(sec: usize, id: u8) -> u16 {
    (N_BIRD_SECS * N_CARD_IDS + N_BONUS_SECS * N_BONUS_IDS + sec * crate::data::N_HUM + id as usize) as u16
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
    let g = OFF_GLOBAL;
    set(g + G_TURNS, 1.0 / 8.0);
    for f in 0..N_FACES {
        set(g + G_FEEDER + f, 1.0 / 5.0);
    }
    set(g + G_OUTSIDE, 1.0 / 5.0);
    set(g + G_DECK, 1.0 / 100.0);
    set(g + G_DISCARD, 1.0 / 100.0);
    set(g + G_BDECK, 1.0 / 26.0);
    set(g + G_DEPTH, 1.0 / 16.0);
    set(g + G_LIMBO, 1.0 / 4.0);
    set(g + G_ASIDE, 1.0 / 4.0);
    set(g + G_DRAWN, 1.0 / 4.0);
    set(g + G_HELDPUB, 1.0 / 4.0);
    set(g + G_TUCKLOST, 1.0 / 4.0);
    set(g + G_BLIMBO, 1.0 / 4.0);
    set(g + G_BDISCARD, 1.0 / 16.0);
    set(g + G_HUMDECK, 1.0 / 40.0);
    set(g + G_HUMDISC, 1.0 / 40.0);
    for k in 0..5 {
        set(g + G_GARDEN + k, 1.0 / 4.0);
    }
    for r in 0..MAX_PLAYERS {
        let b = OFF_SEATS + r * P_W;
        for f in 0..N_FOOD {
            set(b + P_FOOD + f, 1.0 / 4.0);
            set(b + P_CACHEDF + f, 1.0 / 4.0);
        }
        set(b + P_HAND, 1.0 / 8.0);
        set(b + P_HANDPUB, 1.0 / 4.0);
        set(b + P_BONUS, 1.0 / 3.0);
        set(b + P_CUBES, 1.0 / 8.0);
        for h in 0..3 {
            set(b + P_ROWS + h, 1.0 / 5.0);
            set(b + P_SPACES + h, 1.0 / 5.0);
            set(b + P_SPENT + h, 1.0 / 4.0);
        }
        for k in 0..4 {
            set(b + P_CUBESON + k, 1.0 / 4.0);
        }
        set(b + P_WIDE, 1.0 / 2.0);
        set(b + P_NECTARPTS, 1.0 / 8.0);
        set(b + P_EOTPINK, 1.0 / 2.0);
        set(b + P_BONUSPUB, 1.0 / 2.0);
        set(b + P_COPYPTS, 1.0 / 8.0);
        for k in 0..5 {
            set(b + P_TRACK + k, 1.0 / 8.0);
        }
        set(b + P_TRACKPTS, 1.0 / 32.0);
        set(b + P_HUMRET, 1.0 / 2.0);
        for k in 0..3 {
            set(b + P_HORNERO + k, 1.0 / 2.0);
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
            set(q + S_SPACE, 1.0 / 5.0);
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
    set(OFF_OWN + O_HANDWILD, 1.0 / 4.0);
    set(OFF_CTX + C_LEFT, 1.0 / 4.0);
    set(OFF_CTX + C_MIN, 1.0 / 4.0);
    set(OFF_CTX + C_N, 1.0 / 4.0);
    set(OFF_CTX + C_K, 1.0 / 4.0);
    set(OFF_CTX + C_MINID, 1.0 / 64.0);
    set(OFF_CTX + C_WING, 1.0 / 50.0);
    for k in 0..N_FRAME_KINDS {
        set(OFF_CTX + C_STACK + k, 1.0 / 2.0);
    }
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

/// Rotate a seat bitmask (bit = absolute seat) to relative seats.
fn rel_mask(mask: u8, me: Seat, n: u8) -> u8 {
    let mut m = 0u8;
    for q in 0..n {
        if mask >> q & 1 == 1 {
            m |= 1 << rel(Seat(q), me, n);
        }
    }
    m
}

// ---------------------------------------------------------------------------
// Exhaustive kind maps (a new variant must be given a place here)
// ---------------------------------------------------------------------------

/// One-hot index of a goal (`N_GOAL_KINDS` wide). `FoodInCost`'s mask goes to
/// a separate feature (`G_GOALFOOD`).
pub fn goal_kind(g: Goal) -> usize {
    match g {
        Goal::BirdsIn(h) => h as usize,
        Goal::EggsIn(h) => 3 + h as usize,
        Goal::EggsInNest(n) => 6 + nest_idx(n),
        Goal::NestBirdsWithEgg(n) => 12 + nest_idx(n),
        Goal::EggSets => 18,
        Goal::TotalBirds => 19,
        // European (§EU-5)
        Goal::FoodInSupply => 20,
        Goal::CardsInHand => 21,
        Goal::BirdsWorthOver4 => 22,
        Goal::BirdsNoEggs => 23,
        Goal::BirdsInOneRow => 24,
        Goal::FilledColumns => 25,
        Goal::BrownPowers => 26,
        Goal::WhiteOrNoPower => 27,
        Goal::BirdsWithTucked => 28,
        Goal::FoodCostOfPlayed => 29,
        // Oceania (§OC-5)
        Goal::CubesOnPlayBird => 30,
        Goal::BirdsWorthAtMost3 => 31,
        Goal::BeakLeft => 32,
        Goal::BeakRight => 33,
        Goal::FoodInCost(_) => 34,
        Goal::NoGoal => 35,
        // Americas (§AM-4)
        Goal::EvenPoints => 36,
        Goal::OddPoints => 37,
        Goal::DistinctPoints => 38,
        Goal::EggLimits => 39,
        Goal::HumPoints => 40,
        Goal::HumGroup(g) => 41 + g as usize,
    }
}

fn nest_idx(n: Nest) -> usize {
    match n {
        Nest::Platform => 0,
        Nest::Bowl => 1,
        Nest::Cavity => 2,
        Nest::Ground => 3,
        Nest::Wild => 4,
        Nest::NoNest => 5,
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

/// Parameters of a frame, in generic fields. Their meaning depends on the
/// kind (the network sees kind and fields together); `describe` documents
/// each mapping. Seats are absolute here and rotated when written.
#[derive(Default, Clone, Debug)]
pub struct Ctx {
    pub kind: usize,
    /// The frame's subject: the player whose action or power it is.
    pub seat: Option<Seat>,
    /// A second player (victim, recipient, next picker).
    pub seat2: Option<Seat>,
    /// A set of players (bit = absolute seat).
    pub seat_mask: u8,
    pub left: u32,
    pub min: u32,
    /// Done so far (eggs laid, cards tucked, cards paid, ...).
    pub n: u32,
    /// Another small count (round, column, depth, tray slot, ...).
    pub k: u32,
    pub min_id: u32,
    pub min_slot: Option<u8>,
    /// A mat slot (habitat * 5 + bird index) of `seat`: its bird is named in
    /// `SEC_CTX` unless `card` is set.
    pub slot: Option<u8>,
    /// A second slot of `seat` (excluded, adjacent-to).
    pub slot2: Option<u8>,
    pub slots: u16,
    pub hab: Option<Habitat>,
    pub habs: u8,
    pub food: Option<Food>,
    pub food2: Option<Food>,
    pub food3: Option<Food>,
    pub mask: u8,
    pub nests: u8,
    pub bits: u8,
    pub paid: [u8; N_FOOD],
    pub flags: [bool; 8],
    pub mode: Option<usize>,
    pub mode2: Option<usize>,
    pub src: Option<PlaySrc>,
    pub wing: Option<u16>,
    /// A card named by the frame (the bird being played).
    pub card: Option<u16>,
}

/// The kind id of a frame (`N_FRAME_KINDS` wide).
pub fn frame_kind(f: &Frame) -> usize {
    describe(f).kind
}

fn sl(h: Habitat, c: u8) -> u8 {
    (h as usize * ROW_LEN + c as usize) as u8
}
fn some_slot(x: u8) -> Option<u8> {
    ((x as usize) < 15).then_some(x)
}

fn tuck_benefit(c: &mut Ctx, t: Option<TuckBenefit>) {
    c.mode = Some(match t {
        None => 0,
        Some(TuckBenefit::Draw) => 1,
        Some(TuckBenefit::LayAny) => 2,
        Some(TuckBenefit::LayThis) => 3,
        Some(TuckBenefit::Gain(m)) => {
            c.mask = m;
            4
        }
        Some(TuckBenefit::DrawAtEndOfTurn) => 5,
        Some(TuckBenefit::AllGain(f)) => {
            c.food = Some(f);
            6
        }
        Some(TuckBenefit::Lay2ThisOthersLay1) => 7,
        Some(TuckBenefit::Feeder(m)) => {
            c.mask = m;
            8
        }
        Some(TuckBenefit::CopyRight) => 9,
        Some(TuckBenefit::EachGains) => 10,
        Some(TuckBenefit::DiscardTop) => 11,
    });
}

fn hunt_test(c: &mut Ctx, t: HuntTest) {
    c.mode2 = Some(match t {
        HuntTest::Below(w) => {
            c.wing = Some(w);
            0
        }
        HuntTest::Over(w) => {
            c.wing = Some(w);
            1
        }
        HuntTest::LivesIn(h) => {
            c.hab = Some(h);
            2
        }
        HuntTest::CostHas(m) => {
            c.mask = m;
            3
        }
    });
}

/// Every parameter of a frame (no state needed). Flag positions are listed per
/// frame; 0 is always "may stop" where a frame has it.
pub fn describe(f: &Frame) -> Ctx {
    let mut c = Ctx::default();
    match *f {
        // ---- chance -------------------------------------------------------
        Frame::PickGoal { round } => {
            c.kind = 0;
            c.k = round as u32;
        }
        Frame::PickFirst => c.kind = 1,
        Frame::RollFeeder => c.kind = 2,
        Frame::DrawDeck { dest } => {
            c.kind = 3;
            c.mode = Some(match dest {
                DrawDest::Hand(q) => {
                    c.seat = Some(q);
                    0
                }
                DrawDest::Tray(k) => {
                    c.k = k as u32;
                    1
                }
                DrawDest::Deal(q) => {
                    c.seat = Some(q);
                    2
                }
                DrawDest::Tuck { p, slot } => {
                    c.seat = Some(p);
                    c.slot = some_slot(slot);
                    3
                }
                DrawDest::Hunt { p, slot, below } => {
                    c.seat = Some(p);
                    c.slot = some_slot(slot);
                    c.wing = Some(below);
                    4
                }
                DrawDest::Pool => 5,
                DrawDest::Aside(q) => {
                    c.seat = Some(q);
                    6
                }
                DrawDest::Drawn(q) => {
                    c.seat = Some(q);
                    7
                }
                DrawDest::HuntX { p, slot, test, cache } => {
                    c.seat = Some(p);
                    c.slot = some_slot(slot);
                    c.food = cache;
                    hunt_test(&mut c, test);
                    8
                }
                DrawDest::Penguin { p, slot } => {
                    c.seat = Some(p);
                    c.slot = some_slot(slot);
                    9
                }
                DrawDest::Owl { p, slot } => {
                    c.seat = Some(p);
                    c.slot = some_slot(slot);
                    10
                }
                DrawDest::KeepIf { p, test } => {
                    c.seat = Some(p);
                    hunt_test(&mut c, test);
                    11
                }
                DrawDest::Reveal { p, slot, kind } => {
                    c.seat = Some(p);
                    c.slot = some_slot(slot);
                    c.mode2 = Some(match kind {
                        RevealKind::Then(t) => match t {
                            RevealThen::GainCacheInv => 0,
                            RevealThen::GainInv => 1,
                            RevealThen::Fernbird => 2,
                            RevealThen::Beak => 3,
                            RevealThen::Copy => 4,
                        },
                        RevealKind::Count(f) => {
                            c.food = Some(f);
                            5
                        }
                        RevealKind::Nightjar(k) => {
                            c.n = k as u32;
                            6
                        }
                        RevealKind::Luck => 7,
                    });
                    12
                }
                DrawDest::CostSort { p, slot, mask, tuck_match } => {
                    c.seat = Some(p);
                    c.slot = some_slot(slot);
                    c.mask = mask;
                    c.flags[6] = tuck_match;
                    12
                }
            });
        }
        Frame::DrawBonus { p, to_limbo } => {
            c.kind = 4;
            c.seat = Some(p);
            c.flags[6] = to_limbo;
        }
        Frame::RollOutside { p, slot, food, effect } => {
            c.kind = 5;
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.food = Some(food);
            c.mode = Some(match effect {
                OutsideEffect::Cache1 => 0,
                OutsideEffect::LayEgg => 1,
                OutsideEffect::CacheEach => 2,
                OutsideEffect::GainCache => 3,
            });
        }
        Frame::DrawDiscard { p } => {
            c.kind = 6;
            c.seat = Some(p);
        }
        Frame::RevealTop => c.kind = 53,
        Frame::DiscardToPool => c.kind = 54,
        Frame::BonusDiscardDraw { p } => {
            c.kind = 55;
            c.seat = Some(p);
        }
        // ---- setup --------------------------------------------------------
        Frame::SetupDiscardBird { p, min_id } => {
            c.kind = 7;
            c.seat = Some(p);
            c.min_id = min_id as u32;
        }
        Frame::SetupDiscardFood { p, left, min } => {
            c.kind = 8;
            c.seat = Some(p);
            c.left = left as u32;
            c.min = min as u32;
        }
        Frame::SetupKeepBonus { p } => {
            c.kind = 9;
            c.seat = Some(p);
        }
        Frame::SetupDone => c.kind = 10,
        // ---- turn ---------------------------------------------------------
        Frame::TurnStart => c.kind = 11,
        Frame::ChooseAction => c.kind = 12,
        Frame::PlayPick { p, src } => {
            c.kind = 13;
            c.seat = Some(p);
            c.src = Some(src);
        }
        Frame::PlayHabitat { p, card, src } => {
            c.kind = 14;
            c.seat = Some(p);
            c.card = Some(card);
            c.src = Some(src);
        }
        Frame::PlayEggs { p, card, h, left, min_slot, src } => {
            c.kind = 15;
            c.seat = Some(p);
            c.card = Some(card);
            c.hab = Some(h);
            c.left = left as u32;
            c.min_slot = Some(min_slot);
            c.src = Some(src);
        }
        Frame::PlayCards { p, card, h, used, min_id, src } => {
            c.kind = 16;
            c.seat = Some(p);
            c.card = Some(card);
            c.hab = Some(h);
            c.n = used as u32;
            c.min_id = min_id as u32;
            c.src = Some(src);
        }
        Frame::PlayFood { p, card, h, paid, min, src, rodent_cards } => {
            c.kind = 17;
            c.seat = Some(p);
            c.card = Some(card);
            c.hab = Some(h);
            c.paid = paid;
            c.min = min as u32;
            c.src = Some(src);
            c.n = rodent_cards as u32;
        }
        Frame::PlaceBird { p, card, h, src, tuck } => {
            c.kind = 18;
            c.seat = Some(p);
            c.card = Some(card);
            c.hab = Some(h);
            c.src = Some(src);
            c.n = tuck as u32;
        }
        Frame::PlaceOnTop { p, card, h, c: col, src } => {
            c.kind = 19;
            c.seat = Some(p);
            c.card = Some(card);
            c.hab = Some(h);
            c.slot2 = some_slot(sl(h, col));
            c.src = Some(src);
        }
        Frame::TakeDice { p, left, action, stop } => {
            c.kind = 20;
            c.seat = Some(p);
            c.left = left as u32;
            c.flags[1] = action;
            c.flags[0] = stop;
        }
        Frame::FoodBonus { p } => {
            c.kind = 21;
            c.seat = Some(p);
        }
        Frame::LayEggs { p, left, min_slot, stop } => {
            c.kind = 22;
            c.seat = Some(p);
            c.left = left as u32;
            c.min_slot = Some(min_slot);
            c.flags[0] = stop;
        }
        Frame::EggBonus { p, min_slot } => {
            c.kind = 23;
            c.seat = Some(p);
            c.min_slot = Some(min_slot);
        }
        Frame::DrawCards { p, left, min_id, eot, stop, to } => {
            c.kind = 24;
            c.seat = Some(p);
            c.left = left as u32;
            c.min_id = min_id as u32;
            c.flags[2] = eot;
            c.flags[0] = stop;
            c.mode = Some(match to {
                DrawTo::Hand => 0,
                DrawTo::Aside => 1,
                DrawTo::Drawn => 2,
            });
        }
        Frame::CardBonus { p } => {
            c.kind = 25;
            c.seat = Some(p);
        }
        Frame::MatReset { p, row } => {
            c.kind = 26;
            c.seat = Some(p);
            c.hab = Some(row);
        }
        Frame::EggBonus2 { p, min_slot, left, min_pay } => {
            c.kind = 27;
            c.seat = Some(p);
            c.min_slot = Some(min_slot);
            c.left = left as u32;
            // Food index (< 6), then 6 + card id.
            if (min_pay as usize) < N_FOOD {
                c.min = min_pay as u32;
            } else {
                c.flags[6] = true;
                c.min_id = min_pay as u32 - N_FOOD as u32;
            }
        }
        Frame::ActivateRow { p, h, col } => {
            c.kind = 28;
            c.seat = Some(p);
            c.hab = Some(h);
            c.k = (col as i32 + 1).max(0) as u32;
        }
        Frame::OfferBrown { p, h, col } => {
            c.kind = 29;
            c.seat = Some(p);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
        }
        Frame::PinkAfterAction { action } => {
            c.kind = 30;
            c.mode = Some(match action {
                ActionKind::PlayBird => 0,
                ActionKind::GainFood => 1,
                ActionKind::LayEggs => 2,
                ActionKind::DrawCards => 3,
            });
        }
        Frame::PinkAfterPlay { h, card } => {
            c.kind = 31;
            c.hab = Some(h);
            c.card = Some(card);
        }
        Frame::AsideKeep { min_id } => {
            c.kind = 32;
            c.min_id = min_id as u32;
        }
        Frame::EndTurnDiscard { min_id } => {
            c.kind = 33;
            c.min_id = min_id as u32;
        }
        Frame::EndTurn => c.kind = 34,
        Frame::RoundEnd => c.kind = 35,
        Frame::TealPick { p, done } => {
            c.kind = 36;
            c.seat = Some(p);
            c.slots = done;
        }
        Frame::RoundEndScore => c.kind = 37,
        Frame::YellowPick { p, done } => {
            c.kind = 38;
            c.seat = Some(p);
            c.slots = done;
        }
        Frame::GameOver => c.kind = 39,
        Frame::PlaceReplace { p, card, h, c: col, src } => {
            c.kind = 40;
            c.seat = Some(p);
            c.card = Some(card);
            c.hab = Some(h);
            c.slot2 = some_slot(sl(h, col));
            c.src = Some(src);
        }
        Frame::RollDice { p, slot, n, mask, use_, k, got } => {
            c.kind = 41;
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = n as u32;
            c.mask = mask;
            c.k = k as u32;
            roll_use(&mut c, use_, got);
        }
        Frame::PlayIgnore { p, card, h, food } => {
            c.kind = 42;
            c.seat = Some(p);
            c.card = Some(card);
            c.hab = Some(h);
            c.food = Some(food);
        }
        // ---- Americas (RULES-AMERICAS) --------------------------------------
        Frame::DrawHum { dest } => {
            c.kind = 43;
            c.mode = Some(match dest {
                HumDest::Garden(k) => {
                    c.k = k as u32;
                    0
                }
                HumDest::Mat { p, h } => {
                    c.seat = Some(p);
                    c.hab = Some(h);
                    1
                }
                HumDest::Attract { p, h } => {
                    c.seat = Some(p);
                    c.hab = Some(h);
                    2
                }
                HumDest::Look { p } => {
                    c.seat = Some(p);
                    3
                }
            });
        }
        Frame::PickTrack { p } => {
            c.kind = 44;
            c.seat = Some(p);
        }
        Frame::Hum(hf) => describe_hum(&hf, &mut c),
        Frame::Power(pf) => describe_power(&pf, &mut c),
    }
    c
}

fn hum_mode(m: HumMode) -> usize {
    match m {
        HumMode::Any => 0,
        HumMode::Attract => 1,
        HumMode::Return => 2,
    }
}

/// Hummingbird frames: kinds 45..53. `bits` holds a group mask.
fn describe_hum(f: &HFrame, c: &mut Ctx) {
    match *f {
        HFrame::Setup { k } => {
            c.kind = 52;
            c.k = k as u32;
        }
        HFrame::RowAction { p, h } => {
            c.kind = 45;
            c.seat = Some(p);
            c.hab = Some(h);
        }
        HFrame::Pick { p, habs, mode, groups, decline, left } => {
            c.kind = 46;
            c.seat = Some(p);
            c.habs = habs;
            c.mode = Some(hum_mode(mode));
            c.bits = groups;
            c.flags[0] = decline;
            c.left = left as u32;
        }
        HFrame::Attract { p, h, groups, decline } => {
            c.kind = 47;
            c.seat = Some(p);
            c.hab = Some(h);
            c.bits = groups;
            c.flags[0] = decline;
        }
        HFrame::Return { p, h, decline } => {
            c.kind = 48;
            c.seat = Some(p);
            c.hab = Some(h);
            c.flags[0] = decline;
        }
        HFrame::Column { p, a, b } => {
            c.kind = 49;
            c.seat = Some(p);
            c.bits = 1 << a | 1 << b;
        }
        HFrame::Advance { p } => {
            c.kind = 50;
            c.seat = Some(p);
        }
        HFrame::Down { p, slot } => {
            c.kind = 51;
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
    }
}

/// A dice roll's purpose (`mode2`) and what it has kept so far (`n`, and the
/// cached foods in `paid`).
fn roll_use(c: &mut Ctx, u: RollUse, got: u16) {
    c.mode2 = Some(match u {
        RollUse::PushLuck => {
            for i in 0..3 {
                let f = (got >> (3 * i)) & 7;
                if f > 0 {
                    c.paid[f as usize - 1] += 1;
                    c.n += 1;
                }
            }
            0
        }
        RollUse::Cache1 => 1,
        RollUse::GainMayCache => 2,
        RollUse::GainShown => 3,
        RollUse::Opposite => 5,
        RollUse::Plover => 6,
        RollUse::CacheEach => 7,
        RollUse::Puffin => 8,
        RollUse::Rodents => {
            c.n = got as u32;
            4
        }
    });
}

fn describe_power(pf: &PFrame, c: &mut Ctx) {
    let k = |i: usize| PF0 + i;
    match *pf {
        PFrame::FeederGain { p, mask, slot, mode, decline, pred } => {
            c.kind = k(0);
            c.seat = Some(p);
            c.mask = mask;
            c.slot = some_slot(slot);
            c.flags[3] = decline;
            c.flags[5] = pred;
            c.mode = Some(match mode {
                GainMode::Normal => 0,
                GainMode::MayCache => 1,
                GainMode::Cache => 2,
                GainMode::CacheNoGain => 3,
                GainMode::Give => 4,
                GainMode::CacheShare => 5,
            });
        }
        PFrame::CacheChoice { p, slot, food } => {
            c.kind = k(1);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.food = Some(food);
        }
        PFrame::GainChoice { p, left, mask, min } => {
            c.kind = k(2);
            c.seat = Some(p);
            c.left = left as u32;
            c.mask = mask;
            c.min = min as u32;
        }
        PFrame::PickEgg { p, exclude, then } => {
            c.kind = k(3);
            c.seat = Some(p);
            c.slot2 = some_slot(exclude);
            c.mode = Some(match then {
                EggThen::Wild(n) => {
                    c.left = n as u32;
                    0
                }
                EggThen::Draw2 => 1,
                EggThen::Gain(f) => {
                    c.food = Some(f);
                    2
                }
            });
        }
        PFrame::LayNest { p, nests, exclude, second, decline } => {
            c.kind = k(4);
            c.seat = Some(p);
            c.nests = nests;
            c.slot2 = some_slot(exclude);
            c.flags[4] = second;
            c.mode = Some(match decline {
                Decline::Never => 0,
                Decline::IfHurt => 1,
                Decline::Always => 2,
            });
        }
        PFrame::TuckHand { p, slot, then, .. } => {
            c.kind = k(5);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            tuck_benefit(c, then);
        }
        PFrame::MoveBird { p, h, c: col } => {
            c.kind = k(6);
            c.seat = Some(p);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
        }
        PFrame::RepeatPick { p, h, c: col, predator } => {
            c.kind = k(7);
            c.seat = Some(p);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
            c.flags[5] = predator;
        }
        PFrame::TradeGive { p, h } => {
            c.kind = k(8);
            c.seat = Some(p);
            c.hab = Some(h);
        }
        PFrame::TradeGet { p, gave } => {
            c.kind = k(9);
            c.seat = Some(p);
            c.food = Some(gave);
        }
        PFrame::ChooseFirst { p, kind, mask } => {
            c.kind = k(10);
            c.seat = Some(p);
            c.seat_mask = mask;
            c.mode = Some(match kind {
                FirstKind::EachGains => 0,
                FirstKind::FewestGain => 1,
                FirstKind::Hum(HumKind::Attract) => 2,
                FirstKind::Hum(HumKind::Return) => 3,
                FirstKind::Hum(HumKind::Any) => 4,
            });
        }
        PFrame::GainAll { p, food } => {
            c.kind = k(11);
            c.seat = Some(p);
            c.food = Some(food);
        }
        PFrame::GainAllTake { p, food } => {
            c.kind = k(12);
            c.seat = Some(p);
            c.food = Some(food);
        }
        PFrame::PoolDraw { p, left, min_id } => {
            c.kind = k(13);
            c.seat = Some(p);
            c.left = left as u32;
            c.min_id = min_id as u32;
        }
        PFrame::PoolPick { owner, k: kk } => {
            c.kind = k(14);
            c.seat = Some(owner);
            c.k = kk as u32;
        }
        PFrame::BonusKeep { p } => {
            c.kind = k(15);
            c.seat = Some(p);
        }
        PFrame::OfferWhite { p, h, c: col } => {
            c.kind = k(16);
            c.seat = Some(p);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
        }
        PFrame::OfferPink { q, slot, trig } => {
            c.kind = k(17);
            c.seat = Some(q);
            c.slot = some_slot(slot);
            c.mode = Some(match trig {
                PinkTrigger::LayAction => 0,
                PinkTrigger::FoodAction => 1,
                PinkTrigger::Play(h) => {
                    c.hab = Some(h);
                    2
                }
                PinkTrigger::Predator => 3,
                PinkTrigger::Tuck => 4,
                PinkTrigger::Nectar => 5,
                PinkTrigger::Reset(m) => {
                    c.mask = m;
                    6
                }
                PinkTrigger::TuckOnTurn => 7,
                PinkTrigger::DrawAction => 8,
                PinkTrigger::PlayNoBrown => 9,
                PinkTrigger::Cache => 10,
                PinkTrigger::Upgrade(m) => {
                    c.bits = m;
                    11
                }
                PinkTrigger::Played(card) => {
                    c.card = Some(card);
                    12
                }
                PinkTrigger::Gain(f) => {
                    c.food2 = Some(f);
                    13
                }
                PinkTrigger::BonusDraw => 14,
                PinkTrigger::FlockTuck => 15,
            });
        }
        PFrame::PinkAuto { q, slot } => {
            c.kind = k(18);
            c.seat = Some(q);
            c.slot = some_slot(slot);
        }
        // ---- European ----------------------------------------------------
        PFrame::RemoveDie { p } => {
            c.kind = k(19);
            c.seat = Some(p);
        }
        PFrame::StealPick { p, mask, slot } => {
            c.kind = k(20);
            c.seat = Some(p);
            c.mask = mask;
            c.slot = some_slot(slot);
        }
        PFrame::StealFood { p, q, mask, slot } => {
            c.kind = k(21);
            c.seat = Some(p);
            c.seat2 = Some(q);
            c.mask = mask;
            c.slot = some_slot(slot);
        }
        PFrame::AllGainPick { p } => {
            c.kind = k(22);
            c.seat = Some(p);
        }
        PFrame::CacheOnBirds { p, h, min_c, left, n } => {
            c.kind = k(23);
            c.seat = Some(p);
            c.hab = Some(h);
            c.min_slot = Some(sl(h, min_c));
            c.left = left as u32;
            c.n = n as u32;
        }
        PFrame::TrayPick { p, habs } => {
            c.kind = k(24);
            c.seat = Some(p);
            c.habs = habs;
        }
        PFrame::TuckBehind { p, h, min_c, left, min_id, n, draw } => {
            c.kind = k(25);
            c.seat = Some(p);
            c.hab = Some(h);
            c.min_slot = Some(sl(h, min_c));
            c.left = left as u32;
            c.min_id = min_id as u32;
            c.n = n as u32;
            c.flags[6] = draw;
        }
        PFrame::TuckCardTo { p, slot, min_id } => {
            c.kind = k(26);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.min_id = min_id as u32;
        }
        PFrame::TuckSelf { p, slot, left, min_id, n } => {
            c.kind = k(27);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
        PFrame::DrawnPick { p, slot, tuck } => {
            c.kind = k(28);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.flags[6] = tuck;
        }
        PFrame::PayForPlay { p, pay, h } => {
            c.kind = k(29);
            c.seat = Some(p);
            c.hab = Some(h);
            c.mode = Some(match pay {
                PlayPayment::AnyFood => 0,
                PlayPayment::Card => 1,
                PlayPayment::Egg => 2,
            });
        }
        PFrame::Sideways { p, h, c: col } => {
            c.kind = k(30);
            c.seat = Some(p);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
        }
        PFrame::BonusChoice { p, opts } => {
            c.kind = k(31);
            c.seat = Some(p);
            c.bits = opts;
        }
        PFrame::TealHabitat { p } => {
            c.kind = k(32);
            c.seat = Some(p);
        }
        PFrame::LayEach { p, h, min_c, n } => {
            c.kind = k(33);
            c.seat = Some(p);
            c.hab = Some(h);
            c.min_slot = Some(sl(h, min_c));
            c.n = n as u32;
        }
        PFrame::DiscardTuck { p, slot, mask, left, min, n } => {
            c.kind = k(34);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mask = mask;
            c.left = left as u32;
            c.min = min as u32;
            c.n = n as u32;
        }
        // ---- Oceania ------------------------------------------------------
        PFrame::ChooseOther { p, slot, kind } => {
            c.kind = k(35);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mode = Some(match kind {
                OtherKind::BothGain(f) => {
                    c.food = Some(f);
                    0
                }
                OtherKind::LayDraw2 => 1,
                OtherKind::BothDrawDeck => 2,
                OtherKind::BothLay => 3,
                OtherKind::Galah => 4,
            });
        }
        PFrame::GainOrTrade { p, gain, give, get } => {
            c.kind = k(36);
            c.seat = Some(p);
            c.food = Some(gain);
            c.food2 = Some(give);
            c.food3 = Some(get);
        }
        PFrame::DiscardEach { p, slot, mask, left, min, n, per, zero_ok } => {
            c.kind = k(37);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mask = mask;
            c.left = left as u32;
            c.min = min as u32;
            c.n = n as u32;
            c.flags[6] = zero_ok;
            c.mode = Some(match per {
                PerDiscard::Nectar => 0,
                PerDiscard::LayThis => 1,
                PerDiscard::Draw => 2,
                PerDiscard::TuckDeck => 3,
                PerDiscard::Bonus => 4,
                PerDiscard::Bonus2 => 5,
                PerDiscard::TuckDeckDie => 6,
            });
        }
        PFrame::ShareAsk { p, food } => {
            c.kind = k(38);
            c.seat = Some(p);
            c.food = Some(food);
        }
        PFrame::GainAllX { p, slot, food, mode, pred } => {
            c.kind = k(39);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.food = Some(food);
            c.flags[5] = pred;
            c.mode = Some(match mode {
                AllMode::MayCache => 0,
                AllMode::Tuck => 1,
                AllMode::Share => 2,
            });
        }
        PFrame::ShareGive { p, food, left, min } => {
            c.kind = k(40);
            c.seat = Some(p);
            c.food = Some(food);
            c.left = left as u32;
            // The next recipient is a seat >= `min` (absolute; rotated below).
            c.seat2 = Some(Seat(min));
        }
        PFrame::ConvertTuck { p, slot, food, left, n } => {
            c.kind = k(41);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.food = Some(food);
            c.left = left as u32;
            c.n = n as u32;
        }
        PFrame::CacheSome { p, slot, food, left } => {
            c.kind = k(42);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.food = Some(food);
            c.left = left as u32;
        }
        PFrame::LapwingPick { p, got } => {
            c.kind = k(43);
            c.seat = Some(p);
            c.mask = got;
        }
        PFrame::DrawnChoose { p, slot, mode } => {
            c.kind = k(44);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mode = Some(match mode {
                DrawnMode::KeepGive => 0,
                DrawnMode::Living(h) => {
                    c.hab = Some(h);
                    1
                }
                DrawnMode::Any => 2,
            });
        }
        PFrame::HandOrTuck { p, slot } => {
            c.kind = k(45);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::GiveCard { p } => {
            c.kind = k(46);
            c.seat = Some(p);
        }
        PFrame::TrayPrep { p } => {
            c.kind = k(47);
            c.seat = Some(p);
        }
        PFrame::TrayNestPick { p, nests } => {
            c.kind = k(48);
            c.seat = Some(p);
            c.nests = nests;
        }
        PFrame::TrayTuck { p, slot, kind } => {
            c.kind = k(49);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mode = Some(match kind {
                TrayKind::Smallest => 0,
                TrayKind::Below(w) => {
                    c.wing = Some(w);
                    1
                }
                TrayKind::Any => 2,
                TrayKind::CostHas(m) => {
                    c.mask = m;
                    3
                }
            });
        }
        PFrame::EggsForTucksPick { p, slot, nests } => {
            c.kind = k(50);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.nests = nests;
        }
        PFrame::TuckSelfSeed { p, slot, left, min_id, n } => {
            c.kind = k(51);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
        PFrame::PredCheck { p, slot, food, before } => {
            c.kind = k(52);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.food = Some(food);
            c.k = before as u32;
        }
        PFrame::EggForWildOpt { p, h, mask } => {
            c.kind = k(53);
            c.seat = Some(p);
            c.hab = Some(h);
            c.mask = mask;
        }
        PFrame::LayWhere { p, cond } => {
            c.kind = k(54);
            c.seat = Some(p);
            c.mode = Some(match cond {
                EggCond::Adjacent(s2) => {
                    c.slot2 = some_slot(s2);
                    0
                }
                EggCond::Below(w) => {
                    c.wing = Some(w);
                    1
                }
                EggCond::Column(s2) => {
                    c.slot2 = some_slot(s2);
                    2
                }
                EggCond::Over { nests, below, over, exclude } => {
                    c.nests = nests;
                    c.wing = (below > 0).then_some(below);
                    c.left = over as u32;
                    c.slot2 = some_slot(exclude);
                    3
                }
                EggCond::NoEggs => 4,
                EggCond::RowOther(s2) => {
                    c.slot2 = some_slot(s2);
                    5
                }
                EggCond::Any => 6,
            });
        }
        PFrame::CopyPick { p, h, c: col, left, row, depth } => {
            c.kind = k(55);
            c.seat = Some(p);
            c.hab = Some(h);
            c.habs = 1 << row as u8;
            c.slot = some_slot(sl(h, col));
            c.flags[6] = left;
            c.k = depth as u32;
        }
        PFrame::GiveFood { p, slot, food } => {
            c.kind = k(56);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.food = Some(food);
        }
        PFrame::GiveNectarTo { p, slot } => {
            c.kind = k(57);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::ParrotChoice { p, slot } => {
            c.kind = k(58);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::BonusDiscard1 { p } => {
            c.kind = k(59);
            c.seat = Some(p);
        }
        PFrame::BonusKeepN { p, left, min } => {
            c.kind = k(60);
            c.seat = Some(p);
            c.left = left as u32;
            c.min_id = min as u32;
        }
        PFrame::BonusDiscardN { p, left, min } => {
            c.kind = k(61);
            c.seat = Some(p);
            c.left = left as u32;
            c.min_id = min as u32;
        }
        PFrame::BonusFromDiscard { p } => {
            c.kind = k(62);
            c.seat = Some(p);
        }
        PFrame::ForestEggs { p, left, min_slot } => {
            c.kind = k(63);
            c.seat = Some(p);
            c.left = left as u32;
            c.min_slot = Some(min_slot);
        }
        PFrame::CacheFromSupply { p, slot, mask, left, min } => {
            c.kind = k(64);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mask = mask;
            c.left = left as u32;
            c.min = min as u32;
        }
        // ---- partial benefits ----------------------------------------------
        PFrame::LaySome { p, slot, left, n, zero_ok } => {
            c.kind = k(65);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
            c.n = n as u32;
            c.flags[6] = zero_ok;
        }
        PFrame::LayPick { p, slots, n, zero_ok } => {
            c.kind = k(66);
            c.seat = Some(p);
            c.slots = slots;
            c.n = n as u32;
            c.flags[6] = zero_ok;
        }
        PFrame::SeedSource { p } => {
            c.kind = k(67);
            c.seat = Some(p);
        }
        // ---- Asia ---------------------------------------------------------
        PFrame::DicePick { p, slot, k: kk, picked, min, n, mask, use_, decline } => {
            c.kind = k(68);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = kk as u32;
            c.n = picked as u32;
            c.min = min as u32;
            c.k = n as u32;
            c.mask = mask;
            c.flags[3] = decline;
            roll_use(c, use_, 0);
        }
        PFrame::LuckMore { p, slot, n, mask, k: kk, got } => {
            c.kind = k(69);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = n as u32;
            c.mask = mask;
            c.k = kk as u32;
            roll_use(c, RollUse::PushLuck, got);
        }
        PFrame::OwlCheck { p, slot } => {
            c.kind = k(70);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::OwlMore { p, slot } => {
            c.kind = k(71);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::DrawnDeal { p, slot, stage, give, to } => {
            c.kind = k(72);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.k = stage as u32;
            c.flags[6] = give;
            if stage == 3 {
                c.seat2 = Some(to);
            }
        }
        PFrame::DrawnTuckN { p, slot, left, min_id } => {
            c.kind = k(73);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
            c.min_id = min_id as u32;
        }
        PFrame::ResourcePay { p, left, min_key } => {
            c.kind = k(74);
            c.seat = Some(p);
            c.left = left as u32;
            // Food index (< 6), egg slot (< 21), then 21 + card id.
            if min_key < 6 {
                c.min = min_key as u32;
            } else if min_key < 21 {
                c.min_slot = Some((min_key - 6) as u8);
            } else {
                c.flags[6] = true;
                c.min_id = min_key as u32 - 21;
            }
        }
        PFrame::CopyWhiteSeat { p, h, c: col } => {
            c.kind = k(75);
            c.seat = Some(p);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
        }
        PFrame::CopyWhitePick { p, h, c: col, q } => {
            c.kind = k(76);
            c.seat = Some(p);
            c.seat2 = Some(q);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
        }
        PFrame::BonusCopy { p, q, k: kk } => {
            c.kind = k(77);
            c.seat = Some(p);
            c.seat2 = Some(q);
            c.k = kk as u32;
        }
        PFrame::ScoreBonus { p, slot, swap } => {
            c.kind = k(78);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.flags[6] = swap;
        }
        PFrame::TailorNest { p } => {
            c.kind = k(79);
            c.seat = Some(p);
        }
        PFrame::TailorGroup { p, nest } => {
            c.kind = k(80);
            c.seat = Some(p);
            c.nests = 1 << nest;
        }
        PFrame::TrayDiscard { p, slot, predator, min_id, n, hit } => {
            c.kind = k(81);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.flags[5] = predator;
            c.flags[6] = hit;
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
        PFrame::RookPick { p, slot } => {
            c.kind = k(82);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::MuniaPick { p, slot } => {
            c.kind = k(83);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::CrowCache { p, slot } => {
            c.kind = k(84);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::MayTuck { p, slot } => {
            c.kind = k(85);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::CardForLay { p, slot } => {
            c.kind = k(86);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::GiveSeat { p, slot, lay } => {
            c.kind = k(87);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.flags[6] = lay;
        }
        PFrame::GiveHandCard { p, q, slot, lay } => {
            c.kind = k(88);
            c.seat = Some(p);
            c.seat2 = Some(q);
            c.slot = some_slot(slot);
            c.flags[6] = lay;
        }
        PFrame::EggForCard { p } => {
            c.kind = k(89);
            c.seat = Some(p);
        }
        PFrame::DiscardForEgg { p, food } => {
            c.kind = k(90);
            c.seat = Some(p);
            c.food = Some(food);
        }
        PFrame::CacheOpt { p, h, food } => {
            c.kind = k(91);
            c.seat = Some(p);
            c.hab = Some(h);
            c.food = Some(food);
        }
        PFrame::HornbillTuck { p, h, food } => {
            c.kind = k(92);
            c.seat = Some(p);
            c.hab = Some(h);
            c.food = Some(food);
        }
        PFrame::CardForFood { p, food } => {
            c.kind = k(93);
            c.seat = Some(p);
            c.food = Some(food);
        }
        PFrame::CacheGain { p, slot, left, cache_left, min, mask } => {
            c.kind = k(94);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
            c.k = cache_left as u32;
            c.min = min as u32;
            c.mask = mask;
        }
        PFrame::CacheSpread { p, slots, min, n } => {
            c.kind = k(95);
            c.seat = Some(p);
            c.slots = slots;
            c.min = min as u32;
            c.n = n as u32;
        }
        PFrame::BayOwlPick { p, slot, done } => {
            c.kind = k(96);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.slots = done;
        }
        PFrame::MoveFish { p, slot } => {
            c.kind = k(97);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::TuckUpTo { p, slot, left, min_id, n, need, then } => {
            c.kind = k(98);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
            c.min_id = min_id as u32;
            c.n = n as u32;
            c.k = need as u32;
            tuck_benefit(c, then);
        }
        PFrame::NeighborHabitat { p, h, c: col, left } => {
            c.kind = k(99);
            c.seat = Some(p);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
            c.flags[6] = left;
        }
        // ---- Americas (§AM-6) ----
        PFrame::CubeMove { p, h, c: col } => {
            c.kind = k(100);
            c.seat = Some(p);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
        }
        PFrame::RowPick { p, h, done } => {
            c.kind = k(101);
            c.seat = Some(p);
            c.hab = Some(h);
            c.slots = done;
        }
        PFrame::CopySeat { p, h, c: col, row, depth } => {
            c.kind = k(102);
            c.seat = Some(p);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
            c.habs = if row < 3 { 1 << row } else { 0b111 };
            c.k = depth as u32;
        }
        PFrame::CopyAt { p, h, c: col, q, row, depth } => {
            c.kind = k(103);
            c.seat = Some(p);
            c.seat2 = Some(q);
            c.hab = Some(h);
            c.slot = some_slot(sl(h, col));
            c.habs = if row < 3 { 1 << row } else { 0b111 };
            c.k = depth as u32;
        }
        PFrame::CacheAllTake { p, slot, mask } => {
            c.kind = k(104);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mask = mask;
        }
        PFrame::PotooAsk { p } => {
            c.kind = k(105);
            c.seat = Some(p);
        }
        PFrame::SeriemaTake { p, slot } => {
            c.kind = k(106);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::LimpkinPick { p, slot } => {
            c.kind = k(107);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::TuckSmall { p, slot, below } => {
            c.kind = k(108);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.wing = Some(below);
        }
        PFrame::GrackleStart { p, slot } => {
            c.kind = k(109);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::IbisPrep { p, slot } => {
            c.kind = k(110);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::ScreamerPick { p, slot } => {
            c.kind = k(111);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::CachedPick { p, slot } => {
            c.kind = k(112);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::CachedFood { p, slot, from } => {
            c.kind = k(113);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.slot2 = some_slot(from);
        }
        PFrame::FirewoodDir { p, slot } => {
            c.kind = k(114);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::FirewoodMove { p, slot, into, left, min_slot, n } => {
            c.kind = k(115);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.flags[6] = into;
            c.left = left as u32;
            c.min_slot = Some(min_slot);
            c.n = n as u32;
        }
        PFrame::PayForEgg { p, slot } => {
            c.kind = k(116);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::EggDraw { p, stage } => {
            c.kind = k(117);
            c.seat = Some(p);
            c.k = stage as u32;
        }
        PFrame::CardsForCards { p, left, min_id, n } => {
            c.kind = k(118);
            c.seat = Some(p);
            c.left = left as u32;
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
        PFrame::TrayLargest { p } => {
            c.kind = k(119);
            c.seat = Some(p);
        }
        PFrame::JacanaTake { p } => {
            c.kind = k(120);
            c.seat = Some(p);
        }
        PFrame::JacanaGive { p, k: tk, took } => {
            c.kind = k(121);
            c.seat = Some(p);
            c.k = tk as u32;
            c.card = Some(took);
        }
        PFrame::FoodPick { p, oilbird } => {
            c.kind = k(122);
            c.seat = Some(p);
            c.flags[6] = oilbird;
        }
        PFrame::GiveForTwo { p, food } => {
            c.kind = k(123);
            c.seat = Some(p);
            c.food = Some(food);
        }
        PFrame::DrawnTuckSome { p, slot, min_id } => {
            c.kind = k(124);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.min_id = min_id as u32;
        }
        PFrame::DrawnKeepN { p, owner, slot, left, min_id } => {
            c.kind = k(125);
            c.seat = Some(p);
            c.seat2 = Some(owner);
            // The owner's slot is only set for the owner's own keep.
            if p == owner {
                c.slot = some_slot(slot);
            }
            c.left = left as u32;
            c.min_id = min_id as u32;
        }
        PFrame::DrawnTuckOpt { p, slot } => {
            c.kind = k(126);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::WarblerKeep { q, owner } => {
            c.kind = k(127);
            c.seat = Some(q);
            c.seat2 = Some(owner);
        }
        PFrame::WarblerCollect { p } => {
            c.kind = k(128);
            c.seat = Some(p);
        }
        PFrame::WarblerFinal { p, left, min_id } => {
            c.kind = k(129);
            c.seat = Some(p);
            c.left = left as u32;
            c.min_id = min_id as u32;
        }
        PFrame::BatCheck { p, slot } => {
            c.kind = k(130);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        PFrame::BonusDraft { owner, k: kk } => {
            c.kind = k(131);
            c.seat = Some(owner);
            c.k = kk as u32;
        }
        PFrame::EggOrCard { p, slot, left } => {
            c.kind = k(132);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
        }
        PFrame::Promo(ref x) => describe_promo(x, c),
        PFrame::AdjTuck { p, slot, min_slot, min_id, n } => {
            c.kind = k(133);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.min_slot = Some(min_slot);
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
    }
}

/// The `C_SRC` index of a play source, its habitat and its egg discount.
fn src_parts(src: PlaySrc) -> (usize, Option<Habitat>, u8) {
    match src {
        PlaySrc::Action => (0, None, 0),
        PlaySrc::Extra(h) => (1, Some(h), 0),
        PlaySrc::Any => (2, None, 0),
        PlaySrc::ExtraDisc(h, d) => (3, Some(h), d),
        PlaySrc::AnyDisc(d) => (4, None, d),
        PlaySrc::Paid(h, d) => (5, Some(h), d),
        PlaySrc::Ignore(h, _) => (6, Some(h), 0),
        PlaySrc::ExtraFood(h, _) => (7, Some(h), 0),
        PlaySrc::Column(_) => (8, None, 0),
        PlaySrc::Plus(h, _, _) => (9, Some(h), 0),
        PlaySrc::Tray => (10, None, 0),
        PlaySrc::Drawn(..) => (11, None, 255),
    }
}

// ---------------------------------------------------------------------------
// The encoder
// ---------------------------------------------------------------------------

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
    let goals_placed = v.goal_tiles_used.count_ones() as usize;
    for r in 0..4 {
        if goals_placed > r {
            o.set(g + G_GOALS + r * N_GOAL_KINDS + goal_kind(v.goals[r]), 1);
            if let Goal::FoodInCost(m) = v.goals[r] {
                for f in 0..N_FOOD {
                    o.set(g + G_GOALFOOD + r * N_FOOD + f, (m >> f & 1) as u32);
                }
            }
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
    for b in 0..N_SET_BITS {
        o.set(g + G_SETS + b, (v.cfg.sets >> b & 1) as u32);
    }
    o.set(g + G_LIMBO, s.limbo.len());
    o.set(g + G_ASIDE, s.aside.len());
    o.set(g + G_ASIDEKEEPS, v.aside_keeps as u32);
    o.set(g + G_DRAWN, s.drawn.len());
    if !s.drawn.is_empty() {
        o.set(g + G_DRAWNOWNER + rel(v.drawn_owner, me, n), 1);
    }
    o.set(g + G_HELDPUB, v.held_public.len());
    for f in 0..N_FOOD {
        o.set(g + G_GAINED + f, (v.turn_gained >> f & 1) as u32);
    }
    let pt = rel_mask(v.pending_tuck, me, n);
    let pn = rel_mask(v.pending_nectar, me, n);
    for r in 0..MAX_PLAYERS {
        o.set(g + G_PENDTUCK + r, (pt >> r & 1) as u32);
        o.set(g + G_PENDNECTAR + r, (pn >> r & 1) as u32);
    }
    o.set(g + G_ROUNDEND, v.round_end as u32);
    o.set(g + G_GAMEEND, v.game_end as u32);
    o.set(g + G_OVER, v.over as u32);
    o.set(g + G_TUCKLOST, v.tucked_lost as u32);
    o.set(g + G_BLIMBO, s.bonus_limbo.len());
    o.set(g + G_BDISCARD, v.bonus_discard.len());
    o.set(g + G_OCEANIA, v.cfg.oceania() as u32);
    for i in 0..15 {
        o.set(g + G_LAID + i, (v.laid_turn >> i & 1) as u32);
    }
    for f in 0..N_FOOD {
        o.set(g + G_FED + f, (v.fed_turn >> f & 1) as u32);
    }
    if v.verditer > 0 {
        o.set(g + G_VERDITER + (v.verditer as usize - 1).min(1), 1);
    }
    // ---- Americas: hummingbirds (all public) --------------------------------
    o.set(g + G_AMERICAS, v.cfg.americas() as u32);
    o.set(g + G_HUMDECK, v.hum_deck.count_ones());
    o.set(g + G_HUMDISC, v.hum_discard.count_ones());
    let pr = rel_mask(v.pending_reset, me, n);
    for r in 0..MAX_PLAYERS {
        o.set(g + G_PENDRESET + r, (pr >> r & 1) as u32);
    }
    let rf = v.reset_foods.iter().fold(0u8, |m, &x| m | x);
    for f in 0..N_FOOD {
        o.set(g + G_RESETFOODS + f, (rf >> f & 1) as u32);
    }
    o.set(g + G_GIFT, s.gift.len());
    // ---- promo packs ----------------------------------------------------------
    o.set(g + G_DECKTOP, v.deck_top.iter().filter(|&&c| c != NO_BIRD).count() as u32);
    o.set(g + G_DTOPKNOWN, crate::power::discard_top(&v).is_some() as u32);
    o.set(g + G_SHARED, v.shared_bonus.len());
    for (i, m) in [v.pending_cache, v.pending_seed, v.pending_inv, v.pending_bonus].iter().enumerate() {
        o.set(g + G_PROMOPEND + i, (*m != 0) as u32);
    }
    for i in 0..8 {
        o.set(g + G_UPGRADE + i, (v.pending_upgrade >> i & 1) as u32);
    }
    for r in 0..4 {
        o.set(g + G_GOALTAKEN + r, (v.goal_taken >> r & 1) as u32);
    }
    o.set(g + G_PREDWINS, (v.pred_wins % 16) as u32);
    for k in 0..5 {
        o.set(g + G_GARDEN + k, v.garden[k].count_ones());
        let top = crate::hum::garden_top(&v, k);
        for i in 0..crate::data::N_HUM as u8 {
            if v.garden[k] >> i & 1 == 1 {
                o.cards.push(hum_row(if Some(i) == top { HSEC_TOP } else { HSEC_UNDER }, i));
            }
        }
    }
    for i in 0..crate::data::N_HUM as u8 {
        if v.hum_limbo >> i & 1 == 1 {
            o.cards.push(hum_row(HSEC_LIMBO, i));
        }
        if v.player(me).hum_returned >> i & 1 == 1 {
            o.cards.push(hum_row(HSEC_RETURNED, i));
        }
    }

    // ---- seats ------------------------------------------------------------
    let nectar_pts = score::nectar_points(&v);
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
            o.set(b + P_SPACES + h, pl.spaces_in(Habitat::from_index(h)) as u32);
            o.set(b + P_SPENT + h, pl.spent_nectar[h] as u32);
        }
        for k in 0..4 {
            o.set(b + P_CUBESON + k, pl.cubes_on[k] as u32);
        }
        o.set(b + P_NECTARPTS, nectar_pts[q.idx()]);
        o.set(b + P_EOTPINK, pl.eot_pink.count_ones());
        let mut eggs = 0;
        let mut room = 0;
        let mut cached = 0;
        let mut tucked = 0;
        let mut pts = 0;
        let mut wide = 0;
        for (h, c, slot) in pl.birds() {
            let bd = bird(CardId(slot.bird));
            eggs += slot.eggs as u32;
            let rm = bd.egg_limit.saturating_sub(slot.eggs) as u32;
            room += rm;
            cached += slot.cached_total();
            tucked += slot.tucked as u32;
            pts += bd.points as u32;
            wide += slot.wide as u32;
            for f in 0..N_FOOD {
                o.add(b + P_CACHEDF + f, slot.cached[f] as u32);
            }
            o.add(b + P_NESTS + nest_idx(bd.nest), 1);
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
            o.set(si + S_WIDE, slot.wide as u32);
            o.set(si + S_SPACE, pl.space_of(h, c) as u32);
            o.set(si + S_GOALTILE, slot.goal_tile as u32);
            o.cards.push(bird_row(SEC_MAT + r * 3 + h as usize, slot.bird));
        }
        o.set(b + P_EGGS, eggs);
        o.set(b + P_ROOM, room);
        o.set(b + P_CACHED, cached);
        o.set(b + P_TUCKED, tucked);
        o.set(b + P_BIRDPTS, pts);
        o.set(b + P_WIDE, wide);
        for k in 0..4 {
            o.set(b + P_GOALPTS + k, pl.goal_points[k] as u32);
            if goals_placed > k {
                let cnt = match v.goals[k] {
                    // The view holds only the visible hand cards; the size is public.
                    Goal::CardsInHand => tp.hand.len(),
                    goal => score::goal_count(pl, goal),
                };
                o.set(b + P_GOALCNT + k, cnt);
            }
        }
        o.set(b + P_PINK, pl.pink_spent.count_ones());
        let goals: u32 = pl.goal_points.iter().map(|&x| x as u32).sum();
        o.set(b + P_PUBSCORE, pts + eggs + cached + tucked + goals + nectar_pts[q.idx()]);
        // Bonus cards copied from a neighbour (public, §AS-3.8).
        for &bc in pl.copied.iter().filter(|&&b| b != NO_COPY) {
            o.add(b + P_COPIED, 1);
            o.cards.push(bonus_row(BSEC_COPY + r, bc));
        }
        // A copied "cards in hand" bonus (Visionary Leader) counts the true
        // hand size, which is public; the view holds only the visible cards.
        o.set(b + P_COPYPTS, score::copied_bonus_points_hand(pl, tp.hand.len()));
        // Hummingbirds and the track (Americas, public).
        for h in 0..3 {
            let x = pl.hum[h];
            if x != NO_HUM {
                o.set(b + P_HUMS + h, 1);
                o.cards.push(hum_row(HSEC_MAT + r * 3 + h, x));
            }
            if let Some((_, k)) = pl.hornero_at(Habitat::from_index(h)) {
                o.set(b + P_HORNERO + h, k as u32);
            }
        }
        if v.cfg.americas() {
            for gi in 0..5u8 {
                o.set(b + P_TRACK + gi as usize, pl.track[gi as usize] as u32);
                for pos in 0..9u8 {
                    o.set(b + P_ICONS + gi as usize * 9 + pos as usize, crate::data::track_icon(pl.track_side, gi, pos) as u32);
                }
            }
            o.set(b + P_TRACKPTS, (crate::hum::track_points(pl) + 15).max(0) as u32);
        }
        o.set(b + P_HUMRET, pl.hum_returned.count_ones());
        if r > 0 {
            for c in pl.hand_public.iter() {
                o.cards.push(bird_row(SEC_OPP_PUBLIC + r - 1, c.0));
            }
            // The view keeps only the bonus cards everyone knows (`bonus_public`).
            o.set(b + P_BONUSPUB, pl.bonus.len());
            for bc in pl.bonus.iter() {
                o.cards.push(bonus_row(BSEC_OPP + r - 1, bc.0));
            }
        } else {
            o.set(b + P_BONUSPUB, bonus_public_count(&v, q));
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
        o.add(OFF_OWN + O_HANDWILD, bd.cost.wild as u32);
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
                _ => score::bonus_count_in(&v, me_pl, b, true),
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

    // ---- public piles and held cards ---------------------------------------
    for c in v.tray_cards() {
        o.cards.push(bird_row(SEC_TRAY, c.0));
    }
    for c in v.limbo.iter() {
        o.cards.push(bird_row(SEC_LIMBO, c.0));
    }
    for c in v.aside.iter() {
        o.cards.push(bird_row(SEC_ASIDE, c.0));
    }
    for c in v.drawn.iter() {
        o.cards.push(bird_row(SEC_DRAWN, c.0));
    }
    // Yellow Warbler's given cards this seat can see: held for a choice too.
    for c in v.gift.iter() {
        o.cards.push(bird_row(SEC_DRAWN, c.0));
    }
    for b in v.bonus_discard.iter() {
        o.cards.push(bonus_row(BSEC_DISCARD, b.0));
    }
    for &c in v.deck_top.iter() {
        if c != NO_BIRD && c != TOP_HIDDEN {
            o.cards.push(bird_row(SEC_DECKTOP, c));
        }
    }
    if let Some(c) = crate::power::discard_top(&v) {
        o.cards.push(bird_row(SEC_DTOP, c.0));
    }
    for b in v.shared_bonus.iter() {
        o.cards.push(bonus_row(BSEC_SHARED, b.0));
    }
    for q in v.seats().filter(|&q| q != me) {
        for b in BonusSet(me_pl.gave_bonus.0 & v.player(q).bonus.0).iter() {
            o.cards.push(bonus_row(BSEC_GAVE, b.0));
        }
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
    for i in 0..crate::data::N_HUM as u8 {
        if v.hum_discard >> i & 1 == 1 {
            if o.cards.len() >= CARD_CAP {
                o.truncated = true;
                break;
            }
            o.cards.push(hum_row(HSEC_DISCARD, i));
        }
    }
    if o.cards.len() > CARD_CAP {
        o.cards.truncate(CARD_CAP);
        o.truncated = true;
    }
    // ---- plan (plan-conditioned nets) ---------------------------------------
    let k = s.plan[me.idx()] as usize;
    if k > 0 {
        o.set(OFF_PLAN + k - 1, 1);
    }
    o
}

/// Own bonus cards that every player knows (taken from the public discard).
fn bonus_public_count(v: &GameState, q: Seat) -> u32 {
    (v.player(q).bonus.0 & v.bonus_public.0).count_ones()
}

fn encode_ctx(v: &GameState, me: Seat, o: &mut Obs) {
    let n = v.n();
    let b = OFF_CTX;
    // Frames below the top: the pending work is public.
    let depth = v.stack.len();
    for f in v.stack.iter().take(depth.saturating_sub(1)) {
        o.add(b + C_STACK + frame_kind(f), 1);
    }
    let Some(f) = v.stack.top() else {
        return;
    };
    let mut c = describe(f);
    // Magenta Petrel's card to give is private to the giver until given
    // (P14): the others see that a card is being given, not which.
    if let Frame::Power(PFrame::Promo(XFrame::PetrelGive { p, .. })) = f {
        if *p != me {
            c.n = 0;
        }
    }
    debug_assert!(c.kind < N_FRAME_KINDS);
    o.set(b + C_KIND + c.kind, 1);
    if let Some(q) = c.seat {
        o.set(b + C_SEAT + rel(q, me, n), 1);
    }
    if let Some(q) = c.seat2 {
        if q.0 < n {
            o.set(b + C_SEAT2 + rel(q, me, n), 1);
        }
    }
    let sm = rel_mask(c.seat_mask, me, n);
    for r in 0..MAX_PLAYERS {
        o.set(b + C_SEATMASK + r, (sm >> r & 1) as u32);
    }
    o.set(b + C_LEFT, c.left);
    o.set(b + C_MIN, c.min);
    o.set(b + C_N, c.n);
    o.set(b + C_K, c.k);
    o.set(b + C_MINID, c.min_id / 4);
    o.set(b + C_MINSLOT + c.min_slot.map(|x| (x as usize).min(15)).unwrap_or(15), 1);
    if let Some(x) = c.slot {
        o.set(b + C_SLOT + x as usize, 1);
    }
    if let Some(x) = c.slot2 {
        o.set(b + C_SLOT2 + x as usize, 1);
    }
    for i in 0..15 {
        o.set(b + C_SLOTS + i, (c.slots >> i & 1) as u32);
    }
    if let Some(h) = c.hab {
        o.set(b + C_HAB + h as usize, 1);
    }
    for i in 0..3 {
        o.set(b + C_HABS + i, (c.habs >> i & 1) as u32);
    }
    for (off, fd) in [(C_FOOD, c.food), (C_FOOD2, c.food2), (C_FOOD3, c.food3)] {
        if let Some(fd) = fd {
            o.set(b + off + fd as usize, 1);
        }
    }
    for i in 0..N_FOOD {
        o.set(b + C_MASK + i, (c.mask >> i & 1) as u32);
        o.set(b + C_NESTS + i, (c.nests >> i & 1) as u32);
        o.set(b + C_PAID + i, c.paid[i] as u32);
    }
    for i in 0..8 {
        o.set(b + C_BITS + i, (c.bits >> i & 1) as u32);
        o.set(b + C_FLAGS + i, c.flags[i] as u32);
    }
    if let Some(m) = c.mode {
        o.set(b + C_MODE + m.min(N_MODES - 1), 1);
    }
    if let Some(m) = c.mode2 {
        o.set(b + C_MODE2 + m.min(N_MODES - 1), 1);
    }
    if let Some(src) = c.src {
        if let PlaySrc::Ignore(_, f) | PlaySrc::ExtraFood(_, f) = src {
            o.set(b + C_FOOD3 + f as usize, 1);
        }
        let (k, h, d) = src_parts(src);
        o.set(b + C_SRC + k, 1);
        if let Some(h) = h {
            o.set(b + C_SRCHAB + h as usize, 1);
        }
        if d == u8::MAX {
            o.set(b + C_SRCNOEGG, 1);
        } else {
            o.set(b + C_SRCDISC, d as u32);
        }
        if let PlaySrc::Column(col) = src {
            o.set(b + C_SRCCOL, 1 + col as u32);
        }
    }
    if let Some(w) = c.wing {
        o.set(b + C_WING, (w / 2) as u32);
    }
    // The card the frame is about: named, or the bird at its slot.
    let card = c.card.or_else(|| {
        let (q, x) = (c.seat?, c.slot?);
        let (h, col) = slot_of(x);
        (col < v.player(q).birds_in(h)).then(|| v.player(q).slot(h, col).card()).flatten().map(|cd| cd.0)
    });
    if let Some(card) = card {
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

/// The parameters of a promo power frame (kinds `PX0..`).
fn describe_promo(x: &XFrame, c: &mut Ctx) {
    use crate::data::powers::{CacheThen, GiveThen, PlusThen};
    let k = |i: usize| PX0 + i;
    let look = |l: LookKind| match l {
        LookKind::Scaup => 0,
        LookKind::Gyr => 1,
        LookKind::Dabchick => 2,
        LookKind::Crane => 3,
        LookKind::Snipe => 4,
    };
    match *x {
        XFrame::MayCopy { p, h, c: col, card, depth } => {
            c.kind = k(0);
            c.seat = Some(p);
            c.slot = some_slot(sl(h, col));
            c.card = Some(card);
            c.k = depth as u32;
        }
        XFrame::TrayCopyPick { p, h, c: col, depth } => {
            c.kind = k(1);
            c.seat = Some(p);
            c.slot = some_slot(sl(h, col));
            c.k = depth as u32;
        }
        XFrame::CardNest { p } => {
            c.kind = k(2);
            c.seat = Some(p);
        }
        XFrame::Lay2On { p, nests } => {
            c.kind = k(3);
            c.seat = Some(p);
            c.nests = nests;
        }
        XFrame::AdjPick { p, h, c: col } => {
            c.kind = k(4);
            c.seat = Some(p);
            c.slot = some_slot(sl(h, col));
        }
        XFrame::FalconPick { p, slot } => {
            c.kind = k(5);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::TanagerAsk { p } => {
            c.kind = k(6);
            c.seat = Some(p);
        }
        XFrame::TanagerGain { p, got } => {
            c.kind = k(7);
            c.seat = Some(p);
            c.mask = got;
        }
        XFrame::JayCache { p, slot } => {
            c.kind = k(8);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::JayGain { p, slot } => {
            c.kind = k(9);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::LayOrDraw { p } => {
            c.kind = k(10);
            c.seat = Some(p);
        }
        XFrame::LookKeep { p, slot, kind, stage } => {
            c.kind = k(11);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mode = Some(look(kind));
            c.k = stage as u32;
        }
        XFrame::TopOrder { p, placed } => {
            c.kind = k(12);
            c.seat = Some(p);
            c.n = placed as u32;
        }
        XFrame::TrayTuckN { p, slot, left, min_id, n } => {
            c.kind = k(13);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
        XFrame::PayOf { p, mask, left, min, row } => {
            c.kind = k(14);
            c.seat = Some(p);
            c.mask = mask;
            c.left = left as u32;
            c.min = min as u32;
            c.hab = Some(row);
        }
        XFrame::TopCheck { p, slot, kind } => {
            c.kind = k(15);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mode = Some(match kind {
                TopKind::Gain(f) => {
                    c.food = Some(f);
                    0
                }
                TopKind::Gull => 1,
                TopKind::Take => 2,
            });
        }
        XFrame::GullCache { p, slot } => {
            c.kind = k(16);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::PintailMore { p, left } => {
            c.kind = k(17);
            c.seat = Some(p);
            c.left = left as u32;
        }
        XFrame::TrayCostPick { p, mask } => {
            c.kind = k(18);
            c.seat = Some(p);
            c.mask = mask;
        }
        XFrame::GiveFoodPick { p, slot, mask, then } => {
            c.kind = k(19);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mask = mask;
            c.mode = Some(matches!(then, GiveThen::Lay2) as usize);
        }
        XFrame::GiveFoodSeat { p, slot, food, then } => {
            c.kind = k(20);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.food = Some(food);
            c.mode = Some(matches!(then, GiveThen::Lay2) as usize);
        }
        XFrame::TuckCol { p, col, min_h, min_id, n } => {
            c.kind = k(21);
            c.seat = Some(p);
            c.k = col as u32;
            c.min = min_h as u32;
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
        XFrame::TuckColCard { p, col, min_h, slot, min_id, n } => {
            c.kind = k(22);
            c.seat = Some(p);
            c.k = col as u32;
            c.min = min_h as u32;
            c.slot = some_slot(slot);
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
        XFrame::PostReset { p, slot, kind } => {
            c.kind = k(23);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mode = Some(match kind {
                ResetKind::BlueDuck => 0,
                ResetKind::Teal => 1,
                ResetKind::Pyrrhuloxia => 2,
                ResetKind::Quail => 3,
                ResetKind::Sunbird => 4,
            });
        }
        XFrame::CacheForPick { p, slot, mask, then } => {
            c.kind = k(24);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.mask = mask;
            c.mode = Some(match then {
                CacheThen::LayThis => 0,
                CacheThen::LayIn(h) => {
                    c.hab = Some(h);
                    1
                }
                CacheThen::Draw => 2,
            });
        }
        XFrame::LayIn { p, h } => {
            c.kind = k(25);
            c.seat = Some(p);
            c.hab = Some(h);
        }
        XFrame::ResetAsk { p, mask } => {
            c.kind = k(26);
            c.seat = Some(p);
            c.mask = mask;
        }
        XFrame::EiderPick { p, slot } => {
            c.kind = k(27);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::PairPick { p } => {
            c.kind = k(28);
            c.seat = Some(p);
        }
        XFrame::EggForOpt { p, food } => {
            c.kind = k(29);
            c.seat = Some(p);
            c.food = Some(food);
        }
        XFrame::TuckCopyPick { p, h, c: col, depth } => {
            c.kind = k(30);
            c.seat = Some(p);
            c.slot = some_slot(sl(h, col));
            c.k = depth as u32;
        }
        XFrame::RefillAsk { p } => {
            c.kind = k(31);
            c.seat = Some(p);
        }
        XFrame::TrayTotalPick { p, slot, total, min_id, n } => {
            c.kind = k(32);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.wing = Some(total);
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
        XFrame::LuckAsk { p, slot } => {
            c.kind = k(33);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::ResPay { p, slot } => {
            c.kind = k(34);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::MagpieSecond { p, slot, before } => {
            c.kind = k(35);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.n = before as u32;
        }
        XFrame::BonusScoreKeep { p, slot } => {
            c.kind = k(36);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::BonusScorePick { p, slot } => {
            c.kind = k(37);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::PlusAfter { p, h, col, me, then } => {
            c.kind = k(38);
            c.seat = Some(p);
            c.slot = some_slot(sl(h, col));
            c.slot2 = some_slot(me);
            c.mode = Some(match then {
                PlusThen::Brown => 0,
                PlusThen::Bonus => 1,
                PlusThen::LayBoth => 2,
                PlusThen::CacheSpent => 3,
            });
        }
        XFrame::WhipKeep { p, .. } => {
            c.kind = k(39);
            c.seat = Some(p);
        }
        XFrame::ChickenKeep { p } => {
            c.kind = k(40);
            c.seat = Some(p);
        }
        XFrame::RailDiscard { p, min_id, n } => {
            c.kind = k(41);
            c.seat = Some(p);
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
        XFrame::TuckBonus { p, slot, left, min_id, n } => {
            c.kind = k(42);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
            c.min_id = min_id as u32;
            c.n = n as u32;
        }
        XFrame::BonusSwap { p, min, n } => {
            c.kind = k(43);
            c.seat = Some(p);
            c.min = min as u32;
            c.n = n as u32;
        }
        XFrame::BonusGive { p, stage } => {
            c.kind = k(44);
            c.seat = Some(p);
            c.k = stage as u32;
        }
        XFrame::BonusPassPick { owner, k: kk } => {
            c.kind = k(45);
            c.seat = Some(owner);
            c.k = kk as u32;
        }
        XFrame::PetrelGive { p, slot, stage, b } => {
            c.kind = k(46);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.k = stage as u32;
            c.n = b as u32;
        }
        XFrame::BonusFish { p, slot, left, min, n } => {
            c.kind = k(47);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
            c.min = min as u32;
            c.n = n as u32;
        }
        XFrame::BonusCyc { p, left } => {
            c.kind = k(48);
            c.seat = Some(p);
            c.left = left as u32;
        }
        XFrame::SiskinGive { owner, slot, k: kk, got } => {
            c.kind = k(49);
            c.seat = Some(owner);
            c.slot = some_slot(slot);
            c.k = kk as u32;
            c.n = got as u32;
        }
        XFrame::ShearSwap { p } => {
            c.kind = k(50);
            c.seat = Some(p);
        }
        XFrame::BaliMore { p, left } => {
            c.kind = k(51);
            c.seat = Some(p);
            c.left = left as u32;
        }
        XFrame::FishOwlPay { p, slot } => {
            c.kind = k(52);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::KeepPublic { p } => {
            c.kind = k(53);
            c.seat = Some(p);
        }
        XFrame::QuailPick { p, slot } => {
            c.kind = k(54);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::EggMove { p, left, from, min_src, min_dst, srcs, dsts } => {
            c.kind = k(55);
            c.seat = Some(p);
            c.left = left as u32;
            c.slot = some_slot(from);
            c.min_slot = Some(min_src);
            c.min = min_dst as u32;
            c.slots = srcs | dsts;
            c.bits = (srcs.count_ones() as u8) << 4 | dsts.count_ones() as u8;
        }
        XFrame::JackdawCache { p, slot, left, min, n } => {
            c.kind = k(56);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.left = left as u32;
            c.min = min as u32;
            c.n = n as u32;
        }
        XFrame::ColLay { p, cols } => {
            c.kind = k(57);
            c.seat = Some(p);
            c.bits = cols;
        }
        XFrame::TuckCount { p, slot, food } => {
            c.kind = k(58);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.food = Some(food);
        }
        XFrame::PredPick { p, slot, done } => {
            c.kind = k(59);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.slots = done;
        }
        XFrame::PredWin { p, slot, before } => {
            c.kind = k(60);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.n = (before % 16) as u32;
        }
        XFrame::CopyYellowSeat { p, h, c: col } => {
            c.kind = k(61);
            c.seat = Some(p);
            c.slot = some_slot(sl(h, col));
        }
        XFrame::CopyYellowPick { p, h, c: col, q } => {
            c.kind = k(62);
            c.seat = Some(p);
            c.slot = some_slot(sl(h, col));
            c.seat2 = Some(q);
        }
        XFrame::DrawnDiscard { p } => {
            c.kind = k(63);
            c.seat = Some(p);
        }
        XFrame::PinkCacheFood { q, slot } => {
            c.kind = k(64);
            c.seat = Some(q);
            c.slot = some_slot(slot);
        }
        XFrame::TrayTakeAny { q } => {
            c.kind = k(65);
            c.seat = Some(q);
        }
        XFrame::FernAsk { p, slot } => {
            c.kind = k(66);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::RowTuck { p, h } => {
            c.kind = k(67);
            c.seat = Some(p);
            c.hab = Some(h);
        }
        XFrame::RowTuckCard { p, slot } => {
            c.kind = k(68);
            c.seat = Some(p);
            c.slot = some_slot(slot);
        }
        XFrame::WigeonCheck { p, slot, before } => {
            c.kind = k(69);
            c.seat = Some(p);
            c.slot = some_slot(slot);
            c.n = before as u32;
        }
    }
}

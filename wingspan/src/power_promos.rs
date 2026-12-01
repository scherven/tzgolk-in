//! Promo-pack bird powers at run time (RULES-PROMOS §PR-6). A child module of
//! `power`, so it shares that module's helpers and conventions (offers,
//! declines, canonical orders: see `power`).
//!
//! The promo frames live in their own sub-enum, `XFrame`, carried by
//! `PFrame::Promo`.

use super::*;
use crate::data::powers::{ANY_FOOD, FISH, FRUIT, INV, RODENT, SEED, CacheThen, DieCond, GiveThen, LookMode, PerCount, PlayedCond, PlusThen, RevealThen};
use crate::data::{BONUS_CARDS, Nest};
use crate::frame::{RevealKind, RollUse};
use crate::score;

/// How a `XFrame::LookKeep` treats the cards in `GameState::drawn` (§PR-2.2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LookKind {
    /// Keep 1 or tuck 1; the rest on top of the deck (Greater Scaup).
    Scaup,
    /// Tuck 1 below 100 cm; the rest on top of the deck (Gyrfalcon).
    Gyr,
    /// Keep 1, 1 on top, discard the rest (NZ Dabchick).
    Dabchick,
    /// Keep 1, the rest on top (Demoiselle Crane).
    Crane,
    /// Keep 1 or tuck 1; discard the rest (Common Snipe).
    Snipe,
}

/// What a `XFrame::TopCheck` does with the top card of the discard pile.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TopKind {
    /// Gain 1 of this food if its cost shows it (Common Crane).
    Gain(Food),
    /// Choose a food of its cost to cache (Ivory Gull).
    Gull,
    /// Take it into the hand (European Herring Gull).
    Take,
}

/// What a `XFrame::PostReset` does after its feeder reset.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ResetKind {
    /// No [rodent] shown: lay 1 egg here (Blue Duck).
    BlueDuck,
    /// Draw 1 per [seed] shown, tuck any (Blue-Winged Teal).
    Teal,
    /// Gain all [seed], tuck 1 from the deck per die left (Pyrrhuloxia).
    Pyrrhuloxia,
    /// Choose a face to remove (Mountain Quail).
    Quail,
    /// Each player from you gains 1 die (Purple Sunbird).
    Sunbird,
}

/// A promo power's frame (decision unless noted "auto").
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum XFrame {
    /// Copy (Yes) or not (No) the brown power of `card` as if printed on (h, c).
    MayCopy { p: Seat, h: Habitat, c: u8, card: u16, depth: u8 },
    /// A tray bird with a brown power to discard (Brown Thrasher).
    TrayCopyPick { p: Seat, h: Habitat, c: u8, depth: u8 },
    /// A hand card to discard (Cactus Wren); then `Lay2On` its nest.
    CardNest { p: Seat },
    /// A bird with a nest in `nests` (0: any) to lay up to 2 eggs on.
    Lay2On { p: Seat, nests: u8 },
    /// An adjacent bird whose brown power to activate (Phainopepla).
    AdjPick { p: Seat, h: Habitat, c: u8 },
    /// Tuck a small tray card (Card) or cache a [rodent] from the feeder (Food).
    FalconPick { p: Seat, slot: u8 },
    /// Reset the feeder first (Yes) or not (No) (Scarlet Tanager).
    TanagerAsk { p: Seat },
    /// A die giving [inv] / [fruit] not yet gained (`got`), Reset, or Stop.
    TanagerGain { p: Seat, got: u8 },
    /// A food from your supply to cache on `slot`, or Stop (Canada Jay).
    JayCache { p: Seat, slot: u8 },
    /// Auto: gain 1 food of any type held on `slot`.
    JayGain { p: Seat, slot: u8 },
    /// Action(2): all players lay 1 egg; Action(3): all draw 1 (Canada Warbler).
    LayOrDraw { p: Seat },
    /// Keep / tuck / put back cards of `drawn` (`stage`: 0 choose keep (Yes)
    /// or tuck (No), 1 keep a card, 2 tuck a card, 3 put 1 on top).
    LookKeep { p: Seat, slot: u8, kind: LookKind, stage: u8 },
    /// The next card of `drawn` onto the deck (top first; `placed` so far).
    TopOrder { p: Seat, placed: u8 },
    /// Tuck a tray card (id >= `min_id`) behind `slot`, `left` more, or Stop once `n >= 1`.
    TrayTuckN { p: Seat, slot: u8, left: u8, min_id: u16, n: u8 },
    /// Pay `left` more food of `mask` (types non-decreasing from `min`).
    PayOf { p: Seat, mask: u8, left: u8, min: u8, row: Habitat },
    /// Auto: act on the top card of the discard pile (revealing it first).
    TopCheck { p: Seat, slot: u8, kind: TopKind },
    /// A food of the top discard's cost to cache on `slot` (Ivory Gull).
    GullCache { p: Seat, slot: u8 },
    /// Discard the drawn card to draw again (Yes, `left` more) or keep it (No).
    PintailMore { p: Seat, left: u8 },
    /// A tray card whose cost shows a food of `mask`.
    TrayCostPick { p: Seat, mask: u8 },
    /// The food of `mask` to give away.
    GiveFoodPick { p: Seat, slot: u8, mask: u8, then: GiveThen },
    /// The player who receives `food`.
    GiveFoodSeat { p: Seat, slot: u8, food: Food, then: GiveThen },
    /// A bird of space column `col` (habitat >= `min_h`) to tuck behind, or
    /// Stop once `n >= 1` (Whooper Swan).
    TuckCol { p: Seat, col: u8, min_h: u8, min_id: u16, n: u8 },
    /// The hand card (id >= `min_id`) to tuck behind `slot`.
    TuckColCard { p: Seat, col: u8, min_h: u8, slot: u8, min_id: u16, n: u8 },
    /// Auto: the effect after a reset.
    PostReset { p: Seat, slot: u8, kind: ResetKind },
    /// A food of `mask` from your supply to cache on `slot`; then `then`.
    CacheForPick { p: Seat, slot: u8, mask: u8, then: CacheThen },
    /// A bird in `h` to lay 1 egg on.
    LayIn { p: Seat, h: Habitat },
    /// Reset the feeder first (Yes) or not (No), then gain 1 of `mask`.
    ResetAsk { p: Seat, mask: u8 },
    /// An adjacent bird to move 1 egg to from `slot` (Common Eider).
    EiderPick { p: Seat, slot: u8 },
    /// A die whose face shows on 2+ dice, or Reset (Common Wood Pigeon).
    PairPick { p: Seat },
    /// A bird to discard 1 egg from for 1 `food`, or Stop (Tree Pipit).
    EggForOpt { p: Seat, food: Food },
    /// A hand bird with a brown power to tuck behind (h, c) (Racket-Tailed Drongo).
    TuckCopyPick { p: Seat, h: Habitat, c: u8, depth: u8 },
    /// Refill the tray first (Yes) or not (No).
    RefillAsk { p: Seat },
    /// A tray card keeping the tucked wingspans (`total`) under 45, or Stop.
    TrayTotalPick { p: Seat, slot: u8, total: u16, min_id: u16, n: u8 },
    /// Draw another (Yes) or stop (No) (Luzon Bleeding-Heart).
    LuckAsk { p: Seat, slot: u8 },
    /// A food, egg or card to discard (Taiwan Blue-Magpie).
    ResPay { p: Seat, slot: u8 },
    /// Auto: the second die; cached unless the first one was.
    MagpieSecond { p: Seat, slot: u8, before: u8 },
    /// The bonus card to keep; the other is scored now (Black Rosy Finch).
    BonusScoreKeep { p: Seat, slot: u8 },
    /// The bonus card to score now; all are discarded (Bengal Florican).
    BonusScorePick { p: Seat, slot: u8 },
    /// Auto: the effect after a `PlayPlus` play of the bird at (h, col).
    PlusAfter { p: Seat, h: Habitat, col: u8, me: u8, then: PlusThen },
    /// Keep 1 bonus card (Bonus) or pay 2 food to keep both (Yes).
    /// `h`: the row the Whip-Poor-Will was played in, where spent [nectar]
    /// goes ([DECISION] O4, review W1).
    WhipKeep { p: Seat, h: Habitat },
    /// The bonus card to keep; the other is shared (Lesser Prairie-Chicken).
    ChickenKeep { p: Seat },
    /// A hand card (id >= `min_id`) to discard, or Stop; draw n + 1 (Virginia Rail).
    RailDiscard { p: Seat, min_id: u16, n: u8 },
    /// A hand card to tuck behind `slot`, `left` more, or Stop; 1 bonus each (Qupanuaq).
    TuckBonus { p: Seat, slot: u8, left: u8, min_id: u16, n: u8 },
    /// A bonus card (id >= `min`) to discard, or Stop; draw n + 1 (Rusty Blackbird).
    BonusSwap { p: Seat, min: u8, n: u8 },
    /// Stage 0: the bonus card to keep; 1: the player who gets the other.
    BonusGive { p: Seat, stage: u8 },
    /// Seat `owner + k` passes 1 bonus card to the left (Black Robin).
    BonusPassPick { owner: Seat, k: u8 },
    /// Stage 0: a bonus card to give, or Stop; 1: who gets `b` (Magenta Petrel).
    PetrelGive { p: Seat, slot: u8, stage: u8, b: u8 },
    /// A bonus card to discard for 3 [fish] (`left` more), or Stop (NZ Fairy Tern).
    BonusFish { p: Seat, slot: u8, left: u8, min: u8, n: u8 },
    /// A bonus card to discard for a new one (`left` more), or Stop (Rock Wren).
    BonusCyc { p: Seat, left: u8 },
    /// Seat `owner + k` may give `owner` 1 food to lay 2 eggs (Eurasian Siskin).
    SiskinGive { owner: Seat, slot: u8, k: u8, got: u8 },
    /// A bonus card to discard for 4 (keep 1), or Stop (Mediterranean Shearwater).
    ShearSwap { p: Seat },
    /// Discard the last drawn bonus card to draw again (Yes) or keep it (No).
    BaliMore { p: Seat, left: u8 },
    /// A bonus card to discard for 3 [fish] here, or Stop (Giant Fish Owl).
    FishOwlPay { p: Seat, slot: u8 },
    /// Keep a (public) bonus card of the limbo; the rest go back (Steppe Eagle).
    KeepPublic { p: Seat },
    /// The face whose dice are removed (Mountain Quail).
    QuailPick { p: Seat, slot: u8 },
    /// Move an egg: from a bird (`from` = NOSLOT) then to a bird; `left`
    /// more; moves in (source, target) order after (`min_src`, `min_dst`);
    /// sources never receive, targets never give (Greater Snow Goose).
    EggMove { p: Seat, left: u8, from: u8, min_src: u8, min_dst: u8, srcs: u16, dsts: u16 },
    /// A food (>= `min`) from your supply to cache on `slot`, or Stop; 1 die each.
    JackdawCache { p: Seat, slot: u8, left: u8, min: u8, n: u8 },
    /// A bird in the lowest filled column of `cols` to lay 1 egg on.
    ColLay { p: Seat, cols: u8 },
    /// A hand card to tuck behind `slot`; 1 `food` per `food` in its cost.
    TuckCount { p: Seat, slot: u8, food: Food },
    /// The next predator to activate (`done` by slot), or Stop (Yellow-Billed Magpie).
    PredPick { p: Seat, slot: u8, done: u16 },
    /// Auto: a predator succeeded since `before`: cache 1 food on `slot`.
    PredWin { p: Seat, slot: u8, before: u8 },
    /// The player whose game-end power the bird at (h, c) copies (Marsh Warbler).
    CopyYellowSeat { p: Seat, h: Habitat, c: u8 },
    /// The bird of `q` whose game-end power to copy.
    CopyYellowPick { p: Seat, h: Habitat, c: u8, q: Seat },
    /// Auto: discard what is left in `drawn`.
    DrawnDiscard { p: Seat },
    /// A food from your supply to cache on `slot` (Boat-Tailed Grackle).
    PinkCacheFood { q: Seat, slot: u8 },
    /// A tray card to take (Indian Courser).
    TrayTakeAny { q: Seat },
    /// Discard the revealed card for 1 egg here (Yes) or keep it (No) (Fernbird).
    FernAsk { p: Seat, slot: u8 },
    /// A bird in `h` to tuck a hand card behind, or Stop (American Wigeon).
    RowTuck { p: Seat, h: Habitat },
    /// The hand card to tuck behind `slot`.
    RowTuckCard { p: Seat, slot: u8 },
    /// Auto: you tucked (your tucked cards grew past `before`): tuck 1 from
    /// the deck behind `slot` (American Wigeon).
    WigeonCheck { p: Seat, slot: u8, before: u8 },
}

impl XFrame {
    /// The seat deciding, or None for an automatic frame (`BonusPassPick` and
    /// `SiskinGive` need the player count: `promo_mover`).
    pub fn mover(&self) -> Option<Seat> {
        use XFrame::*;
        Some(match *self {
            MayCopy { p, .. }
            | TrayCopyPick { p, .. }
            | CardNest { p }
            | Lay2On { p, .. }
            | AdjPick { p, .. }
            | FalconPick { p, .. }
            | TanagerAsk { p }
            | TanagerGain { p, .. }
            | JayCache { p, .. }
            | LayOrDraw { p }
            | LookKeep { p, .. }
            | TopOrder { p, .. }
            | TrayTuckN { p, .. }
            | PayOf { p, .. }
            | GullCache { p, .. }
            | PintailMore { p, .. }
            | TrayCostPick { p, .. }
            | GiveFoodPick { p, .. }
            | GiveFoodSeat { p, .. }
            | TuckCol { p, .. }
            | TuckColCard { p, .. }
            | CacheForPick { p, .. }
            | LayIn { p, .. }
            | ResetAsk { p, .. }
            | EiderPick { p, .. }
            | PairPick { p }
            | EggForOpt { p, .. }
            | TuckCopyPick { p, .. }
            | RefillAsk { p }
            | TrayTotalPick { p, .. }
            | LuckAsk { p, .. }
            | ResPay { p, .. }
            | BonusScoreKeep { p, .. }
            | BonusScorePick { p, .. }
            | WhipKeep { p, .. }
            | ChickenKeep { p }
            | RailDiscard { p, .. }
            | TuckBonus { p, .. }
            | BonusSwap { p, .. }
            | BonusGive { p, .. }
            | PetrelGive { p, .. }
            | BonusFish { p, .. }
            | BonusCyc { p, .. }
            | ShearSwap { p }
            | BaliMore { p, .. }
            | FishOwlPay { p, .. }
            | KeepPublic { p }
            | QuailPick { p, .. }
            | EggMove { p, .. }
            | JackdawCache { p, .. }
            | ColLay { p, .. }
            | TuckCount { p, .. }
            | PredPick { p, .. }
            | CopyYellowSeat { p, .. }
            | CopyYellowPick { p, .. }
            | FernAsk { p, .. }
            | RowTuck { p, .. }
            | RowTuckCard { p, .. } => p,
            PinkCacheFood { q, .. } | TrayTakeAny { q } => q,
            BonusPassPick { .. } | SiskinGive { .. } => return None,
            JayGain { .. } | TopCheck { .. } | PostReset { .. } | MagpieSecond { .. } | PlusAfter { .. } | PredWin { .. }
            | DrawnDiscard { .. } | WigeonCheck { .. } => return None,
        })
    }
}

/// The seat deciding at a promo frame.
pub fn promo_mover(s: &GameState, x: &XFrame) -> Option<Seat> {
    match *x {
        XFrame::BonusPassPick { owner, k } | XFrame::SiskinGive { owner, k, .. } => Some(Seat((owner.0 + k) % s.n())),
        _ => x.mover(),
    }
}

fn px(s: &mut GameState, x: XFrame) {
    push(s, PFrame::Promo(x));
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Foods shown in the feeder (bit = `Food`).
fn shown(s: &GameState) -> u8 {
    let mut m = 0u8;
    for face in FACES {
        if s.feeder[face as usize] > 0 {
            let (a, b) = face.foods();
            m |= 1 << a as u8;
            if let Some(b) = b {
                m |= 1 << b as u8;
            }
        }
    }
    m
}

/// Dice in the feeder that can give `f`.
fn dice_giving(s: &GameState, f: Food) -> u8 {
    FACES.iter().filter(|fc| fc.gives(f)).map(|&fc| s.feeder[fc as usize]).sum()
}

fn cost_has(card: CardId, f: Food) -> bool {
    bird(card).cost.food[f as usize] > 0
}

fn take_tray(s: &mut GameState, cd: CardId) {
    let k = s.tray.iter().position(|&b| b == cd.0).expect("tray card");
    s.tray[k] = NO_BIRD;
}

/// A tray card tucked behind `slot` (revealed, public).
fn tuck_tray(s: &mut GameState, p: Seat, slot: u8, cd: CardId) {
    take_tray(s, cd);
    tuck_public(s, p, slot, cd);
}

/// Tuck a card everyone saw (already out of every pile) behind `slot`.
fn tuck_public(s: &mut GameState, p: Seat, slot: u8, cd: CardId) {
    let (h, c) = slot_of(slot);
    s.player_mut(p).slot_mut(h, c).tucked += 1;
    s.tucked.insert(cd);
    s.tucked_public.insert(cd);
    tucked_by(s, p);
}

/// Tuck a hand card behind `slot`, revealed (its cost is read, §PR-2.3).
fn tuck_hand_public(s: &mut GameState, p: Seat, slot: u8, cd: CardId) {
    let pl = s.player_mut(p);
    pl.hand.remove(cd);
    pl.hand_public.remove(cd);
    tuck_public(s, p, slot, cd);
}

fn discard_hand(s: &mut GameState, p: Seat, cd: CardId) {
    let pl = s.player_mut(p);
    pl.hand.remove(cd);
    pl.hand_public.remove(cd);
    s.discard_push(cd);
}

fn tuck_deck(s: &mut GameState, p: Seat, slot: u8, n: u32) {
    for _ in 0..n {
        s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot } });
    }
}

/// [DECISION] P7: a "cache 1 [wild]" with no other constraint caches
/// [rodent], which Pellet Dissector counts (as M14, A3).
const WILD_CACHE: Food = Food::Rodent;

/// Points bonus card `b` would score for `p` now (scored before game end:
/// no Western Yellow Wagtail doubling, §PR-3.2).
fn bonus_now(s: &GameState, p: Seat, b: BonusId) -> u8 {
    let pl = s.player(p);
    BONUS_CARDS[b.0 as usize].vp.score(score::bonus_count_in(s, pl, b, false)).min(255) as u8
}

/// Keep bonus card `b` from the limbo; `p` no longer holds anything aside.
fn limbo_keep(s: &mut GameState, p: Seat, b: BonusId) {
    s.bonus_limbo.remove(b);
    s.player_mut(p).bonus.insert(b);
    s.player_mut(p).bonus_seen.remove(b);
}

fn limbo_discard_all(s: &mut GameState) {
    s.bonus_discard.0 |= s.bonus_limbo.0;
    for q in 0..MAX_PLAYERS {
        s.players[q].bonus_seen.0 &= !s.bonus_limbo.0;
    }
    s.bonus_limbo = Default::default();
}

fn bonus_discard_hand(s: &mut GameState, p: Seat, b: BonusId) {
    s.player_mut(p).bonus.remove(b);
    s.bonus_left_hand(b);
    s.bonus_public.remove(b);
    s.bonus_discard.insert(b);
}

fn draw_bonus(s: &mut GameState, p: Seat, n: u32, limbo: bool) {
    for _ in 0..n {
        s.stack.push(Frame::DrawBonus { p, to_limbo: limbo });
    }
}

/// Give bonus card `b` from `p`'s hand to `q`; `p` keeps knowing it (§PR-3.4).
fn give_bonus(s: &mut GameState, p: Seat, q: Seat, b: BonusId) {
    s.player_mut(p).bonus.remove(b);
    s.bonus_left_hand(b); // an earlier giver loses track (W3)
    s.player_mut(q).bonus.insert(b);
    s.player_mut(p).gave_bonus.insert(b);
}

fn per_count(s: &GameState, p: Seat, h: Habitat, c: usize, per: PerCount) -> u32 {
    let pl = s.player(p);
    match per {
        PerCount::StarNests => pl.birds().filter(|(_, _, sl)| bird(CardId(sl.bird)).nest == Nest::Wild).count() as u32,
        PerCount::OthersInRow => pl.count_in(h).saturating_sub(1) as u32,
        PerCount::RowColumnOthers => {
            (pl.count_in(h).saturating_sub(1) + super::asia::column_others(pl, h, c).len()) as u32
        }
        PerCount::Flocking => pl.birds().filter(|(_, _, sl)| bird(CardId(sl.bird)).flocking).count() as u32,
    }
}

/// The die face opposite each face ([DECISION] P5: provisional pairing,
/// the dice layout is not printed in any source we have).
pub fn opposite(face: Face) -> Face {
    match face {
        Face::Invertebrate => Face::Fish,
        Face::Fish => Face::Invertebrate,
        Face::Seed => Face::Rodent,
        Face::Rodent => Face::Seed,
        Face::Fruit => Face::InvertebrateSeed,
        Face::InvertebrateSeed => Face::Fruit,
        Face::NectarFruit => Face::NectarSeed,
        Face::NectarSeed => Face::NectarFruit,
    }
}

/// Copyable brown power: not a repeat/copy (O17) and not cube-only.
fn copyable(pw: Power) -> bool {
    !is_repeat(pw) && !cube_only(pw)
}

/// Can the brown power of `card` be copied by the bird at (p, h, c) now?
fn copy_ok(s: &GameState, p: Seat, h: Habitat, c: usize, card: CardId, depth: u8) -> bool {
    let pw = power_of(card);
    bird(card).color == PowerColor::Brown && copyable(pw) && depth < 3 && brown_power_usable(s, p, h, c, pw, depth + 1)
}

fn tray_small(s: &GameState, below: u16) -> impl Iterator<Item = CardId> + '_ {
    s.tray_cards().filter(move |&cd| small(cd.0, below))
}

fn bonus_birds(pl: &Player) -> u32 {
    pl.birds().filter(|(_, _, sl)| bird(CardId(sl.bird)).bonus_power).count() as u32
}

fn yellow_birds(pl: &Player) -> u32 {
    pl.birds().filter(|(_, _, sl)| bird(CardId(sl.bird)).color == PowerColor::Yellow).count() as u32
}

fn filled_cols(pl: &Player) -> u8 {
    (0..ROW_LEN).filter(|&col| HABITATS.iter().all(|&h| pl.bird_at_space(h, col).is_some())).fold(0u8, |m, c| m | 1 << c)
}

fn row_column_slots(pl: &Player, h: Habitat, c: usize) -> u16 {
    let mut m = 0u16;
    for b in 0..pl.birds_in(h) {
        m |= 1 << slot_index(h, b);
    }
    for (r, b) in super::asia::column_others(pl, h, c) {
        m |= 1 << slot_index(r, b);
    }
    m
}

fn room_slots(pl: &Player, slots: u16) -> u16 {
    (0..15u8).filter(|&i| slots >> i & 1 == 1).filter(|&i| {
        let (h, c) = slot_of(i);
        c < pl.birds_in(h) && room_at(pl, h, c) > 0
    })
    .fold(0, |m, i| m | 1 << i)
}

fn pred_targets(s: &GameState, p: Seat, me: u8, done: u16) -> SmallVec<[u8; 15]> {
    let pl = s.player(p);
    pl.birds()
        .filter(|&(h, c, sl)| {
            let i = slot_index(h, c);
            let b = bird(CardId(sl.bird));
            i != me && done >> i & 1 == 0 && b.predator && b.color == PowerColor::Brown && copyable(power_of(CardId(sl.bird)))
                && brown_usable(s, p, h, c)
        })
        .map(|(h, c, _)| slot_index(h, c))
        .collect()
}

/// Game-end powers the bird at (p, h, c) may copy from `q`'s mat.
fn yellow_targets(s: &GameState, p: Seat, h: Habitat, c: usize, q: Seat) -> SmallVec<[u8; 15]> {
    let me = slot_index(h, c);
    s.player(q)
        .birds()
        .filter(|&(th, tc, sl)| {
            let cd = CardId(sl.bird);
            !(q == p && slot_index(th, tc) == me)
                && bird(cd).color == PowerColor::Yellow
                && !matches!(power_of(cd), Power::CopyYellow | Power::Wagtail)
                && yellow_power_usable(s, p, h, c, power_of(cd))
        })
        .map(|(th, tc, _)| slot_index(th, tc))
        .collect()
}

fn copy_yellow_seats(s: &GameState, p: Seat) -> SmallVec<[Seat; 3]> {
    let mut v: SmallVec<[Seat; 3]> = SmallVec::new();
    for q in [p, neighbor(s, p, true), neighbor(s, p, false)] {
        if !v.contains(&q) {
            v.push(q);
        }
    }
    v
}

fn eider_targets(pl: &Player, h: Habitat, c: usize) -> SmallVec<[(Habitat, usize); 6]> {
    adjacent(pl, h, c).into_iter().filter(|&(bh, bc)| room_at(pl, bh, bc) > 0).collect()
}

fn adj_brown_targets(s: &GameState, p: Seat, h: Habitat, c: usize) -> SmallVec<[(Habitat, usize); 6]> {
    let pl = s.player(p);
    adjacent(pl, h, c)
        .into_iter()
        .filter(|&(bh, bc)| {
            let cd = CardId(pl.slot(bh, bc).bird);
            bird(cd).color == PowerColor::Brown && copyable(power_of(cd)) && brown_usable(s, p, bh, bc)
        })
        .collect()
}

fn others_have(s: &GameState, p: Seat, f: Food) -> bool {
    s.seats().any(|q| q != p && s.player(q).food[f as usize] > 0)
}

fn types_in_supply(pl: &Player) -> u8 {
    (0..N_FOOD).filter(|&f| pl.food[f] > 0).fold(0, |m, f| m | 1 << f)
}

fn star_ws(card: CardId) -> u16 {
    bird(card).wingspan // 0 = star: wild, counts as nothing ([DECISION] P20)
}

fn tray_total_ok(s: &GameState, total: u16, min_id: u16) -> bool {
    s.tray_cards().any(|cd| cd.0 >= min_id && total + star_ws(cd) < 45)
}

// ---------------------------------------------------------------------------
// The top of the discard pile (§PR-2.4)
// ---------------------------------------------------------------------------

/// The known top card of the discard pile (None: empty, or not known since
/// a shuffle; `Frame::RevealTop` then reveals it).
pub fn discard_top(s: &GameState) -> Option<CardId> {
    s.discard_top.iter().find(|&&c| c != NO_BIRD && s.discard.contains(CardId(c))).map(|&c| CardId(c))
}

// ---------------------------------------------------------------------------
// Usability
// ---------------------------------------------------------------------------

pub(super) fn promos_brown_usable(s: &GameState, p: Seat, h: Habitat, c: usize, pw: Power, depth: u8) -> bool {
    let pl = s.player(p);
    let me = slot_index(h, c);
    let room = room_at(pl, h, c) > 0;
    match pw {
        Power::AllTuckIn { h: th } => s.seats().any(|q| !s.player(q).hand.is_empty() && s.player(q).birds_in(th) > 0),
        Power::DrawReveal { .. } | Power::PenguinOf { .. } | Power::DeckLook { .. } | Power::Nightjar | Power::PointsLuck => {
            deck_nonempty(s)
        }
        Power::Stitchbird => room && s.cfg.foods().iter().any(|&f| avail(s, p, f) > 0) && deck_nonempty(s),
        Power::RollOpposite | Power::Tanager | Power::ScreechOwl | Power::AllLayOrDraw | Power::ResetLayIfNo { .. } => true,
        Power::TrayCopy => s.tray_cards().any(|cd| copy_ok(s, p, h, c, cd, depth)) || deck_nonempty(s),
        Power::CardNestLay2 => !pl.hand.is_empty() && has_room(pl, 0, NOSLOT),
        Power::LayThisOthersNest { .. } => true,
        Power::AdjBrown => !adj_brown_targets(s, p, h, c).is_empty(),
        Power::PrairieFalcon => tray_small(s, 65).next().is_some() || feeder_offers(s, RODENT) || s.feeder_uniform(),
        Power::DrawThenTuck => deck_nonempty(s) || !pl.hand.is_empty(),
        Power::Surfbird => deck_nonempty(s) || (!pl.hand.is_empty() && s.tray_cards().next().is_some()),
        Power::CanadaJay => pl.total_food() > 0 || pl.slot(h, c).cached_total() > 0,
        Power::FoodTrayTuck2 { mask } => foods_in(s, mask).any(|f| avail(s, p, f) > 0) && s.tray_cards().next().is_some(),
        Power::IvoryGull => !s.discard.is_empty(),
        Power::GainDieIf { cond } => match cond {
            DieCond::FewerFood(n) => pl.total_food() < n as u32,
            DieCond::MoreThanNeighbors => {
                let mine = pl.total_food();
                [neighbor(s, p, true), neighbor(s, p, false)].iter().all(|&q| q == p || mine > s.player(q).total_food())
                    && s.n() > 1
            }
        },
        Power::Pintail => !pl.hand.is_empty(),
        Power::RollOutsideGainCache { .. } => dice_outside(s) > 0,
        Power::PipingPlover => true,
        Power::Ptarmigan => feeder_offers(s, SEED | FRUIT) || s.feeder_uniform(),
        Power::TrayCostTake { mask } => {
            s.tray_cards().any(|cd| (0..5).any(|f| mask >> f & 1 == 1 && bird(cd).cost.food[f] > 0)) || deck_nonempty(s)
        }
        Power::GiveFoodThen { mask, .. } => foods_in(s, mask).any(|f| pl.food[f as usize] > 0) && s.n() > 1,
        Power::TuckColumn => !pl.hand.is_empty(),
        Power::Shelduck => {
            if adjacent(pl, h, c).iter().any(|&(bh, bc)| pl.slot(bh, bc).eggs > 0) {
                any_card_to_draw(s)
            } else {
                room
            }
        }
        Power::GainIfFeederLacks { lack, .. } => shown(s) >> lack as u8 & 1 == 0,
        Power::CacheFor { mask, then } => {
            foods_in(s, mask).any(|f| pl.food[f as usize] > 0)
                && match then {
                    CacheThen::LayThis => room,
                    CacheThen::LayIn(lh) => (0..pl.birds_in(lh)).any(|b| room_at(pl, lh, b) > 0),
                    CacheThen::Draw => any_card_to_draw(s),
                }
        }
        Power::MayResetGain { .. } => true,
        Power::TopDiscardGain { .. } => !s.discard.is_empty(),
        Power::EggToAdjDraw => pl.slot(h, c).eggs > 0 && !eider_targets(pl, h, c).is_empty(),
        Power::OtherHasGain { food } => others_have(s, p, food),
        Power::PairGain => s.feeder.iter().any(|&k| k >= 2) || s.feeder_uniform(),
        Power::DiscardAllTuck3 => pl.total_food() > 0,
        Power::LayIfEggs23 => (2..=3).contains(&pl.slot(h, c).eggs) && room,
        Power::GainOthersEggFor { .. } => true,
        Power::GainNotShown => s.cfg.food_mask() & !shown(s) != 0,
        Power::TuckCopy => pl.hand.iter().any(|cd| bird(cd).color == PowerColor::Brown),
        Power::TrayTuckTotal { .. } => {
            tray_total_ok(s, 0, 0) || (s.tray.iter().any(|&b| b == NO_BIRD) && deck_nonempty(s))
        }
        Power::ResetEachGain => true,
        Power::ResourceFor2Dice => pl.total_food() > 0 || pl.total_eggs() > 0 || !pl.hand.is_empty(),
        _ => {
            let _ = me;
            false
        }
    }
}

pub(super) fn promos_teal_usable(s: &GameState, p: Seat, h: Habitat, c: usize, pw: Power) -> bool {
    let pl = s.player(p);
    let room = room_at(pl, h, c) > 0;
    match pw {
        Power::ResetDrawSeed | Power::MountainQuail | Power::Kiwi => true,
        Power::MoveEggs4 => {
            pl.birds().any(|(bh, bc, sl)| {
                sl.eggs > 0 && pl.birds().any(|(th, tc, _)| (th, tc) != (bh, bc) && room_at(pl, th, tc) > 0)
            })
        }
        Power::Grosbeak => pl.slot(h, c).cached[Food::Seed as usize] < 2,
        Power::Puffin => dice_outside(s) > 0,
        Power::DiscardEach { mask, .. } => room && foods_in(s, mask).any(|f| avail(s, p, f) > 0),
        Power::TuckDeckPer { per } => deck_nonempty(s) && per_count(s, p, h, c, per) > 0,
        Power::CacheForDice => pl.total_food() > 0,
        Power::TealCubesTuckDeck { h: ch } => deck_nonempty(s) && max_other_cubes(s, p, ch) > 0,
        Power::PheasantLay => room && HABITATS.iter().all(|&r| (0..pl.birds_in(r)).any(|b| pl.slot(r, b).eggs >= 2)),
        Power::Snipe => deck_nonempty(s) && pl.cubes_on.iter().any(|&k| k > 0),
        Power::CurlewLay => room && (0..pl.birds_in(h)).any(|b| bird(CardId(pl.slot(h, b).bird)).predator),
        Power::ColumnLay => {
            let cols = filled_cols(pl);
            pl.birds().any(|(bh, bc, _)| cols >> pl.space_of(bh, bc) & 1 == 1 && room_at(pl, bh, bc) > 0)
        }
        Power::TuckHandCount { .. } => !pl.hand.is_empty(),
        _ => false,
    }
}

/// Is game-end power `pw`, as if printed on the bird at (p, h, c), usable now?
pub(super) fn promos_yellow_usable(s: &GameState, p: Seat, h: Habitat, c: usize, pw: Power) -> bool {
    let pl = s.player(p);
    match pw {
        Power::LayRowColumn => room_slots(pl, row_column_slots(pl, h, c)) != 0,
        Power::ActivatePredators => !pred_targets(s, p, slot_index(h, c), 0).is_empty(),
        Power::CachePerForestCost => true,
        Power::Dovekie => deck_nonempty(s) && s.seats().any(|q| yellow_birds(s.player(q)) > 0),
        Power::CopyYellow => copy_yellow_seats(s, p).iter().any(|&q| !yellow_targets(s, p, h, c, q).is_empty()),
        Power::PenguinPlay => deck_nonempty(s),
        Power::ResetCacheTwice { .. } => true,
        Power::CrestedTit => types_in_supply(pl).count_ones() == 5,
        Power::LayAdjNest { nest, .. } => adjacent(pl, h, c).iter().any(|&(bh, bc)| {
            nest_ok(bird(CardId(pl.slot(bh, bc).bird)).nest, nest_bit(nest)) && room_at(pl, bh, bc) > 0
        }),
        Power::TuckUpTo { .. } | Power::TuckHandCount { .. } => !pl.hand.is_empty(),
        Power::TuckDeckPer { per } => deck_nonempty(s) && per_count(s, p, h, c, per) > 0,
        Power::BonusPerOtherBonusBirds => s.seats().any(|q| q != p && bonus_birds(s.player(q)) > 0),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Starting powers
// ---------------------------------------------------------------------------

pub(super) fn push_promos_brown(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power, depth: u8) {
    let me = slot_index(h, c);
    match pw {
        Power::AllTuckIn { h: th } => {
            // Each player from you may tuck (Stop declines); you tuck from
            // the deck here if you did ([DECISION] P8).
            let order: SmallVec<[Frame; 5]> =
                s.seats_from(p).skip(1).map(|q| Frame::Power(PFrame::Promo(XFrame::RowTuck { p: q, h: th }))).collect();
            push_in_order(s, &order);
            let before = tucked_total(s.player(p));
            px(s, XFrame::WigeonCheck { p, slot: me, before });
            px(s, XFrame::RowTuck { p, h: th });
        }
        Power::DrawReveal { then } => {
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Reveal { p, slot: me, kind: RevealKind::Then(then) } })
        }
        Power::Stitchbird => {
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Reveal { p, slot: me, kind: RevealKind::Then(RevealThen::Beak) } });
            px(s, XFrame::PayOf { p, mask: ANY_FOOD, left: 1, min: 0, row: h });
        }
        Power::RollOpposite => super::asia::dice_pick(s, p, me, 1, 1, ANY_FOOD, RollUse::Opposite, false),
        Power::TrayCopy => {
            px(s, XFrame::TrayCopyPick { p, h, c: c as u8, depth });
            if deck_nonempty(s) {
                push(s, PFrame::TrayPrep { p });
            }
        }
        Power::CardNestLay2 => px(s, XFrame::CardNest { p }),
        Power::LayThisOthersNest { n, nest } => {
            let order: SmallVec<[Frame; 5]> = s
                .seats_from(p)
                .skip(1)
                .map(|q| Frame::Power(PFrame::LayNest { p: q, nests: nest_bit(nest), exclude: NOSLOT, second: false, decline: Decline::IfHurt }))
                .collect();
            push_in_order(s, &order);
            offer_lay(s, p, me, n, true);
        }
        Power::AdjBrown => px(s, XFrame::AdjPick { p, h, c: c as u8 }),
        Power::PrairieFalcon => px(s, XFrame::FalconPick { p, slot: me }),
        Power::DrawThenTuck => {
            push(s, PFrame::TuckHand { p, slot: me, then: None, depth: 0 });
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(p) });
        }
        Power::Tanager => px(s, XFrame::TanagerAsk { p }),
        Power::Surfbird => {
            push(s, PFrame::JacanaTake { p });
            let order: SmallVec<[Frame; 5]> = s.seats_from(p).map(|q| Frame::DrawDeck { dest: DrawDest::Hand(q) }).collect();
            push_in_order(s, &order);
        }
        Power::ScreechOwl => {
            // Rolling the feeder's dice rerolls all of them: a reset
            // (B:Laughing Gull 20251202); the second reset follows.
            s.stack.push(Frame::RollFeeder);
            let n = s.feeder_count();
            s.stack.push(Frame::RollDice { p, slot: me, n, mask: INV | RODENT, use_: RollUse::CacheEach, k: 0, got: 0 });
        }
        Power::CanadaJay => {
            px(s, XFrame::JayGain { p, slot: me });
            px(s, XFrame::JayCache { p, slot: me });
        }
        Power::AllLayOrDraw => px(s, XFrame::LayOrDraw { p }),
        Power::PenguinOf { food } => {
            let before = s.player(p).slot(h, c).cached[food as usize];
            push(s, PFrame::PredCheck { p, slot: me, food, before });
            for _ in 0..5 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Reveal { p, slot: me, kind: RevealKind::Count(food) } });
            }
        }
        Power::DeckLook { mode } => {
            s.drawn_owner = p;
            let (kind, stage) = match mode {
                LookMode::Scaup => (LookKind::Scaup, 0),
                LookMode::Gyrfalcon => (LookKind::Gyr, 2),
                LookMode::Dabchick => (LookKind::Dabchick, 1),
                LookMode::Crane => (LookKind::Crane, 1),
            };
            px(s, XFrame::LookKeep { p, slot: me, kind, stage });
            for _ in 0..mode.n() {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
        }
        Power::FoodTrayTuck2 { mask } => {
            px(s, XFrame::TrayTuckN { p, slot: me, left: 2, min_id: 0, n: 0 });
            px(s, XFrame::PayOf { p, mask, left: 1, min: 0, row: h });
        }
        Power::IvoryGull => px(s, XFrame::TopCheck { p, slot: me, kind: TopKind::Gull }),
        Power::GainDieIf { .. } => push(s, fg(p, ANY_FOOD, false)),
        Power::Pintail => {
            s.drawn_owner = p;
            px(s, XFrame::PintailMore { p, left: 2 });
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            push(s, PFrame::TuckHand { p, slot: me, then: None, depth: 0 });
        }
        Power::RollOutsideGainCache { food } => {
            s.stack.push(Frame::RollOutside { p, slot: me, food, effect: OutsideEffect::GainCache })
        }
        Power::PipingPlover => super::asia::dice_pick(s, p, me, 1, 1, INV, RollUse::Plover, false),
        Power::Ptarmigan => push(
            s,
            PFrame::FeederGain { p, mask: SEED | FRUIT, slot: me, mode: GainMode::CacheNoGain, decline: false, pred: false },
        ),
        Power::TrayCostTake { mask } => {
            px(s, XFrame::TrayCostPick { p, mask });
            if deck_nonempty(s) {
                push(s, PFrame::TrayPrep { p });
            }
        }
        Power::GiveFoodThen { mask, then } => px(s, XFrame::GiveFoodPick { p, slot: me, mask, then }),
        Power::TuckColumn => {
            let col = s.player(p).space_of(h, c) as u8;
            px(s, XFrame::TuckCol { p, col, min_h: 0, min_id: 0, n: 0 });
        }
        Power::ResetLayIfNo { .. } => {
            px(s, XFrame::PostReset { p, slot: me, kind: ResetKind::BlueDuck });
            s.stack.push(Frame::RollFeeder);
        }
        Power::Shelduck => {
            let pl = s.player(p);
            if adjacent(pl, h, c).iter().any(|&(bh, bc)| pl.slot(bh, bc).eggs > 0) {
                s.stack.push(draw_cards(p, 1));
            } else {
                offer_lay(s, p, me, 1, false);
            }
        }
        Power::GainIfFeederLacks { gain: g, .. } => gain(s, p, g, 1),
        Power::CacheFor { mask, then } => px(s, XFrame::CacheForPick { p, slot: me, mask, then }),
        Power::MayResetGain { mask } => px(s, XFrame::ResetAsk { p, mask }),
        Power::TopDiscardGain { food } => px(s, XFrame::TopCheck { p, slot: me, kind: TopKind::Gain(food) }),
        Power::EggToAdjDraw => px(s, XFrame::EiderPick { p, slot: me }),
        Power::OtherHasGain { food } => {
            gain(s, p, food, 1);
            predator_succeeded_by(s, p);
        }
        Power::PairGain => px(s, XFrame::PairPick { p }),
        Power::DiscardAllTuck3 => {
            let food = s.player(p).food;
            for f in 0..N_FOOD {
                for _ in 0..food[f] {
                    spend(s, p, Food::from_index(f), h);
                }
            }
            tuck_deck(s, p, me, 3);
        }
        Power::LayIfEggs23 => offer_lay(s, p, me, 1, false),
        Power::GainOthersEggFor { food } => {
            let order: SmallVec<[Frame; 5]> =
                s.seats_from(p).skip(1).map(|q| Frame::Power(PFrame::Promo(XFrame::EggForOpt { p: q, food }))).collect();
            push_in_order(s, &order);
            gain(s, p, food, 1);
        }
        Power::GainNotShown => {
            let mask = s.cfg.food_mask() & !shown(s);
            push(s, PFrame::GainChoice { p, left: 1, mask, min: 0 });
        }
        Power::Nightjar => {
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Reveal { p, slot: me, kind: RevealKind::Nightjar(0) } })
        }
        Power::TuckCopy => px(s, XFrame::TuckCopyPick { p, h, c: c as u8, depth }),
        Power::TrayTuckTotal { .. } => {
            px(s, XFrame::TrayTotalPick { p, slot: me, total: 0, min_id: 0, n: 0 });
            if s.tray.iter().any(|&b| b == NO_BIRD) && deck_nonempty(s) {
                px(s, XFrame::RefillAsk { p });
            }
        }
        Power::PointsLuck => {
            s.drawn_owner = p;
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Reveal { p, slot: me, kind: RevealKind::Luck } });
        }
        Power::ResetEachGain => {
            px(s, XFrame::PostReset { p, slot: me, kind: ResetKind::Sunbird });
            s.stack.push(Frame::RollFeeder);
        }
        Power::ResourceFor2Dice => px(s, XFrame::ResPay { p, slot: me }),
        pw => panic!("push_brown on non-brown power {pw:?}"),
    }
}

pub(super) fn push_promos_white(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power, copied: bool) {
    let me = slot_index(h, c);
    match pw {
        // Every player gains something: offered (Q11, as Titicaca Grebe).
        Power::BonusDraftN | Power::DiscardDraft | Power::ParadiseFlycatcher | Power::AllBonusPlus1 if copied => {
            promos_white_yes(s, p, h, c, pw)
        }
        Power::BonusDraftN | Power::DiscardDraft | Power::ParadiseFlycatcher | Power::AllBonusPlus1 => {
            push(s, PFrame::OfferWhite { p, h, c: c as u8 })
        }
        // Using them affects other players (Q11; [DECISION] P46, review D1):
        // a feeder reset, deck tucks (the deck shrinks; behind a flocking
        // bird they open Merlin), eggs for everyone, bonus cards given,
        // passed or shared, the Siskin's offers to the others.
        Power::Pyrrhuloxia
        | Power::TuckDeckPer { .. }
        | Power::AllLayEachNest { .. }
        | Power::PrairieChicken
        | Power::BonusKeepGive
        | Power::BonusPass
        | Power::Siskin
            if copied =>
        {
            promos_white_yes(s, p, h, c, pw)
        }
        Power::TuckDeckPer { per } if per_count(s, p, h, c, per) == 0 => {}
        Power::Pyrrhuloxia
        | Power::TuckDeckPer { .. }
        | Power::AllLayEachNest { .. }
        | Power::PrairieChicken
        | Power::BonusKeepGive
        | Power::BonusPass
        | Power::Siskin => push(s, PFrame::OfferWhite { p, h, c: c as u8 }),
        Power::RosyFinch => {
            px(s, XFrame::BonusScoreKeep { p, slot: me });
            draw_bonus(s, p, 2, true);
        }
        Power::Florican => {
            px(s, XFrame::BonusScorePick { p, slot: me });
            draw_bonus(s, p, 3, true);
        }
        Power::PlayPlus { h: ph, then } => {
            let th = ph.unwrap_or(h);
            s.stack.push(Frame::PlayPick { p, src: PlaySrc::Plus(th, then, me) });
        }
        Power::PlayFromTray => s.stack.push(Frame::PlayPick { p, src: PlaySrc::Tray }),
        Power::WhipPoorWill => {
            px(s, XFrame::WhipKeep { p, h });
            draw_bonus(s, p, 2, true);
        }
        Power::VirginiaRail => px(s, XFrame::RailDiscard { p, min_id: 0, n: 0 }),
        Power::TuckForBonus => px(s, XFrame::TuckBonus { p, slot: me, left: 5, min_id: 0, n: 0 }),
        Power::BonusSwapPlus1 => px(s, XFrame::BonusSwap { p, min: 0, n: 0 }),
        Power::BonusGiveDraw2 => px(s, XFrame::PetrelGive { p, slot: me, stage: 0, b: 0 }),
        Power::BonusForFish => px(s, XFrame::BonusFish { p, slot: me, left: 3, min: 0, n: 0 }),
        Power::BonusCycle => {
            px(s, XFrame::BonusCyc { p, left: 2 });
            draw_bonus(s, p, 1, false);
        }
        Power::ShorePlover => {
            push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
            push(s, PFrame::DiscardEach { p, slot: me, mask: RODENT, left: 255, min: 0, n: 0, per: PerDiscard::Bonus2, zero_ok: true });
            draw_bonus(s, p, 2, true);
        }
        Power::Takahe => {
            if s.player(p).count_in(h) > 1 {
                push(s, PFrame::BonusDiscardN { p, left: 1, min: 0 });
            }
            draw_bonus(s, p, 2, false);
        }
        Power::TuckUpTo { max, then } => push(s, PFrame::TuckUpTo { p, slot: me, left: max, min_id: 0, n: 0, need: 0, then }),
        Power::AlpineSwift => {} // only when played with the action cube (engine)
        Power::NeighborTypes { left } => {
            let q = neighbor(s, p, left);
            if q != p {
                let m = types_in_supply(s.player(q)) & s.cfg.food_mask();
                for f in 0..N_FOOD {
                    if m >> f & 1 == 1 {
                        gain(s, p, Food::from_index(f), 1);
                    }
                }
            }
        }
        Power::BonusSwap4Draw => {
            s.stack.push(draw_cards(p, 1));
            px(s, XFrame::ShearSwap { p });
        }
        Power::BonusRedraw => {
            px(s, XFrame::BaliMore { p, left: 3 });
            draw_bonus(s, p, 1, true);
        }
        Power::Jackdaw => {
            let r = s.round as usize;
            if r < 4 && s.goal_taken >> r & 1 == 0 {
                // The tile is cached (1 point); with a real goal the round
                // scores none and later rounds get 1 more turn (§PR-3.3).
                s.goal_taken |= 1 << r;
                s.goals[r] = Goal::NoGoal;
                s.player_mut(p).slot_mut(h, c).goal_tile = true;
            }
        }
        Power::FishOwl => {
            px(s, XFrame::FishOwlPay { p, slot: me });
            draw_bonus(s, p, 1, false);
        }
        Power::BonusFromDiscard3 => {
            px(s, XFrame::KeepPublic { p });
            for _ in 0..3 {
                s.stack.push(Frame::BonusDiscardDraw { p });
            }
        }
        pw => panic!("push_when_played on non-white power {pw:?}"),
    }
}

/// An offered promo WHEN PLAYED power, accepted.
pub(super) fn promos_white_yes(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power) {
    let me = slot_index(h, c);
    match pw {
        Power::PrairieChicken => {
            px(s, XFrame::ChickenKeep { p });
            draw_bonus(s, p, 2, true);
        }
        Power::Pyrrhuloxia => {
            px(s, XFrame::PostReset { p, slot: me, kind: ResetKind::Pyrrhuloxia });
            s.stack.push(Frame::RollFeeder);
        }
        Power::AllLayEachNest { nest } => {
            let order: SmallVec<[Seat; 5]> = s.seats_from(p).collect();
            for &q in order.iter().rev() {
                let slots = slots_where(s.player(q), |_, _, sl| bird(CardId(sl.bird)).nest.matches(nest));
                lay_each(s, q, slots, true);
            }
        }
        Power::TuckDeckPer { per } => {
            let n = per_count(s, p, h, c, per);
            tuck_deck(s, p, me, n);
        }
        Power::BonusKeepGive => {
            px(s, XFrame::BonusGive { p, stage: 0 });
            draw_bonus(s, p, 2, true);
        }
        Power::BonusPass => {
            px(s, XFrame::BonusPassPick { owner: p, k: 0 });
            draw_bonus(s, p, 2, false);
        }
        Power::Siskin => siskin_next(s, p, me, 1, 0),
        Power::BonusDraftN => {
            push(s, PFrame::BonusDraft { owner: p, k: 0 });
            draw_bonus(s, p, s.n() as u32, true);
        }
        Power::DiscardDraft => {
            // The discard pile is shuffled: its top is no longer known.
            s.discard_top = [NO_BIRD; 4];
            push(s, PFrame::PoolPick { owner: p, k: 0 });
            for _ in 0..s.n() + 1 {
                s.stack.push(Frame::DiscardToPool);
            }
        }
        Power::ParadiseFlycatcher => {
            let mut order: SmallVec<[Frame; 24]> = SmallVec::new();
            let all = s.cfg.food_mask();
            let seats: SmallVec<[Seat; 6]> = s.seats_from(p).chain(std::iter::once(p)).collect();
            for q in seats {
                order.push(Frame::Power(PFrame::GainChoice { p: q, left: 1, mask: all, min: 0 }));
                order.push(Frame::Power(PFrame::LayNest { p: q, nests: 0, exclude: NOSLOT, second: false, decline: Decline::IfHurt }));
                order.push(Frame::DrawDeck { dest: DrawDest::Hand(q) });
            }
            push_in_order(s, &order);
        }
        Power::AllBonusPlus1 => {
            let order: SmallVec<[Seat; 5]> = s.seats_from(p).collect();
            s.stack.push(Frame::DrawBonus { p, to_limbo: false });
            for &q in order.iter().rev() {
                s.stack.push(Frame::DrawBonus { p: q, to_limbo: false });
            }
        }
        pw => panic!("OfferWhite on {pw:?}"),
    }
}

fn siskin_next(s: &mut GameState, owner: Seat, slot: u8, k: u8, got: u8) {
    if k < s.n() {
        px(s, XFrame::SiskinGive { owner, slot, k, got });
    } else if got < 3 {
        tuck_deck(s, owner, slot, 2);
    }
}

pub(super) fn push_promos_teal(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power) {
    let me = slot_index(h, c);
    match pw {
        Power::ResetDrawSeed => {
            px(s, XFrame::PostReset { p, slot: me, kind: ResetKind::Teal });
            s.stack.push(Frame::RollFeeder);
        }
        Power::MountainQuail => {
            px(s, XFrame::PostReset { p, slot: me, kind: ResetKind::Quail });
            s.stack.push(Frame::RollFeeder);
        }
        Power::MoveEggs4 => px(s, XFrame::EggMove { p, left: 4, from: NOSLOT, min_src: 0, min_dst: 0, srcs: 0, dsts: 0 }),
        Power::Grosbeak => add_cache(s, p, h, c, Food::Seed, 2),
        Power::Puffin => {
            let n = dice_outside(s);
            s.stack.push(Frame::RollDice { p, slot: me, n, mask: FISH, use_: RollUse::Puffin, k: 0, got: 0 });
        }
        Power::DiscardEach { mask, max, per } => {
            let left = max.min(room_at(s.player(p), h, c));
            push(s, PFrame::DiscardEach { p, slot: me, mask, left, min: 0, n: 0, per, zero_ok: false });
        }
        Power::TuckDeckPer { per } => {
            let n = per_count(s, p, h, c, per);
            tuck_deck(s, p, me, n);
        }
        Power::CacheForDice => px(s, XFrame::JackdawCache { p, slot: me, left: 3, min: 0, n: 0 }),
        Power::TealCubesTuckDeck { h: ch } => {
            let n = max_other_cubes(s, p, ch) as u32;
            tuck_deck(s, p, me, n);
        }
        Power::Kiwi => add_cache(s, p, h, c, Food::Invertebrate, 2),
        Power::PheasantLay => offer_lay(s, p, me, 3, false),
        Power::CurlewLay => offer_lay(s, p, me, 2, false),
        Power::Snipe => {
            let n = s.player(p).cubes_on.iter().filter(|&&k| k > 0).count();
            s.drawn_owner = p;
            px(s, XFrame::LookKeep { p, slot: me, kind: LookKind::Snipe, stage: 0 });
            for _ in 0..n {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
        }
        Power::ColumnLay => {
            let cols = filled_cols(s.player(p));
            px(s, XFrame::ColLay { p, cols });
        }
        Power::TuckHandCount { food } => px(s, XFrame::TuckCount { p, slot: me, food }),
        pw => panic!("push_teal on {pw:?}"),
    }
}

/// Push game-end power `pw` as if printed on the bird at (p, h, c).
pub(super) fn push_promos_yellow(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power) {
    let me = slot_index(h, c);
    match pw {
        Power::LayRowColumn => {
            let slots = row_column_slots(s.player(p), h, c);
            lay_each(s, p, slots, false);
        }
        Power::ActivatePredators => px(s, XFrame::PredPick { p, slot: me, done: 0 }),
        Power::CachePerForestCost => {
            // [inv] and [fruit] cached score the same ([DECISION] P7).
            let pl = s.player(p);
            let n = (0..pl.birds_in(Habitat::Forest))
                .filter(|&b| {
                    let cd = CardId(pl.slot(Habitat::Forest, b).bird);
                    cost_has(cd, Food::Invertebrate) || cost_has(cd, Food::Fruit)
                })
                .count() as u8;
            add_cache(s, p, h, c, Food::Invertebrate, n);
        }
        Power::Dovekie => {
            // The player with the most game-end birds: the count is all
            // that matters ([DECISION] P9, as E2).
            let n = s.seats().map(|q| yellow_birds(s.player(q))).max().unwrap_or(0);
            s.drawn_owner = p;
            px(s, XFrame::DrawnDiscard { p });
            s.stack.push(Frame::PlayPick { p, src: PlaySrc::Drawn(me, false) });
            for _ in 0..n {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
        }
        Power::CopyYellow => {
            let seats = copy_yellow_seats(s, p);
            let ok: SmallVec<[Seat; 3]> = seats.into_iter().filter(|&q| !yellow_targets(s, p, h, c, q).is_empty()).collect();
            if ok.len() == 1 {
                px(s, XFrame::CopyYellowPick { p, h, c: c as u8, q: ok[0] });
            } else {
                px(s, XFrame::CopyYellowSeat { p, h, c: c as u8 });
            }
        }
        Power::Wagtail => {}
        Power::PenguinPlay => {
            s.drawn_owner = p;
            px(s, XFrame::DrawnDiscard { p });
            s.stack.push(Frame::PlayPick { p, src: PlaySrc::Drawn(me, true) });
            for _ in 0..5 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
        }
        Power::ResetCacheTwice { mask } => {
            for _ in 0..2 {
                push(s, PFrame::CacheAllTake { p, slot: me, mask });
                s.stack.push(Frame::RollFeeder);
            }
        }
        Power::CrestedTit => add_cache(s, p, h, c, WILD_CACHE, 4),
        Power::LayAdjNest { nest, n } => {
            let pl = s.player(p);
            let targets: SmallVec<[(Habitat, usize); 6]> = adjacent(pl, h, c)
                .into_iter()
                .filter(|&(bh, bc)| nest_ok(bird(CardId(pl.slot(bh, bc).bird)).nest, nest_bit(nest)))
                .collect();
            for (bh, bc) in targets {
                offer_lay(s, p, slot_index(bh, bc), n, true);
            }
        }
        Power::TuckUpTo { max, then } => push(s, PFrame::TuckUpTo { p, slot: me, left: max, min_id: 0, n: 0, need: 0, then }),
        Power::TuckHandCount { food } => px(s, XFrame::TuckCount { p, slot: me, food }),
        Power::TuckDeckPer { per } => {
            let n = per_count(s, p, h, c, per);
            tuck_deck(s, p, me, n);
        }
        Power::BonusPerOtherBonusBirds => {
            let n = s.seats().filter(|&q| q != p).map(|q| bonus_birds(s.player(q))).max().unwrap_or(0);
            if n > 0 {
                push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
                draw_bonus(s, p, n, true);
            }
        }
        pw => panic!("push_yellow on {pw:?}"),
    }
}

// ---------------------------------------------------------------------------
// Pink powers (§PR-4)
// ---------------------------------------------------------------------------

/// Has a player other than `q` and the active player an unused pink of the
/// same kind that `q`'s own effect would open (Q11: then `q` is offered)?
fn other_unused(s: &GameState, q: Seat, f: impl Fn(Power) -> bool) -> bool {
    s.seats().filter(|&o| o != q && o != s.active).any(|o| {
        let pl = s.player(o);
        pl.birds().any(|(h, c, sl)| f(power_of(CardId(sl.bird))) && pl.pink_spent >> slot_index(h, c) & 1 == 0)
    })
}

pub(super) fn promos_pink_matches(s: &GameState, q: Seat, slot: u8, pw: Power, t: PinkTrigger) -> Option<bool> {
    let (h, c) = slot_of(slot);
    let pl = s.player(q);
    let room = room_at(pl, h, c) > 0;
    let cache_pink = |p: Power| matches!(p, Power::PinkCache { .. });
    match (pw, t) {
        (Power::PinkCache { from_supply: false, .. }, PinkTrigger::Cache) => (pl.total_food() > 0).then_some(false),
        (Power::PinkCache { from_supply: true, .. }, PinkTrigger::Cache) => Some(!other_unused(s, q, cache_pink)),
        (Power::PinkUpgrade, PinkTrigger::Upgrade(m)) => {
            let ok = m & 0x3f != 0 || (m >> 6 & 1 == 1 && room) || (m >> 7 & 1 == 1 && s.upgrade_card != NO_BIRD);
            ok.then_some(false)
        }
        (Power::PinkResetEot { .. }, PinkTrigger::Reset(_)) => Some(false),
        (Power::PinkPlayed { cond }, PinkTrigger::Played(card)) => {
            let b = bird(CardId(card));
            match cond {
                PlayedCond::StarNest => (b.nest == Nest::Wild && has_room(pl, nest_bit(Nest::Wild), NOSLOT)).then_some(false),
                PlayedCond::Cost3 => (score::food_cost_count(&b.cost) == 3 && any_card_to_draw(s)).then_some(true),
                PlayedCond::White => (b.color == PowerColor::White).then_some(false),
            }
        }
        (Power::PinkPlayLay { h: ph }, PinkTrigger::Play(th)) => (ph == th && room).then_some(!egg_can_hurt(s, q)),
        (Power::PinkGain { food }, PinkTrigger::Gain(f)) => {
            (f == food).then_some(!other_unused(s, q, |p| p == Power::PinkGain { food }))
        }
        (Power::PinkBonus, PinkTrigger::BonusDraw) => Some(!other_unused(s, q, |p| p == Power::PinkBonus)),
        (Power::PinkDrawEot { tray }, PinkTrigger::DrawAction) => Some(!tray),
        (Power::PinkFlockTuck, PinkTrigger::FlockTuck) => deck_nonempty(s).then_some(false),
        _ => None,
    }
}

/// Resolve a promo pink power (already marked used).
pub(super) fn start_promos_pink(s: &mut GameState, q: Seat, slot: u8, pw: Power) {
    let (h, c) = slot_of(slot);
    match pw {
        Power::PinkCache { from_supply: false, .. } => {
            s.player_mut(q).eot_pink |= 1 << slot;
            px(s, XFrame::PinkCacheFood { q, slot });
        }
        Power::PinkCache { from_supply: true, .. } => add_cache(s, q, h, c, WILD_CACHE, 1),
        Power::PinkUpgrade => {
            let m = s.upgrade_open;
            for f in 0..N_FOOD {
                if m >> f & 1 == 1 {
                    add_cache(s, q, h, c, Food::from_index(f), 1);
                }
            }
            if m >> 6 & 1 == 1 && room_at(s.player(q), h, c) > 0 {
                lay_this(s, q, slot);
            }
            if m >> 7 & 1 == 1 && s.upgrade_card != NO_BIRD && s.discard.contains(CardId(s.upgrade_card)) {
                // "That card": only the first Scrub-Jay gets it ([DECISION] P12).
                let cd = CardId(s.upgrade_card);
                s.discard.remove(cd);
                s.upgrade_card = NO_BIRD;
                tuck_public(s, q, slot, cd);
            }
        }
        Power::PinkResetEot { .. } | Power::PinkDrawEot { .. } => s.player_mut(q).eot_pink |= 1 << slot,
        Power::PinkPlayed { cond } => match cond {
            PlayedCond::StarNest => push(
                s,
                PFrame::LayNest { p: q, nests: nest_bit(Nest::Wild), exclude: NOSLOT, second: false, decline: Decline::Never },
            ),
            PlayedCond::Cost3 => s.stack.push(draw_cards(q, 1)),
            PlayedCond::White => push(s, fg(q, ANY_FOOD, false)),
        },
        Power::PinkPlayLay { .. } => lay_this(s, q, slot),
        Power::PinkGain { food } => gain(s, q, food, 1),
        Power::PinkBonus => {
            s.player_mut(q).eot_pink |= 1 << slot;
            s.stack.push(Frame::DrawBonus { p: q, to_limbo: false });
        }
        Power::PinkFlockTuck => {
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p: q, slot } });
            predator_succeeded_by(s, q);
        }
        pw => panic!("start_pink on {pw:?}"),
    }
}

/// The end-of-turn part of a promo pink.
pub(super) fn push_promos_eot_pink(s: &mut GameState, q: Seat, slot: u8, pw: Power) {
    match pw {
        Power::PinkCache { .. } => push(s, fg(q, ANY_FOOD, false)),
        Power::PinkResetEot { cache: false } => push(s, fg(q, ANY_FOOD, false)),
        Power::PinkResetEot { cache: true } => {
            push(s, PFrame::FeederGain { p: q, mask: ANY_FOOD, slot, mode: GainMode::CacheNoGain, decline: false, pred: false })
        }
        Power::PinkBonus => push(s, PFrame::BonusDiscardN { p: q, left: 1, min: 0 }),
        Power::PinkDrawEot { tray: false } => s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(q) }),
        Power::PinkDrawEot { tray: true } => {
            px(s, XFrame::TrayTakeAny { q });
            // An empty tray is refilled first (the card says so).
            if s.tray_cards().next().is_none() {
                for k in (0..3).rev() {
                    s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k) });
                }
            }
        }
        pw => panic!("push_eot_pink on {pw:?}"),
    }
}

// ---------------------------------------------------------------------------
// Revealed deck cards (DrawDest::Reveal, §PR-2.3)
// ---------------------------------------------------------------------------

/// Card `cd` was drawn from the deck for `p`'s power at `slot` and is shown.
pub fn reveal(s: &mut GameState, p: Seat, slot: u8, kind: RevealKind, cd: CardId) {
    let (h, c) = slot_of(slot);
    let inv = cost_has(cd, Food::Invertebrate);
    match kind {
        RevealKind::Then(then) => match then {
            RevealThen::GainCacheInv => {
                s.discard_push(cd);
                if inv {
                    gain(s, p, Food::Invertebrate, 1);
                    add_cache(s, p, h, c, Food::Invertebrate, 1);
                }
            }
            RevealThen::GainInv => {
                s.discard_push(cd);
                if inv {
                    gain(s, p, Food::Invertebrate, 1);
                }
            }
            RevealThen::Fernbird => {
                if !inv {
                    s.discard_push(cd);
                } else if room_at(s.player(p), h, c) > 0 {
                    s.drawn_owner = p;
                    s.drawn.insert(cd);
                    s.held_public.insert(cd);
                    px(s, XFrame::FernAsk { p, slot });
                } else {
                    let pl = s.player_mut(p);
                    pl.hand.insert(cd);
                    pl.hand_public.insert(cd);
                }
            }
            RevealThen::Beak => {
                s.discard_push(cd);
                let left = matches!(bird(cd).beak, crate::data::Beak::Left | crate::data::Beak::Both | crate::data::Beak::LeftLeft);
                offer_lay(s, p, slot, if left { 2 } else { 1 }, false);
            }
            RevealThen::Copy => {
                s.discard_push(cd);
                if copy_ok(s, p, h, c, cd, 0) {
                    px(s, XFrame::MayCopy { p, h, c: c as u8, card: cd.0, depth: 1 });
                }
            }
        },
        RevealKind::Count(food) => {
            s.discard_push(cd);
            let n = bird(cd).cost.food[food as usize];
            add_cache(s, p, h, c, food, n);
        }
        RevealKind::Nightjar(k) => {
            s.discard_push(cd);
            if bird(cd).lives_in(Habitat::Forest) {
                add_cache(s, p, h, c, Food::Invertebrate, 1);
                if s.deck.is_empty() && s.discard.is_empty() {
                    predator_succeeded_by(s, p);
                } else {
                    s.stack.push(Frame::DrawDeck { dest: DrawDest::Reveal { p, slot, kind: RevealKind::Nightjar(k.saturating_add(1)) } });
                }
            } else if k > 0 {
                predator_succeeded_by(s, p);
            }
        }
        RevealKind::Luck => {
            s.drawn.insert(cd);
            s.held_public.insert(cd);
            if s.drawn.len() >= 3 || !deck_nonempty(s) {
                luck_resolve(s, p, slot);
            } else {
                px(s, XFrame::LuckAsk { p, slot });
            }
        }
    }
}

/// Luzon Bleeding-Heart stops: tuck the cards if their points total less
/// than 6, else discard them.
fn luck_resolve(s: &mut GameState, p: Seat, slot: u8) {
    let cards: SmallVec<[CardId; 3]> = s.drawn.iter().collect();
    let total: u32 = cards.iter().map(|&cd| bird(cd).points as u32).sum();
    s.drawn = CardSet::EMPTY;
    for &cd in &cards {
        s.held_public.remove(cd);
    }
    if total < 6 {
        for &cd in &cards {
            tuck_public(s, p, slot, cd);
        }
    } else {
        for &cd in &cards {
            s.discard_push(cd);
        }
    }
}

// ---------------------------------------------------------------------------
// Rolls (RollUse::Opposite / Plover / CacheEach / Puffin)
// ---------------------------------------------------------------------------

fn face_foods(s: &GameState, face: Face) -> u8 {
    let (a, b) = face.foods();
    let mut m = 1u8 << a as u8;
    if let Some(b) = b {
        m |= 1 << b as u8;
    }
    m & s.cfg.food_mask()
}

/// Distribution of a promo roll outcome (`Outcome::Count`).
pub fn promo_roll_distribution(s: &GameState, n: u8, mask: u8, use_: RollUse) -> Vec<(Outcome, f64)> {
    let faces = s.cfg.die_faces();
    match use_ {
        RollUse::Opposite => {
            let mut acc: Vec<(u8, f64)> = Vec::new();
            for &f in faces {
                let x = face_foods(s, f) | face_foods(s, opposite(f));
                match acc.iter_mut().find(|(m, _)| *m == x) {
                    Some(e) => e.1 += 1.0 / 6.0,
                    None => acc.push((x, 1.0 / 6.0)),
                }
            }
            acc.sort_by_key(|e| e.0);
            acc.into_iter().map(|(x, pr)| (Outcome::Count(x), pr)).collect()
        }
        RollUse::Plover => {
            let k = faces.iter().filter(|f| face_foods(s, **f) & mask != 0).count() as f64 / 6.0;
            let hit = 1.0 - (1.0 - k).powi(3);
            vec![(Outcome::Count(0), 1.0 - hit), (Outcome::Count(mask), hit)]
        }
        RollUse::Puffin => {
            // Fish over 3 rolls of the same n dice: binomial(3n, k/6).
            let m = 3 * n as i32;
            let k = faces.iter().filter(|f| f.gives(Food::Fish)).count() as f64 / 6.0;
            let choose = |j: i32| (1..=j).fold(1.0f64, |a, i| a * (m - j + i) as f64 / i as f64);
            (0..=m).map(|j| (Outcome::Count(j as u8), choose(j) * k.powi(j) * (1.0 - k).powi(m - j))).collect()
        }
        RollUse::CacheEach => {
            let keep = shown_mask(s, mask);
            let mut acc: Vec<(u8, f64)> = Vec::new();
            for (o, pr) in crate::engine::dice_distribution_for(n, faces) {
                let Outcome::Dice(d) = o else { unreachable!() };
                let x = FACES.iter().filter(|f| d[**f as usize] > 0).fold(0u8, |m, &f| m | (face_foods(s, f) & keep));
                match acc.iter_mut().find(|(m, _)| *m == x) {
                    Some(e) => e.1 += pr,
                    None => acc.push((x, pr)),
                }
            }
            acc.sort_by_key(|e| e.0);
            acc.into_iter().map(|(x, pr)| (Outcome::Count(x), pr)).collect()
        }
        _ => unreachable!(),
    }
}

pub fn promo_roll_sample<R: rand::Rng>(s: &GameState, n: u8, mask: u8, use_: RollUse, rng: &mut R) -> Outcome {
    let faces = s.cfg.die_faces();
    match use_ {
        RollUse::Opposite => {
            let f = faces[rng.gen_range(0..6)];
            Outcome::Count(face_foods(s, f) | face_foods(s, opposite(f)))
        }
        RollUse::Plover => {
            let hit = (0..3).any(|_| face_foods(s, faces[rng.gen_range(0..6)]) & mask != 0);
            Outcome::Count(if hit { mask } else { 0 })
        }
        RollUse::Puffin => Outcome::Count((0..3 * n).filter(|_| faces[rng.gen_range(0..6)].gives(Food::Fish)).count() as u8),
        RollUse::CacheEach => {
            let keep = shown_mask(s, mask);
            let mut x = 0u8;
            for _ in 0..n {
                x |= face_foods(s, faces[rng.gen_range(0..6)]) & keep;
            }
            Outcome::Count(x)
        }
        _ => unreachable!(),
    }
}

/// The foods a Western Screech-Owl roll reports: every food shown when
/// Americas' reset pinks read them (the roll is a reset, [DECISION] P25,
/// review D3), else only the cacheable ones.
fn shown_mask(s: &GameState, mask: u8) -> u8 {
    if s.cfg.reset_pinks() {
        0xFF
    } else {
        mask
    }
}

pub fn promo_roll_result(s: &mut GameState, p: Seat, slot: u8, mask: u8, use_: RollUse, x: u8) {
    let (h, c) = slot_of(slot);
    match use_ {
        RollUse::Opposite => {
            let m = x & mask;
            if m.count_ones() == 1 {
                gain(s, p, Food::from_index(m.trailing_zeros() as usize), 1);
            } else if m != 0 {
                push(s, PFrame::GainChoice { p, left: 1, mask: m, min: 0 });
            }
        }
        RollUse::Plover => {
            if x != 0 {
                add_cache(s, p, h, c, Food::Invertebrate, 1);
                predator_succeeded_by(s, p);
            }
        }
        RollUse::Puffin => {
            if x > 0 {
                add_cache(s, p, h, c, Food::Fish, x);
                predator_succeeded_by(s, p);
            }
        }
        RollUse::CacheEach => {
            // The feeder's own dice were rolled: a reset for the reset pinks.
            if s.cfg.reset_pinks() && !s.round_end {
                let a = s.actor;
                s.pending_reset |= 1 << a.0;
                s.reset_foods[a.idx()] |= x;
            }
            let x = x & mask; // the cacheable foods among those shown
            let mut any = false;
            for f in [Food::Invertebrate, Food::Rodent] {
                if x >> f as u8 & 1 == 1 {
                    add_cache(s, p, h, c, f, 1);
                    any = true;
                }
            }
            if any {
                predator_succeeded_by(s, p);
            }
        }
        _ => unreachable!(),
    }
}

// ---------------------------------------------------------------------------
// Decisions
// ---------------------------------------------------------------------------

pub(super) fn promos_legal(s: &GameState, x: &XFrame, out: &mut SmallVec<[Step; 32]>) {
    use XFrame::*;
    match *x {
        MayCopy { .. } | TanagerAsk { .. } | ResetAsk { .. } | RefillAsk { .. } | FernAsk { .. } => {
            out.push(Step::Yes);
            out.push(Step::No);
        }
        TrayCopyPick { .. } => {
            for cd in s.tray_cards().filter(|&cd| bird(cd).color == PowerColor::Brown) {
                out.push(Step::Card(cd));
            }
        }
        CardNest { p } => {
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
        }
        Lay2On { p, nests } => {
            for (h, c, sl) in s.player(p).birds() {
                if nest_ok(bird(CardId(sl.bird)).nest, nests) && room_at(s.player(p), h, c) > 0 {
                    out.push(Step::Slot(h, c as u8));
                }
            }
        }
        AdjPick { p, h, c } => {
            for (bh, bc) in adj_brown_targets(s, p, h, c as usize) {
                out.push(Step::Slot(bh, bc as u8));
            }
        }
        FalconPick { .. } => {
            for cd in tray_small(s, 65) {
                out.push(Step::Card(cd));
            }
            if feeder_offers(s, RODENT) || s.feeder_uniform() {
                out.push(Step::Food(Food::Rodent));
            }
        }
        TanagerGain { got, .. } => {
            for face in FACES {
                if s.feeder[face as usize] == 0 {
                    continue;
                }
                let (a, b) = face.foods();
                for f in [Some(a), b].into_iter().flatten() {
                    if (INV | FRUIT) >> f as u8 & 1 == 1 && got >> f as u8 & 1 == 0 {
                        out.push(Step::Die(face, f));
                    }
                }
            }
            if s.feeder_uniform() {
                out.push(Step::Reset);
            }
            if got != 0 {
                out.push(Step::Stop);
            }
        }
        JayCache { p, .. } => {
            for &f in s.cfg.foods() {
                if s.player(p).food[f as usize] > 0 {
                    out.push(Step::Food(f));
                }
            }
            out.push(Step::Stop);
        }
        LayOrDraw { .. } => {
            out.push(Step::Action(2));
            out.push(Step::Action(3));
        }
        LookKeep { kind, stage, .. } => {
            if s.drawn.is_empty() {
                return;
            }
            match stage {
                0 => {
                    out.push(Step::Yes);
                    out.push(Step::No);
                }
                2 if kind == LookKind::Gyr => {
                    for cd in s.drawn.iter().filter(|&cd| small(cd.0, 100)) {
                        out.push(Step::Card(cd));
                    }
                    // Nothing below 100 cm: no tuck (the rest go on top).
                    if out.is_empty() {
                        out.push(Step::Stop);
                    }
                }
                _ => {
                    for cd in s.drawn.iter() {
                        out.push(Step::Card(cd));
                    }
                }
            }
        }
        TopOrder { .. } => {
            for cd in s.drawn.iter() {
                out.push(Step::Card(cd));
            }
        }
        TrayTuckN { left, min_id, n, .. } => {
            if left > 0 {
                for cd in s.tray_cards().filter(|cd| cd.0 >= min_id) {
                    out.push(Step::Card(cd));
                }
            }
            if n >= 1 {
                out.push(Step::Stop);
            }
        }
        PayOf { p, mask, left, min, .. } => {
            let fs: SmallVec<[Food; 6]> = foods_in(s, mask).collect();
            for &f in &fs {
                if (f as u8) < min || avail(s, p, f) == 0 {
                    continue;
                }
                let rest: u32 = fs.iter().filter(|&&g| g as u8 >= f as u8).map(|&g| avail(s, p, g)).sum();
                if rest >= left as u32 {
                    out.push(Step::Food(f));
                }
            }
        }
        GullCache { .. } => {
            if let Some(cd) = discard_top(s) {
                let cost = bird(cd).cost;
                for &f in s.cfg.foods() {
                    if cost.wild > 0 || cost.food[f as usize] > 0 {
                        out.push(Step::Food(f));
                    }
                }
            }
        }
        PintailMore { left, .. } => {
            if s.drawn.is_empty() {
                return;
            }
            if left > 0 && deck_nonempty(s) {
                out.push(Step::Yes);
            }
            out.push(Step::No);
        }
        TrayCostPick { mask, .. } => {
            for cd in s.tray_cards() {
                if (0..5).any(|f| mask >> f & 1 == 1 && bird(cd).cost.food[f] > 0) {
                    out.push(Step::Card(cd));
                }
            }
        }
        GiveFoodPick { p, mask, .. } => {
            for f in foods_in(s, mask) {
                if s.player(p).food[f as usize] > 0 {
                    out.push(Step::Food(f));
                }
            }
        }
        GiveFoodSeat { p, .. } => {
            for q in s.seats().filter(|&q| q != p) {
                out.push(Step::Seat(q));
            }
        }
        TuckCol { p, col, min_h, min_id, n } => {
            let pl = s.player(p);
            if pl.hand.iter().any(|cd| cd.0 >= min_id) {
                for h in HABITATS.iter().filter(|&&h| h as u8 >= min_h) {
                    if let Some(b) = pl.bird_at_space(*h, col as usize) {
                        out.push(Step::Slot(*h, b as u8));
                    }
                }
            }
            if n >= 1 {
                out.push(Step::Stop);
            }
        }
        TuckColCard { p, min_id, .. } => {
            for cd in s.player(p).hand.iter().filter(|cd| cd.0 >= min_id) {
                out.push(Step::Card(cd));
            }
        }
        CacheForPick { p, mask, .. } => {
            for f in foods_in(s, mask) {
                if s.player(p).food[f as usize] > 0 {
                    out.push(Step::Food(f));
                }
            }
        }
        LayIn { p, h } => {
            let pl = s.player(p);
            for b in 0..pl.birds_in(h) {
                if room_at(pl, h, b) > 0 {
                    out.push(Step::Slot(h, b as u8));
                }
            }
        }
        EiderPick { p, slot } => {
            let (h, c) = slot_of(slot);
            if s.player(p).slot(h, c).eggs > 0 {
                for (bh, bc) in eider_targets(s.player(p), h, c) {
                    out.push(Step::Slot(bh, bc as u8));
                }
            }
        }
        PairPick { .. } => {
            for face in FACES {
                if s.feeder[face as usize] >= 2 {
                    let (a, b) = face.foods();
                    out.push(Step::Die(face, a));
                    if let Some(b) = b {
                        out.push(Step::Die(face, b));
                    }
                }
            }
            if s.feeder_uniform() {
                out.push(Step::Reset);
            }
        }
        EggForOpt { p, .. } => {
            let pl = s.player(p);
            let mut any = false;
            for (h, c, sl) in pl.birds() {
                if sl.eggs > 0 {
                    out.push(Step::Slot(h, c as u8));
                    any = true;
                }
            }
            if any {
                out.push(Step::Stop);
            }
        }
        TuckCopyPick { p, .. } => {
            for cd in s.player(p).hand.iter().filter(|&cd| bird(cd).color == PowerColor::Brown) {
                out.push(Step::Card(cd));
            }
        }
        TrayTotalPick { total, min_id, .. } => {
            for cd in s.tray_cards().filter(|cd| cd.0 >= min_id && total + star_ws(*cd) < 45) {
                out.push(Step::Card(cd));
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        LuckAsk { .. } => {
            out.push(Step::Yes);
            out.push(Step::No);
        }
        ResPay { p, .. } => {
            let pl = s.player(p);
            for &f in s.cfg.foods() {
                if avail(s, p, f) > 0 {
                    out.push(Step::Food(f));
                }
            }
            for (h, c, sl) in pl.birds() {
                if sl.eggs > 0 {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            for cd in pl.hand.iter() {
                out.push(Step::Card(cd));
            }
        }
        BonusScoreKeep { .. } | BonusScorePick { .. } | ChickenKeep { .. } | KeepPublic { .. } => {
            for b in s.bonus_limbo.iter() {
                out.push(Step::Bonus(b));
            }
        }
        WhipKeep { p, .. } => {
            for b in s.bonus_limbo.iter() {
                out.push(Step::Bonus(b));
            }
            let food: u32 = s.cfg.foods().iter().map(|&f| avail(s, p, f)).sum();
            if s.bonus_limbo.len() >= 2 && food >= 2 {
                out.push(Step::Yes);
            }
        }
        RailDiscard { p, min_id, .. } => {
            for cd in s.player(p).hand.iter().filter(|cd| cd.0 >= min_id) {
                out.push(Step::Card(cd));
            }
            out.push(Step::Stop);
        }
        TuckBonus { p, left, min_id, .. } => {
            if left > 0 {
                for cd in s.player(p).hand.iter().filter(|cd| cd.0 >= min_id) {
                    out.push(Step::Card(cd));
                }
            }
            out.push(Step::Stop);
        }
        BonusSwap { p, min, .. } => {
            for b in s.player(p).bonus.iter().filter(|b| b.0 >= min) {
                out.push(Step::Bonus(b));
            }
            out.push(Step::Stop);
        }
        BonusGive { p, stage } => {
            if stage == 0 {
                for b in s.bonus_limbo.iter() {
                    out.push(Step::Bonus(b));
                }
            } else if !s.bonus_limbo.is_empty() {
                for q in s.seats().filter(|&q| q != p) {
                    out.push(Step::Seat(q));
                }
            }
        }
        BonusPassPick { owner, k } => {
            let m = Seat((owner.0 + k) % s.n());
            for b in s.player(m).bonus.iter() {
                out.push(Step::Bonus(b));
            }
        }
        PetrelGive { p, stage, .. } => {
            if stage == 0 {
                for b in s.player(p).bonus.iter() {
                    out.push(Step::Bonus(b));
                }
                out.push(Step::Stop);
            } else {
                for q in s.seats().filter(|&q| q != p) {
                    out.push(Step::Seat(q));
                }
            }
        }
        BonusFish { p, left, min, .. } => {
            if left > 0 {
                for b in s.player(p).bonus.iter().filter(|b| b.0 >= min) {
                    out.push(Step::Bonus(b));
                }
            }
            out.push(Step::Stop);
        }
        BonusCyc { p, left } => {
            if left > 0 && bonus_pool_any(s) {
                for b in s.player(p).bonus.iter() {
                    out.push(Step::Bonus(b));
                }
            }
            out.push(Step::Stop);
        }
        SiskinGive { owner, k, .. } => {
            let m = Seat((owner.0 + k) % s.n());
            for &f in s.cfg.foods() {
                if s.player(m).food[f as usize] > 0 {
                    out.push(Step::Food(f));
                }
            }
            out.push(Step::Stop);
        }
        ShearSwap { p } | FishOwlPay { p, .. } => {
            for b in s.player(p).bonus.iter() {
                out.push(Step::Bonus(b));
            }
            out.push(Step::Stop);
        }
        BaliMore { left, .. } => {
            if s.bonus_limbo.is_empty() {
                return;
            }
            if left > 0 && bonus_pool_any(s) {
                out.push(Step::Yes);
            }
            out.push(Step::No);
        }
        QuailPick { .. } => {
            for face in FACES {
                if s.feeder[face as usize] > 0 {
                    out.push(Step::Die(face, face.foods().0));
                }
            }
        }
        EggMove { p, from, min_src, min_dst, srcs, dsts, .. } => {
            let pl = s.player(p);
            if from == NOSLOT {
                for (h, c, sl) in pl.birds() {
                    let i = slot_index(h, c);
                    if i >= min_src && sl.eggs > 0 && dsts >> i & 1 == 0 && egg_dsts(pl, i, srcs | 1 << i, dsts, i == min_src, min_dst) {
                        out.push(Step::Slot(h, c as u8));
                    }
                }
                out.push(Step::Stop);
            } else {
                for (h, c, _) in pl.birds() {
                    let i = slot_index(h, c);
                    if ok_dst(pl, i, srcs | 1 << from, from == min_src && srcs >> from & 1 == 1, min_dst) {
                        out.push(Step::Slot(h, c as u8));
                    }
                }
            }
        }
        JackdawCache { p, left, min, n, .. } => {
            if left > 0 {
                for &f in s.cfg.foods() {
                    if f as u8 >= min && s.player(p).food[f as usize] > 0 {
                        out.push(Step::Food(f));
                    }
                }
            }
            if n >= 1 {
                out.push(Step::Stop);
            }
        }
        ColLay { p, cols } => {
            let pl = s.player(p);
            for col in 0..ROW_LEN {
                if cols >> col & 1 == 0 {
                    continue;
                }
                let before = out.len();
                for h in HABITATS {
                    if let Some(b) = pl.bird_at_space(h, col) {
                        if room_at(pl, h, b) > 0 {
                            out.push(Step::Slot(h, b as u8));
                        }
                    }
                }
                if out.len() > before {
                    if egg_can_hurt(s, p) {
                        out.push(Step::Stop);
                    }
                    return;
                }
            }
        }
        TuckCount { p, .. } => {
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
        }
        PredPick { p, slot, done } => {
            for i in pred_targets(s, p, slot, done) {
                let (h, c) = slot_of(i);
                out.push(Step::Slot(h, c as u8));
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        CopyYellowSeat { p, h, c } => {
            for q in copy_yellow_seats(s, p) {
                if !yellow_targets(s, p, h, c as usize, q).is_empty() {
                    out.push(Step::Seat(q));
                }
            }
        }
        CopyYellowPick { p, h, c, q } => {
            for i in yellow_targets(s, p, h, c as usize, q) {
                let (th, tc) = slot_of(i);
                out.push(Step::Slot(th, tc as u8));
            }
        }
        PinkCacheFood { q, .. } => {
            for &f in s.cfg.foods() {
                if s.player(q).food[f as usize] > 0 {
                    out.push(Step::Food(f));
                }
            }
        }
        TrayTakeAny { .. } => {
            for cd in s.tray_cards() {
                out.push(Step::Card(cd));
            }
        }
        RowTuck { p, h } => {
            let pl = s.player(p);
            if !pl.hand.is_empty() {
                for b in 0..pl.birds_in(h) {
                    out.push(Step::Slot(h, b as u8));
                }
                out.push(Step::Stop);
            }
        }
        RowTuckCard { p, .. } => {
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
        }
        JayGain { .. } | TopCheck { .. } | PostReset { .. } | MagpieSecond { .. } | PlusAfter { .. } | PredWin { .. }
        | DrawnDiscard { .. } | WigeonCheck { .. } => {}
    }
}

fn tucked_total(pl: &Player) -> u8 {
    pl.birds().map(|(_, _, sl)| sl.tucked as u32).sum::<u32>().min(255) as u8
}

fn bonus_pool_any(s: &GameState) -> bool {
    !s.bonus_deck.is_empty() || !s.bonus_discard.is_empty()
}

/// May an egg go to slot `i` (a bird with room, not a source)? `same_src`:
/// the move continues the last source, so targets go in non-decreasing order.
fn ok_dst(pl: &Player, i: u8, srcs: u16, same_src: bool, min_dst: u8) -> bool {
    let (h, c) = slot_of(i);
    c < pl.birds_in(h) && srcs >> i & 1 == 0 && room_at(pl, h, c) > 0 && (!same_src || i >= min_dst)
}

fn egg_dsts(pl: &Player, _src: u8, srcs: u16, _dsts: u16, same_src: bool, min_dst: u8) -> bool {
    (0..15u8).any(|i| ok_dst(pl, i, srcs, same_src, min_dst))
}

pub(super) fn promos_apply(s: &mut GameState, x: XFrame, step: Step) {
    use XFrame::*;
    if egg_move_apply(s, x, step) {
        return;
    }
    match (x, step) {
        (MayCopy { p, h, c, card, depth }, Step::Yes) => push_brown_power(s, p, h, c as usize, power_of(CardId(card)), depth),
        (MayCopy { .. }, Step::No) => {}
        (TrayCopyPick { p, h, c, depth }, Step::Card(cd)) => {
            take_tray(s, cd);
            s.discard_push(cd);
            if copy_ok(s, p, h, c as usize, cd, depth) {
                px(s, MayCopy { p, h, c, card: cd.0, depth: depth + 1 });
            }
        }
        (CardNest { p }, Step::Card(cd)) => {
            discard_hand(s, p, cd);
            let nests = match bird(cd).nest {
                Nest::Wild => 0,
                Nest::NoNest => return,
                n => nest_bit(n),
            };
            px(s, Lay2On { p, nests });
        }
        (Lay2On { p, .. }, Step::Slot(h, c)) => offer_lay(s, p, slot_index(h, c as usize), 2, false),
        (AdjPick { p, .. }, Step::Slot(h, c)) => push_brown(s, p, h, c as usize),
        (FalconPick { p, slot }, Step::Card(cd)) => {
            tuck_tray(s, p, slot, cd);
            predator_succeeded_by(s, p);
        }
        (FalconPick { p, slot }, Step::Food(_)) => {
            push(s, PFrame::FeederGain { p, mask: RODENT, slot, mode: GainMode::CacheNoGain, decline: false, pred: true })
        }
        (TanagerAsk { p }, st) => {
            px(s, TanagerGain { p, got: 0 });
            if st == Step::Yes {
                s.stack.push(Frame::RollFeeder);
            }
        }
        (TanagerGain { p, mut got }, Step::Die(face, f)) => {
            s.feeder[face as usize] -= 1;
            gain(s, p, f, 1);
            fed(s, p, f);
            got |= 1 << f as u8;
            if got & (INV | FRUIT) == INV | FRUIT {
                tanager_finish(s, p, got);
            } else {
                px(s, TanagerGain { p, got });
            }
            if s.feeder_count() == 0 {
                s.stack.push(Frame::RollFeeder);
            }
        }
        (TanagerGain { p, got }, Step::Reset) => {
            px(s, TanagerGain { p, got });
            s.stack.push(Frame::RollFeeder);
        }
        (TanagerGain { p, got }, Step::Stop) => tanager_finish(s, p, got),
        (JayCache { p, slot }, Step::Food(f)) => {
            s.player_mut(p).food[f as usize] -= 1;
            let (h, c) = slot_of(slot);
            add_cache(s, p, h, c, f, 1);
        }
        (JayCache { .. }, Step::Stop) => {}
        (LayOrDraw { p }, Step::Action(a)) => {
            let order: SmallVec<[Frame; 5]> = s
                .seats_from(p)
                .map(|q| {
                    if a == 2 {
                        Frame::Power(PFrame::LayNest { p: q, nests: 0, exclude: NOSLOT, second: false, decline: Decline::IfHurt })
                    } else {
                        Frame::DrawDeck { dest: DrawDest::Hand(q) }
                    }
                })
                .collect();
            push_in_order(s, &order);
        }
        (LookKeep { p, slot, kind, .. }, Step::Yes) => px(s, LookKeep { p, slot, kind, stage: 1 }),
        (LookKeep { p, slot, kind, .. }, Step::No) => px(s, LookKeep { p, slot, kind, stage: 2 }),
        (LookKeep { p, kind, .. }, Step::Stop) => look_rest(s, p, kind, false),
        (LookKeep { p, slot, kind, stage }, Step::Card(cd)) => {
            s.drawn.remove(cd);
            match stage {
                1 => {
                    let pl = s.player_mut(p);
                    pl.hand.insert(cd);
                    if s.held_public.contains(cd) {
                        s.held_public.remove(cd);
                        s.player_mut(p).hand_public.insert(cd);
                    }
                }
                2 => {
                    // Tucked unseen by others, except the Gyrfalcon's (it is
                    // checked against 100 cm: shown).
                    let (h, c) = slot_of(slot);
                    s.player_mut(p).slot_mut(h, c).tucked += 1;
                    s.tucked.insert(cd);
                    if kind == LookKind::Gyr || s.held_public.contains(cd) {
                        s.tucked_public.insert(cd);
                    } else {
                        s.know_only(cd, 1 << p.0);
                    }
                    s.held_public.remove(cd);
                    tucked_by(s, p);
                    if kind == LookKind::Gyr {
                        predator_succeeded_by(s, p);
                    }
                }
                _ => {
                    // Stage 3: this one goes on top (Dabchick).
                    put_on_top(s, p, cd, 0);
                }
            }
            match (kind, stage) {
                (LookKind::Dabchick, 1) => px(s, LookKeep { p, slot, kind, stage: 3 }),
                _ => look_rest(s, p, kind, stage == 3),
            }
        }
        (TopOrder { p, placed }, Step::Card(cd)) => {
            s.drawn.remove(cd);
            put_on_top(s, p, cd, placed);
            if !s.drawn.is_empty() {
                px(s, TopOrder { p, placed: placed + 1 });
            }
        }
        (TrayTuckN { p, slot, left, n, .. }, Step::Card(cd)) => {
            tuck_tray(s, p, slot, cd);
            px(s, TrayTuckN { p, slot, left: left - 1, min_id: cd.0 + 1, n: n + 1 });
        }
        (TrayTuckN { .. }, Step::Stop) => {}
        (PayOf { p, mask, left, row, .. }, Step::Food(f)) => {
            // The next payment goes under a SeedSource decision of this one.
            if left > 1 {
                px(s, PayOf { p, mask, left: left - 1, min: f as u8, row });
            }
            spend(s, p, f, row);
        }
        (GullCache { p, slot }, Step::Food(f)) => {
            let (h, c) = slot_of(slot);
            add_cache(s, p, h, c, f, 1);
        }
        (PintailMore { p, left }, Step::Yes) => {
            let cards: SmallVec<[CardId; 2]> = s.drawn.iter().collect();
            s.drawn = CardSet::EMPTY;
            for cd in cards {
                s.held_public.remove(cd);
                s.discard_push(cd);
            }
            px(s, PintailMore { p, left: left - 1 });
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
        }
        (PintailMore { p, .. }, Step::No) => drawn_to_hand(s, p),
        (TrayCostPick { p, .. }, Step::Card(cd)) => {
            take_tray(s, cd);
            let pl = s.player_mut(p);
            pl.hand.insert(cd);
            pl.hand_public.insert(cd);
        }
        (GiveFoodPick { p, slot, then, .. }, Step::Food(f)) => px(s, GiveFoodSeat { p, slot, food: f, then }),
        (GiveFoodSeat { p, slot, food, then }, Step::Seat(q)) => {
            s.player_mut(p).food[food as usize] -= 1;
            gain(s, q, food, 1);
            match then {
                GiveThen::TuckLay => {
                    offer_lay(s, p, slot, 1, true);
                    tuck_deck(s, p, slot, 1);
                }
                GiveThen::Lay2 => offer_lay(s, p, slot, 2, false),
            }
        }
        (TuckCol { p, col, min_id, n, .. }, Step::Slot(h, c)) => {
            px(s, TuckColCard { p, col, min_h: h as u8 + 1, slot: slot_index(h, c as usize), min_id, n });
        }
        (TuckCol { p, n, .. }, Step::Stop) => {
            if n >= 1 {
                s.stack.push(draw_cards(p, 1));
            }
        }
        (TuckColCard { p, col, min_h, slot, n, .. }, Step::Card(cd)) => {
            px(s, TuckCol { p, col, min_h, min_id: cd.0 + 1, n: n + 1 });
            tuck_from_hand(s, p, slot, cd);
        }
        (CacheForPick { p, slot, then, .. }, Step::Food(f)) => {
            s.player_mut(p).food[f as usize] -= 1;
            let (h, c) = slot_of(slot);
            add_cache(s, p, h, c, f, 1);
            match then {
                CacheThen::LayThis => offer_lay(s, p, slot, 1, true),
                CacheThen::LayIn(lh) => px(s, LayIn { p, h: lh }),
                CacheThen::Draw => s.stack.push(draw_cards(p, 1)),
            }
        }
        (LayIn { p, .. }, Step::Slot(h, c)) => offer_lay(s, p, slot_index(h, c as usize), 1, true),
        (ResetAsk { p, mask }, st) => {
            push(s, fg(p, mask, false));
            if st == Step::Yes {
                s.stack.push(Frame::RollFeeder);
            }
        }
        (EiderPick { p, slot }, Step::Slot(h, c)) => {
            let (mh, mc) = slot_of(slot);
            s.player_mut(p).slot_mut(mh, mc).eggs -= 1;
            add_egg(s, p, h, c as usize, 1);
            s.stack.push(draw_cards(p, 1));
        }
        (PairPick { p }, Step::Die(face, f)) => {
            s.feeder[face as usize] -= 1;
            gain(s, p, f, 1);
            fed(s, p, f);
            if s.feeder_count() == 0 {
                s.stack.push(Frame::RollFeeder);
            }
        }
        (PairPick { p }, Step::Reset) => {
            px(s, PairPick { p });
            s.stack.push(Frame::RollFeeder);
        }
        (EggForOpt { p, food }, Step::Slot(h, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs -= 1;
            gain(s, p, food, 1);
        }
        (EggForOpt { .. }, Step::Stop) => {}
        (TuckCopyPick { p, h, c, depth }, Step::Card(cd)) => {
            tuck_hand_public(s, p, slot_index(h, c as usize), cd);
            if copy_ok(s, p, h, c as usize, cd, depth) {
                px(s, MayCopy { p, h, c, card: cd.0, depth: depth + 1 });
            }
        }
        (RefillAsk { .. }, Step::Yes) => {
            for k in (0..3).rev() {
                if s.tray[k] == NO_BIRD {
                    s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k as u8) });
                }
            }
        }
        (RefillAsk { .. }, Step::No) => {}
        (TrayTotalPick { p, slot, total, n, .. }, Step::Card(cd)) => {
            tuck_tray(s, p, slot, cd);
            px(s, TrayTotalPick { p, slot, total: total + star_ws(cd), min_id: cd.0 + 1, n: n + 1 });
        }
        (TrayTotalPick { p, n, .. }, Step::Stop) => {
            if n >= 1 {
                predator_succeeded_by(s, p);
            }
        }
        (LuckAsk { p, slot }, Step::Yes) => {
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Reveal { p, slot, kind: RevealKind::Luck } })
        }
        (LuckAsk { p, slot }, Step::No) => luck_resolve(s, p, slot),
        (ResPay { p, slot }, st) => {
            let (h, c) = slot_of(slot);
            match st {
                Step::Food(f) => spend(s, p, f, h),
                Step::Slot(eh, ec) => s.player_mut(p).slot_mut(eh, ec as usize).eggs -= 1,
                Step::Card(cd) => discard_hand(s, p, cd),
                _ => unreachable!(),
            }
            let before = s.player(p).slot(h, c).cached_total() as u8;
            px(s, MagpieSecond { p, slot, before });
            push(s, PFrame::FeederGain { p, mask: ANY_FOOD, slot, mode: GainMode::MayCache, decline: false, pred: false });
        }
        (BonusScoreKeep { p, slot }, Step::Bonus(b)) => {
            limbo_keep(s, p, b);
            let rest: SmallVec<[BonusId; 2]> = s.bonus_limbo.iter().collect();
            let mut pts = 0u8;
            for o in rest {
                pts = pts.saturating_add(bonus_now(s, p, o));
            }
            limbo_discard_all(s);
            offer_lay(s, p, slot, pts, true);
        }
        (BonusScorePick { p, slot }, Step::Bonus(b)) => {
            let pts = bonus_now(s, p, b);
            limbo_discard_all(s);
            let (h, c) = slot_of(slot);
            add_cache(s, p, h, c, Food::Seed, pts);
        }
        (WhipKeep { p, .. }, Step::Bonus(b)) => {
            limbo_keep(s, p, b);
            limbo_discard_all(s);
        }
        (WhipKeep { p, h }, Step::Yes) => {
            for b in s.bonus_limbo.iter().collect::<SmallVec<[BonusId; 2]>>() {
                limbo_keep(s, p, b);
            }
            px(s, PayOf { p, mask: ANY_FOOD, left: 2, min: 0, row: h });
        }
        (ChickenKeep { p }, Step::Bonus(b)) => {
            limbo_keep(s, p, b);
            s.shared_bonus.0 |= s.bonus_limbo.0;
            for q in 0..MAX_PLAYERS {
                s.players[q].bonus_seen.0 &= !s.bonus_limbo.0;
            }
            s.bonus_limbo = Default::default();
        }
        (RailDiscard { p, n, .. }, Step::Card(cd)) => {
            discard_hand(s, p, cd);
            px(s, RailDiscard { p, min_id: cd.0 + 1, n: n + 1 });
        }
        (RailDiscard { p, n, .. }, Step::Stop) => s.stack.push(draw_cards(p, n + 1)),
        (TuckBonus { p, slot, left, n, .. }, Step::Card(cd)) => {
            px(s, TuckBonus { p, slot, left: left - 1, min_id: cd.0 + 1, n: n + 1 });
            tuck_from_hand(s, p, slot, cd);
        }
        (TuckBonus { p, n, .. }, Step::Stop) => tuck_bonus_finish(s, p, n),
        (BonusSwap { p, n, .. }, Step::Bonus(b)) => {
            bonus_discard_hand(s, p, b);
            px(s, BonusSwap { p, min: b.0 + 1, n: n + 1 });
        }
        (BonusSwap { p, n, .. }, Step::Stop) => draw_bonus(s, p, n as u32 + 1, false),
        (BonusGive { p, .. }, Step::Bonus(b)) => {
            limbo_keep(s, p, b);
            px(s, BonusGive { p, stage: 1 });
        }
        (BonusGive { p, .. }, Step::Seat(q)) => {
            for b in s.bonus_limbo.iter().collect::<SmallVec<[BonusId; 2]>>() {
                s.bonus_limbo.remove(b);
                s.player_mut(p).bonus_seen.remove(b);
                s.player_mut(q).bonus.insert(b);
                s.bonus_left_hand(b);
                s.player_mut(p).gave_bonus.insert(b);
            }
        }
        (BonusPassPick { owner, k }, Step::Bonus(b)) => {
            let m = Seat((owner.0 + k) % s.n());
            give_bonus(s, m, m.next(s.n()), b);
            bonus_pass_next(s, owner, k);
        }
        (PetrelGive { p, slot, .. }, Step::Bonus(b)) => px(s, PetrelGive { p, slot, stage: 1, b: b.0 }),
        (PetrelGive { .. }, Step::Stop) => {}
        (PetrelGive { p, slot, b, .. }, Step::Seat(q)) => {
            give_bonus(s, p, q, BonusId(b));
            offer_lay(s, p, slot, 1, true);
            draw_bonus(s, p, 2, false);
        }
        (BonusFish { p, slot, left, n, .. }, Step::Bonus(b)) => {
            bonus_discard_hand(s, p, b);
            px(s, BonusFish { p, slot, left: left - 1, min: b.0 + 1, n: n + 1 });
        }
        (BonusFish { p, slot, n, .. }, Step::Stop) => bonus_fish_finish(s, p, slot, n),
        (BonusCyc { p, left }, Step::Bonus(b)) => {
            bonus_discard_hand(s, p, b);
            px(s, BonusCyc { p, left: left - 1 });
            draw_bonus(s, p, 1, false);
        }
        (BonusCyc { .. }, Step::Stop) => {}
        (SiskinGive { owner, slot, k, got }, Step::Food(f)) => {
            let m = Seat((owner.0 + k) % s.n());
            s.player_mut(m).food[f as usize] -= 1;
            gain(s, owner, f, 1);
            siskin_next(s, owner, slot, k + 1, got + 1);
            for _ in 0..2 {
                push(s, PFrame::LayNest { p: m, nests: 0, exclude: NOSLOT, second: false, decline: Decline::IfHurt });
            }
        }
        (SiskinGive { owner, slot, k, got }, Step::Stop) => siskin_next(s, owner, slot, k + 1, got),
        (ShearSwap { p }, Step::Bonus(b)) => {
            bonus_discard_hand(s, p, b);
            push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
            draw_bonus(s, p, 4, true);
        }
        (ShearSwap { .. }, Step::Stop) => {}
        (BaliMore { p, left }, Step::Yes) => {
            limbo_discard_all(s);
            px(s, BaliMore { p, left: left - 1 });
            draw_bonus(s, p, 1, true);
        }
        (BaliMore { p, .. }, Step::No) => {
            for b in s.bonus_limbo.iter().collect::<SmallVec<[BonusId; 1]>>() {
                limbo_keep(s, p, b);
            }
        }
        (FishOwlPay { p, slot }, Step::Bonus(b)) => {
            bonus_discard_hand(s, p, b);
            let (h, c) = slot_of(slot);
            add_cache(s, p, h, c, Food::Fish, 3);
        }
        (FishOwlPay { .. }, Step::Stop) => {}
        (KeepPublic { p }, Step::Bonus(b)) => {
            limbo_keep(s, p, b);
            s.bonus_public.insert(b);
            for q in 0..MAX_PLAYERS {
                s.players[q].bonus_seen.remove(b);
            }
            limbo_discard_all(s);
        }
        (QuailPick { p, slot }, Step::Die(face, _)) => {
            let k = s.feeder[face as usize];
            s.feeder[face as usize] = 0;
            offer_lay(s, p, slot, k, false);
            // An emptied feeder refills at once ([DECISION] P29): before the
            // egg choice (a decision never sees an empty feeder).
            if s.feeder_count() == 0 {
                s.stack.push(Frame::RollFeeder);
            }
        }
        (EggMove { .. }, Step::Stop) => {}
        (JackdawCache { p, slot, left, n, .. }, Step::Food(f)) => {
            s.player_mut(p).food[f as usize] -= 1;
            let (h, c) = slot_of(slot);
            add_cache(s, p, h, c, f, 1);
            px(s, JackdawCache { p, slot, left: left - 1, min: f as u8, n: n + 1 });
        }
        (JackdawCache { p, n, .. }, Step::Stop) => jackdaw_finish(s, p, n),
        (ColLay { p, cols }, Step::Slot(h, c)) => {
            let col = s.player(p).space_of(h, c as usize);
            let rest = cols & !(1 << col);
            if rest != 0 {
                px(s, ColLay { p, cols: rest });
            }
            add_egg(s, p, h, c as usize, 1);
        }
        (ColLay { .. }, Step::Stop) => {}
        (TuckCount { p, slot, food }, Step::Card(cd)) => {
            tuck_hand_public(s, p, slot, cd);
            let n = bird(cd).cost.food[food as usize];
            if n > 0 {
                let (h, c) = slot_of(slot);
                add_cache(s, p, h, c, food, n);
                predator_succeeded_by(s, p);
            }
        }
        (PredPick { p, slot, done }, Step::Slot(h, c)) => {
            let i = slot_index(h, c as usize);
            px(s, PredPick { p, slot, done: done | 1 << i });
            px(s, PredWin { p, slot, before: s.pred_wins });
            push_brown(s, p, h, c as usize);
        }
        (PredPick { .. }, Step::Stop) => {}
        (CopyYellowSeat { p, h, c }, Step::Seat(q)) => px(s, CopyYellowPick { p, h, c, q }),
        (CopyYellowPick { p, h, c, q }, Step::Slot(th, tc)) => {
            let pw = power_of(CardId(s.player(q).slot(th, tc as usize).bird));
            push_yellow_power(s, p, h, c as usize, pw);
        }
        (PinkCacheFood { q, slot }, Step::Food(f)) => {
            s.player_mut(q).food[f as usize] -= 1;
            let (h, c) = slot_of(slot);
            add_cache(s, q, h, c, f, 1);
        }
        (TrayTakeAny { q }, Step::Card(cd)) => {
            take_tray(s, cd);
            let pl = s.player_mut(q);
            pl.hand.insert(cd);
            pl.hand_public.insert(cd);
        }
        (FernAsk { p, slot }, Step::Yes) => {
            let cards: SmallVec<[CardId; 1]> = s.drawn.iter().collect();
            s.drawn = CardSet::EMPTY;
            for cd in cards {
                s.held_public.remove(cd);
                s.discard_push(cd);
            }
            offer_lay(s, p, slot, 1, true);
        }
        (FernAsk { p, .. }, Step::No) => drawn_to_hand(s, p),
        (RowTuck { p, h }, Step::Slot(_, c)) => px(s, RowTuckCard { p, slot: slot_index(h, c as usize) }),
        (RowTuck { .. }, Step::Stop) => {}
        (RowTuckCard { p, slot }, Step::Card(cd)) => tuck_from_hand(s, p, slot, cd),
        (x, st) => panic!("promo step {st:?} on {x:?}"),
    }
}

/// `EggMove` steps (kept apart: two phases share one frame).
pub(super) fn egg_move_apply(s: &mut GameState, x: XFrame, step: Step) -> bool {
    let XFrame::EggMove { p, left, from, min_src, min_dst, srcs, dsts } = x else { return false };
    let Step::Slot(h, c) = step else { return false };
    let i = slot_index(h, c as usize);
    if from == NOSLOT {
        let md = if i == min_src && srcs >> i & 1 == 1 { min_dst } else { 0 };
        px(s, XFrame::EggMove { p, left, from: i, min_src: i, min_dst: md, srcs: srcs | 1 << i, dsts });
    } else {
        let (fh, fc) = slot_of(from);
        s.player_mut(p).slot_mut(fh, fc).eggs -= 1;
        s.player_mut(p).slot_mut(h, c as usize).eggs += 1;
        if left > 1 {
            px(s, XFrame::EggMove { p, left: left - 1, from: NOSLOT, min_src: from, min_dst: i, srcs, dsts: dsts | 1 << i });
        }
    }
    true
}

fn tanager_finish(s: &mut GameState, p: Seat, got: u8) {
    if got == 0 {
        return;
    }
    // Every other player may gain 1 [inv] or [fruit] (self-only: chosen, not offered).
    let order: SmallVec<[Frame; 5]> = s
        .seats_from(p)
        .skip(1)
        .map(|q| Frame::Power(PFrame::GainChoice { p: q, left: 1, mask: INV | FRUIT, min: 0 }))
        .collect();
    push_in_order(s, &order);
}

fn drawn_to_hand(s: &mut GameState, p: Seat) {
    let cards: SmallVec<[CardId; 4]> = s.drawn.iter().collect();
    s.drawn = CardSet::EMPTY;
    for cd in cards {
        let public = s.held_public.contains(cd);
        s.held_public.remove(cd);
        let pl = s.player_mut(p);
        pl.hand.insert(cd);
        if public {
            pl.hand_public.insert(cd);
        }
    }
}

/// Put `cd` (held by `p`, out of every pile) back on the deck at depth
/// `at` of the known top cards (§PR-2.2). `p` knows it.
fn put_on_top(s: &mut GameState, p: Seat, cd: CardId, at: u8) {
    s.held_public.remove(cd);
    s.deck.insert(cd);
    // Placed by the putter's choice: only the putter knows it (W2).
    s.know_only(cd, 1 << p.0);
    let at = (at as usize).min(s.deck_top.len() - 1);
    let mut v: SmallVec<[u16; 8]> = s.deck_top.iter().copied().filter(|&c| c != NO_BIRD).collect();
    v.insert(at.min(v.len()), cd.0);
    for (i, slot) in s.deck_top.iter_mut().enumerate() {
        *slot = v.get(i).copied().unwrap_or(NO_BIRD);
    }
    // A known card pushed below the tracked top cards is somewhere in the
    // deck: nobody knows where any more (review W2).
    for &c in v.iter().skip(s.deck_top.len()) {
        s.forget(CardId(c), 0);
    }
}

/// After the keep / tuck of a `LookKeep`: the rest of `drawn`.
fn look_rest(s: &mut GameState, p: Seat, kind: LookKind, top_done: bool) {
    match kind {
        LookKind::Scaup | LookKind::Gyr | LookKind::Crane => {
            if !s.drawn.is_empty() {
                px(s, XFrame::TopOrder { p, placed: 0 });
            }
        }
        LookKind::Dabchick if !top_done => {}
        LookKind::Dabchick | LookKind::Snipe => {
            let cards: SmallVec<[CardId; 4]> = s.drawn.iter().collect();
            s.drawn = CardSet::EMPTY;
            for cd in cards {
                s.held_public.remove(cd);
                s.discard_push(cd);
            }
        }
    }
}

fn bonus_pass_next(s: &mut GameState, owner: Seat, k: u8) {
    if k + 1 < s.n() {
        px(s, XFrame::BonusPassPick { owner, k: k + 1 });
    } else {
        push(s, PFrame::BonusDiscardN { p: owner, left: 1, min: 0 });
    }
}

fn tuck_bonus_finish(s: &mut GameState, p: Seat, n: u8) {
    if n > 0 {
        push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
        draw_bonus(s, p, n as u32, true);
    }
}

fn bonus_fish_finish(s: &mut GameState, p: Seat, slot: u8, n: u8) {
    let (h, c) = slot_of(slot);
    add_cache(s, p, h, c, Food::Fish, 3 * n);
    draw_bonus(s, p, 1, false);
}

fn jackdaw_finish(s: &mut GameState, p: Seat, n: u8) {
    for _ in 0..n {
        push(s, fg(p, ANY_FOOD, false));
    }
}

/// Automatic promo frames. None if `x` is not automatic.
pub(super) fn promos_settle(s: &mut GameState, x: XFrame) -> Option<bool> {
    use XFrame::*;
    Some(match x {
        JayGain { p, slot } => {
            s.stack.pop();
            let (h, c) = slot_of(slot);
            let m = (0..N_FOOD).filter(|&f| s.player(p).slot(h, c).cached[f] > 0).fold(0u8, |m, f| m | 1 << f)
                & s.cfg.food_mask();
            if m.count_ones() == 1 {
                gain(s, p, Food::from_index(m.trailing_zeros() as usize), 1);
            } else if m != 0 {
                push(s, PFrame::GainChoice { p, left: 1, mask: m, min: 0 });
            }
            true
        }
        TopCheck { p, slot, kind } => {
            if s.discard.is_empty() {
                s.stack.pop();
                return Some(true);
            }
            let Some(cd) = discard_top(s) else {
                // Not known since a shuffle: reveal it (§PR-2.4).
                s.stack.push(Frame::RevealTop);
                return Some(true);
            };
            s.stack.pop();
            match kind {
                TopKind::Gain(f) => {
                    if cost_has(cd, f) {
                        gain(s, p, f, 1);
                    }
                }
                TopKind::Gull => px(s, GullCache { p, slot }),
                TopKind::Take => {
                    s.discard.remove(cd);
                    let pl = s.player_mut(p);
                    pl.hand.insert(cd);
                    pl.hand_public.insert(cd);
                }
            }
            true
        }
        PostReset { p, slot, kind } => {
            s.stack.pop();
            let (h, c) = slot_of(slot);
            match kind {
                ResetKind::BlueDuck => {
                    if shown(s) >> Food::Rodent as u8 & 1 == 0 {
                        offer_lay(s, p, slot, 1, true);
                    }
                }
                ResetKind::Teal => {
                    let n = dice_giving(s, Food::Seed);
                    if n > 0 {
                        s.drawn_owner = p;
                        push(s, PFrame::DrawnTuckSome { p, slot, min_id: 0 });
                        s.stack.push(Frame::DrawCards { p, left: n, min_id: 0, eot: false, stop: false, to: DrawTo::Drawn });
                    }
                }
                ResetKind::Pyrrhuloxia => {
                    let mut k = 0u8;
                    for face in FACES {
                        if face.gives(Food::Seed) {
                            k += s.feeder[face as usize];
                            s.feeder[face as usize] = 0;
                        }
                    }
                    if k > 0 {
                        gain(s, p, Food::Seed, k);
                        fed(s, p, Food::Seed);
                    }
                    let left = s.feeder_count() as u32;
                    if left == 0 {
                        s.stack.push(Frame::RollFeeder);
                    }
                    tuck_deck(s, p, slot, left);
                }
                ResetKind::Quail => px(s, QuailPick { p, slot }),
                ResetKind::Sunbird => {
                    let order: SmallVec<[Frame; 5]> =
                        s.seats_from(p).map(|q| Frame::Power(fg(q, ANY_FOOD, q != p))).collect();
                    push_in_order(s, &order);
                }
            }
            let _ = (h, c);
            true
        }
        MagpieSecond { p, slot, before } => {
            s.stack.pop();
            let (h, c) = slot_of(slot);
            let cached = s.player(p).slot(h, c).cached_total() as u8 > before;
            let mode = if cached { GainMode::Normal } else { GainMode::Cache };
            push(s, PFrame::FeederGain { p, mask: ANY_FOOD, slot, mode, decline: false, pred: false });
            true
        }
        PlusAfter { p, h, col, me, then } => {
            s.stack.pop();
            let (mh, mc) = slot_of(me);
            let still = |s: &GameState, pw: fn(Power) -> bool| {
                mc < s.player(p).birds_in(mh) && pw(power_of(CardId(s.player(p).slot(mh, mc).bird)))
            };
            match then {
                PlusThen::Brown => {
                    let cd = CardId(s.player(p).slot(h, col as usize).bird);
                    if bird(cd).color == PowerColor::Brown && !cube_only(power_of(cd)) && brown_usable(s, p, h, col as usize) {
                        s.stack.push(Frame::OfferBrown { p, h, col });
                    }
                }
                PlusThen::Bonus => s.stack.push(Frame::DrawBonus { p, to_limbo: false }),
                PlusThen::LayBoth => {
                    if still(s, |pw| matches!(pw, Power::PlayPlus { then: PlusThen::LayBoth, .. })) && me != slot_index(h, col as usize) {
                        offer_lay(s, p, me, 1, true);
                    }
                    offer_lay(s, p, slot_index(h, col as usize), 1, true);
                }
                PlusThen::CacheSpent => {
                    if still(s, |pw| matches!(pw, Power::PlayPlus { then: PlusThen::CacheSpent, .. })) {
                        // Every food spent but [nectar], which scores on the
                        // spent-nectar space ([DECISION] P17).
                        let paid = s.last_paid;
                        for f in 0..5 {
                            if paid[f] > 0 {
                                add_cache(s, p, mh, mc, Food::from_index(f), paid[f]);
                            }
                        }
                    }
                }
            }
            true
        }
        PredWin { p, slot, before } => {
            s.stack.pop();
            if s.pred_wins != before {
                let (h, c) = slot_of(slot);
                add_cache(s, p, h, c, WILD_CACHE, 1);
            }
            true
        }
        WigeonCheck { p, slot, before } => {
            s.stack.pop();
            if tucked_total(s.player(p)) > before {
                tuck_deck(s, p, slot, 1);
            }
            true
        }
        DrawnDiscard { .. } => {
            s.stack.pop();
            let cards: SmallVec<[CardId; 8]> = s.drawn.iter().collect();
            s.drawn = CardSet::EMPTY;
            for cd in cards {
                s.held_public.remove(cd);
                s.discard_push(cd);
            }
            true
        }
        _ => return None,
    })
}

/// A decision frame that found nothing to do: keep chained powers going.
pub(super) fn promos_empty(s: &mut GameState, x: XFrame) {
    use XFrame::*;
    match x {
        TanagerGain { p, got } => tanager_finish(s, p, got),
        TuckCol { p, n, .. } if n >= 1 => s.stack.push(draw_cards(p, 1)),
        RailDiscard { p, n, .. } => s.stack.push(draw_cards(p, n + 1)),
        TuckBonus { p, n, .. } => tuck_bonus_finish(s, p, n),
        BonusSwap { p, n, .. } => draw_bonus(s, p, n as u32 + 1, false),
        BonusPassPick { owner, k } => bonus_pass_next(s, owner, k),
        BonusFish { p, slot, n, .. } => bonus_fish_finish(s, p, slot, n),
        SiskinGive { owner, slot, k, got } => siskin_next(s, owner, slot, k + 1, got),
        JackdawCache { p, n, .. } => jackdaw_finish(s, p, n),
        TrayTotalPick { p, n, .. } if n >= 1 => predator_succeeded_by(s, p),
        LookKeep { p, kind, stage, .. } => look_rest(s, p, kind, stage == 3),
        _ => {}
    }
}

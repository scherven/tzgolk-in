//! Per-bird power encodings (RULES-CORE §5). Hand-written; no card text is
//! reproduced here (DESIGN.md §5). Each arm names the birds it covers.
//!
//! Review protocol: a line is marked `// reviewed` only after an independent
//! agent has checked that encoding against the printed power text and the
//! bird's rulings. tools/status.py counts names on encoded and reviewed lines.

use crate::data::Nest;
use crate::frame::HuntTest;
use crate::ids::{Food, Habitat};

/// Food masks (bit = `Food as u8`).
pub const INV: u8 = 1 << Food::Invertebrate as u8;
pub const SEED: u8 = 1 << Food::Seed as u8;
pub const FISH: u8 = 1 << Food::Fish as u8;
pub const FRUIT: u8 = 1 << Food::Fruit as u8;
pub const RODENT: u8 = 1 << Food::Rodent as u8;
pub const NECTAR: u8 = 1 << Food::Nectar as u8;
/// The wild food icon. It includes [nectar] whenever nectar is in play
/// (RULES-OCEANIA §OC-2.1); masks are cut to the food types in play at run
/// time (`Config::food_mask`).
pub const ANY_FOOD: u8 = INV | SEED | FISH | FRUIT | RODENT | NECTAR;

/// What a tuck-from-hand power gives if the tuck happens (RULES-CORE §5.15).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TuckBenefit {
    /// Draw 1 card (tray or deck).
    Draw,
    /// Lay 1 egg on any of your birds.
    LayAny,
    /// Lay 1 egg on this bird.
    LayThis,
    /// Gain 1 food of one type in the mask, from the supply.
    Gain(u8),
    /// Draw 1 card at the end of the current player's turn (Snow Bunting,
    /// RULES-EUROPEAN §EU-3.4).
    DrawAtEndOfTurn,
    /// All players, you included, gain 1 of this food from the supply
    /// (Sulphur-Crested / Major Mitchell's Cockatoo, RULES-OCEANIA §OC-7.4).
    AllGain(Food),
    /// Lay up to 2 eggs on this bird; every other player may lay 1 egg
    /// (Noisy Miner, §OC-7.4).
    Lay2ThisOthersLay1,
    /// Gain 1 die from the birdfeeder whose food is in the mask
    /// (White-Crested Laughingthrush, RULES-ASIA §AS-5.1).
    Feeder(u8),
    /// Copy a brown power on the mat of the player to your right (Nanday
    /// Parakeet, RULES-AMERICAS §AM-6.12).
    CopyRight,
    /// Each player gains 1 die, from the player of your choice (European
    /// Golden Plover, RULES-PROMOS §PR-6).
    EachGains,
    /// Take the top card of the discard pile (European Herring Gull, §PR-2.4).
    DiscardTop,
}

/// Hummingbird group masks (bit = track column, RULES-AMERICAS §AM-2.1).
pub const BEE: u8 = 1 << 0;
pub const BRILLIANT: u8 = 1 << 1;
pub const EMERALD: u8 = 1 << 2;
pub const MANGO: u8 = 1 << 3;
pub const TOPAZ: u8 = 1 << 4;

/// Which birds a "lay 1 egg on each bird with ..." game-end power picks
/// (RULES-AMERICAS §AM-6.5).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum EachCond {
    /// The food cost shows one of these foods (King Vulture: [rodent]).
    CostHas(u8),
    /// The food cost shows the [wild] icon (Vampire Ground-Finch).
    CostWild,
    /// The bird has no brown power (Ocellated Turkey).
    NotBrown,
    /// Egg limit at least this (Spotted Nothura: 5).
    LimitAtLeast(u8),
}

/// Which hummingbird actions an all-players power gives (§AM-6.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HumKind {
    /// Attract only (Common Pauraque).
    Attract,
    /// Return only (Turquoise-Browed Motmot).
    Return,
    /// A hummingbird action: attract or return (Screaming Piha).
    Any,
}

/// Which neighbour a "the player to your left/right" power looks at
/// (RULES-OCEANIA §OC-1.7): left is the next seat clockwise.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    Left,
    Right,
    Either,
}

/// What a neighbour-condition power gives (§OC-7.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum NeighborThen {
    /// Gain 1 of the food from the supply.
    Gain,
    /// Cache 1 of the food from the supply on this bird.
    Cache,
    /// Tuck 1 card from the deck behind this bird.
    TuckDeck,
}

/// What each food discarded by a "discard any number of X" power gives
/// (§OC-7.1–7.6). The effects happen after all the discards (one decision).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PerDiscard {
    /// Gain 1 [nectar] from the supply (Korimako).
    Nectar,
    /// Lay 1 egg on this bird (Peaceful Dove, Stubble Quail).
    LayThis,
    /// Draw 1 card (Kelp Gull).
    Draw,
    /// Tuck 1 card from the deck behind this bird (Crimson Chat).
    TuckDeck,
    /// Draw 1 more bonus card (Kea).
    Bonus,
    /// Draw 2 more bonus cards (Shore Plover).
    Bonus2,
    /// Tuck 1 card from the deck here; then 1 die if any (Brahminy Starling).
    TuckDeckDie,
}

/// "Choose 1 other player" powers (§OC-7).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum OtherKind {
    /// You both gain 1 of the food from the supply.
    BothGain(Food),
    /// They lay 1 egg; you draw 2 cards (Brolga).
    LayDraw2,
    /// You both draw 1 card from the deck (Australasian Shoveler).
    BothDrawDeck,
    /// You both lay 1 egg (Princess Stephanie's Astrapia).
    BothLay,
    /// They reset the feeder and gain a [seed]; you tuck 2 from the deck (Galah).
    Galah,
}

/// Nest masks for `Power::PinkLayOnLayActionNests` (bit = `Nest as u8`).
pub const fn nest_bit(n: Nest) -> u8 {
    1 << n as u8
}

/// What "draw 1 new bonus card, then ..." does next (RULES-EUROPEAN §EU-7.8).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BonusThen {
    /// Draw 3 cards (tray or deck) and keep 1; discard the others.
    Draw3Keep1,
    /// Gain 1 die from the feeder.
    Die,
    /// Draw 1 card, or lay 1 egg on any bird.
    CardOrEgg,
    /// Gain 1 die, lay 1 egg on any bird, or draw 1 card.
    DieEggOrCard,
}

/// The cost of a "discard X. If you do, play another bird" power (§EU-7.7).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PlayPayment {
    AnyFood,
    Card,
    Egg,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Power {
    None,

    // ---- brown: WHEN ACTIVATED -------------------------------------------
    /// Gain 1 die from the feeder whose food is in `mask`; optionally cache it here.
    GainFeeder { mask: u8, may_cache: bool },
    /// Gain `n` of `food` from the supply (also white).
    GainSupply { food: Food, n: u8 },
    /// Every player gains 1 `food` from the supply.
    AllGainSupply { food: Food },
    /// Cache 1 `food` from the supply on this bird.
    CacheSupply { food: Food },
    /// Discard 1 egg from another of your birds to gain `n` wild from the supply.
    EggForWild { n: u8 },
    /// Discard 1 `food` to tuck 2 cards from the deck behind this bird.
    FoodForTuck2 { food: Food },
    /// Discard 1 egg (any of your birds) to draw 2 cards.
    EggForDraw2,
    /// Draw `n` cards (also white).
    Draw { n: u8 },
    /// Draw `n` cards; if you drew any, discard 1 card at the end of your turn.
    DrawThenDiscardEot { n: u8 },
    /// All players draw 1 card from the deck, starting with you.
    AllDrawDeck,
    /// Each player gains 1 die from the feeder, starting with the player of your choice.
    EachGainFeeder,
    /// All players lay 1 egg on a `nest` bird; you may lay 1 more on a different one.
    AllLay { nest: Nest },
    /// Lay 1 egg on any of your birds.
    LayAny,
    /// Lay 1 egg on this bird.
    LayThis,
    /// Look at the top card of the deck; tuck it if wingspan < `below` cm, else discard.
    Hunt { below: u16 },
    /// Roll the dice outside the feeder; if any show `food`, cache 1 `food` here.
    RollOutside { food: Food },
    /// If rightmost in its habitat, move to another habitat.
    Move,
    /// Repeat a brown power on another bird in this habitat (not a repeat power, Q6).
    RepeatBrown,
    /// Repeat a brown predator power in this habitat.
    RepeatPredator,
    /// Trade 1 food for 1 food of another type from the supply.
    Trade,
    /// Tuck 1 card from hand behind this bird; if you do, the benefit.
    TuckThen(TuckBenefit),
    /// Player(s) with the fewest birds in `h` gain 1 die from the feeder.
    FewestGainFeeder { h: Habitat },
    /// Player(s) with the fewest birds in `h` draw 1 card.
    FewestDraw { h: Habitat },

    // ---- white: WHEN PLAYED ----------------------------------------------
    /// Gain every die showing `food` (dual dice count for inv/seed), RULES-CORE §5.18.
    GainAllFeeder { food: Food },
    /// American Oystercatcher, RULES-CORE §5.19.
    DraftPlayersPlusOne,
    /// Take all face-up tray cards (Brant).
    DrawTray,
    /// Lay 1 egg on each of your `nest` birds (star nests included).
    LayEachNest { nest: Nest },
    /// Draw 2 bonus cards, keep 1.
    BonusDraw2Keep1,
    /// Play an additional bird in `Some(h)`, or in this bird's habitat if `None`.
    PlayAnother(Option<Habitat>),

    // ---- pink: ONCE BETWEEN TURNS ------------------------------------------
    /// Another player takes the lay-eggs action: lay 1 egg on a `nest` bird
    /// (`another`: not this bird).
    PinkLayOnLayAction { nest: Nest, another: bool },
    /// Another player's gain-food action yields a rodent: cache 1 rodent here.
    PinkShrike,
    /// Another player plays a bird into `h`: gain 1 `food` from the supply.
    PinkPlayGain { h: Habitat, food: Food },
    /// Another player plays a bird into `h`: tuck 1 card from hand here.
    PinkPlayTuck { h: Habitat },
    /// Another player's predator succeeds: gain 1 die from the feeder.
    PinkPredator,

    // ---- European (RULES-EUROPEAN §EU-7) ------------------------------------
    /// Gain 1 [seed] from the supply and cache it here; seed cached here may be
    /// spent at any time (Coal Tit, Eurasian Nuthatch, §EU-3.2).
    CacheSpendable,
    /// Reset the feeder; if you do, gain 1 die whose food is in `mask` (§EU-7.3).
    ResetGain { mask: u8 },
    /// Remove any 1 die from the feeder, then gain 1 [seed] from the supply.
    RemoveDieGainSeed,
    /// Steal 1 food in `mask` from another player's supply; cache it here
    /// (`cache`) or keep it. The victim gains 1 die (§EU-3.1).
    Steal { mask: u8, cache: bool },
    /// Gain 1 food of a type you already gained this turn (§EU-3.3).
    GainAlreadyGained,
    /// Choose a food type; all players gain 1 of it from the supply.
    AllGainChosen,
    /// Choose 1-5 birds in your forest; cache 1 [seed] from your supply on each.
    CacheOnForestBirds,
    /// Discard 1 `food`; if you do, lay 2 eggs on this bird.
    DiscardForLay2 { food: Food },
    /// Lay 1 egg on each bird in this column, including this one.
    LayColumn,
    /// Roll the dice outside the feeder; if any show `food`, lay 1 egg here.
    RollOutsideLay { food: Food },
    /// Roll the dice outside the feeder; gain and cache 1 `food` per match.
    RollOutsideEach { food: Food },
    /// Discard the tray and refill it; if you do, draw 1 of the new cards.
    TrayRefresh,
    /// Take 1 tray card that can live in `h`.
    TrayTakeLiving { h: Habitat },
    /// Draw `n` cards; every other player draws 1 from the deck.
    DrawOthersDeck { n: u8 },
    /// Draw 1 card per empty space in this row, held aside; keep 1 at the end
    /// of the turn (§EU-3.5).
    DrawAsidePerEmpty,
    /// Choose 1..=`max` birds in this habitat; tuck 1 card from hand behind
    /// each; `draw`: if you tucked any, draw 1 card.
    TuckBehindBirds { max: u8, draw: bool },
    /// Choose 1 other player; per action cube on their `h`, tuck 1 card from
    /// hand here, then draw as many (Greater Flamingo brown, Hooded Crow teal).
    TuckPerCubes { h: Habitat },
    /// Draw 2 from the deck; tuck 1 here and keep the other.
    DeckDraw2Tuck1,
    /// Pay `pay`; if you do, play another bird in `h` (§EU-7.7).
    PayThenPlay { pay: PlayPayment, h: Habitat },
    /// WHEN PLAYED alternative: play on top of one of your birds instead of
    /// paying any costs (Common Buzzard family, §EU-7.1).
    PlayOnTop,
    /// WHEN PLAYED alternative: pay [rodent] of the cost with cards from
    /// hand, tucked behind this bird (Bonelli's Eagle family, §EU-7.2).
    PayRodentsWithCards,
    /// Placed sideways over 2 spaces, paying the lower egg cost (§EU-4.1).
    Sideways,
    /// Draw 1 new bonus card, then the rest (§EU-7.8).
    BonusThen(BonusThen),
    /// ROUND END: lay 1 egg here per action cube on another player's `h`.
    TealCubesLay { h: Habitat },
    /// ROUND END: per action cube on another player's `h`, cache 1 food from
    /// the supply on any of your birds.
    TealCubesCache { h: Habitat },
    /// ROUND END: cache 1 [rodent] here per predator of any 1 player.
    TealCachePerPredator,
    /// ROUND END: lay 1 egg here per other `nest` bird you have.
    TealLayPerNest { nest: Nest },
    /// ROUND END: choose a habitat with no eggs; lay 1 egg on each bird there.
    TealLayHabitatNoEggs,
    /// ROUND END: reset the feeder; if you do, gain all `food` in it.
    TealResetGainAll { food: Food },
    /// ROUND END: tuck up to `max` cards from hand here; draw 1 per card tucked.
    TealTuckDraw { max: u8 },
    /// ROUND END: discard up to 5 food in `mask`; tuck 1 card from the deck
    /// here for each.
    TealDiscardTuck { mask: u8 },
    /// ROUND END: if you used all 4 actions this round, play another bird.
    TealPlayIfAllActions,
    /// ROUND END: counts double toward the end-of-round goal (§EU-5.2).
    CountsDouble,
    /// Another player takes the lay-eggs action: lay 1 egg on another bird
    /// whose nest is in `nests` (Common Cuckoo).
    PinkLayOnLayActionNests { nests: u8 },
    /// Another player takes the gain-food action: at the end of their turn,
    /// gain 1 die whose food is in `mask` (§EU-3.4).
    PinkFoodActionEot { mask: u8 },
    /// Another player tucks a card: tuck 1 card from the deck here.
    PinkTuckDeck,
    /// Another player tucks a card: tuck 1 card from hand here, then draw 1
    /// card at the end of their turn.
    PinkTuckHandDrawEot,

    // ---- Oceania (RULES-OCEANIA §OC-7) --------------------------------------
    /// All players gain 1 `all` from the supply; you also gain 1 `me`.
    AllGainPlus { all: Food, me: Food },
    /// Choose 1 other player, then the effect.
    ChooseOther(OtherKind),
    /// Discard 1 `give` (from your supply); if you do, gain 1 `get`.
    DiscardGain { give: Food, get: Food },
    /// Gain 1 `gain` from the supply, or discard 1 `give` to gain 1 `get`
    /// (Mistletoebird).
    GainOrTrade { gain: Food, give: Food, get: Food },
    /// Discard up to `max` food in `mask` (any number: 255); `per` each.
    DiscardEach { mask: u8, max: u8, per: PerDiscard },
    /// If the `side` neighbour has a `food` in their personal supply, `then`.
    NeighborHas { side: Side, food: Food, then: NeighborThen },
    /// Gain all `food` in the feeder; keep half (rounded up), give the rest to
    /// the other players (Emu).
    GainAllShare { food: Food },
    /// Discard 1 [nectar] to the spent space of your [forest]; if you do, gain
    /// 2 dice (Rainbow Lorikeet).
    NectarFor2Dice,
    /// WHEN PLAYED: gain 1 [nectar] per bird with wingspan < `below` in your
    /// [forest] (Red Wattlebird).
    NectarPerSmallForest { below: u16 },
    /// WHEN PLAYED: reset the feeder, then gain 1 of each food type shown
    /// (Masked Lapwing).
    ResetGainEachType,
    /// Draw 2 from the deck; keep 1, give the other to another player.
    Draw2KeepGive,
    /// Take 1 tray card with a nest in `nests` (star nests always match), after
    /// optionally resetting or refilling the tray.
    TrayNest { nests: u8 },
    /// Reset the feeder, gain all `food`; convert any of it into tucks from
    /// the deck (Black Noddy).
    ResetGainAllTuck { food: Food },
    /// Look at 3 cards from the deck; keep 1 that can live in `h` in hand or
    /// tucked here; discard the rest (Grey Teal).
    Look3KeepLiving { h: Habitat },
    /// Shuffle the discard pile, draw 2 from it; tuck 1 or take it, discard
    /// the other (Australian Ibis).
    DiscardPileDraw2,
    /// Tuck the smallest bird in the tray behind this bird (Budgerigar).
    TuckSmallestTray,
    /// Discard 1 `food`; tuck any tray card behind this bird (Cockatiel).
    DiscardTuckTray { food: Food },
    /// Tuck a tray card with wingspan < `below` here (Rufous Owl, predator).
    TrayTuckBelow { below: u16 },
    /// Tuck 1 card from the deck behind each bird in `h` (None: this bird's
    /// row), this bird included (Welcome Swallow, Australasian Pipit).
    TuckDeckEachInRow { h: Option<Habitat> },
    /// WHEN PLAYED: discard all eggs from 1 of your `nest` birds; tuck twice
    /// that many from the deck (Blyth's Hornbill).
    EggsForTucks { nest: Nest },
    /// Tuck up to 3 cards from hand here; if at least 1, gain 1 [seed] (Maned Duck).
    TuckUpTo3GainSeed,
    /// Draw and discard 5 from the deck; cache 1 [fish] per [fish] in their
    /// costs (Little Penguin).
    Penguin,
    /// Look at the top card; tuck it if `test`, and cache 1 `cache` (§OC-7.5).
    HuntX { test: crate::frame::HuntTest, cache: Option<Food> },
    /// Reset the feeder, gain 1 [rodent]; you may give it away to lay up to 3
    /// eggs here (Black-Shouldered Kite).
    ResetGainGive,
    /// Reset the feeder, gain all `food`; cache any of it here.
    ResetGainAllMayCache { food: Food },
    /// Reset the feeder; gain 1 food in `mask` and cache it here (`gain`:
    /// worded "gain ... and cache", §EU-3.3).
    ResetCache { mask: u8, gain: bool },
    /// Reset the feeder; gain 1 food in `mask` (predator: Laughing Kookaburra).
    ResetGainPred { mask: u8 },
    /// All players may discard 1 egg from a `h` bird to gain 1 [wild].
    AllEggForWild { h: Habitat },
    /// Lay 1 egg on an adjacent bird (Pūkeko).
    LayAdjacent,
    /// Lay 1 egg on each bird in `h` (None: this row), this one included.
    LayEachInRow { h: Option<Habitat> },
    /// Lay 1 egg on this bird per 2 eggs in `h`.
    LayPer2Eggs { h: Habitat },
    /// Lay 1 egg on each bird with wingspan over (`over`) / under `cm`.
    LayEachWingspan { over: bool, cm: u16 },
    /// Copy a brown power in the `row` of the `left` / right neighbour
    /// (Superb Lyrebird, Tūī: forest; Common Myna: grassland).
    Copy { left: bool, row: Habitat },
    /// Give 1 [nectar] to another player; then lay 2 eggs here or gain 2 dice.
    GiveNectar,
    /// WHEN PLAYED alternative: replace a bird in your [forest], paying no
    /// egg cost; then lay 4 eggs here and gain 2 [fruit] (Southern Cassowary).
    ReplaceForest,
    /// WHEN PLAYED: play another bird in `h` with a 1-egg discount.
    PlayDiscount(Habitat),
    /// GAME END: play a bird, with `disc` eggs off its egg cost.
    PlayAtGameEnd { disc: u8 },
    /// GAME END: discard 2 eggs from your [forest]; then play a bird in your
    /// [grassland] ignoring its egg cost (Magpie-Lark).
    EggsThenPlay,
    /// GAME END: cache up to `max` food in `mask` from your supply here.
    CacheFromSupply { mask: u8, max: u8 },
    /// GAME END: discard 1 egg from each other bird in this row and column;
    /// cache 2 [seed] here per egg (Australian Magpie).
    MagpieRowColumn,
    /// WHEN PLAYED: discard a bonus card; then draw 4, keep 2 (Kiwi).
    BonusSwap4Keep2,
    /// WHEN PLAYED: draw 1 bonus card per bird in `h`; keep 1 (Plains-Wanderer).
    BonusPerBirdKeep1 { h: Habitat },
    /// WHEN PLAYED: draw 1 bonus card, discard any [wild] for 1 more each,
    /// keep 1 (Kea).
    BonusKea,
    /// WHEN PLAYED: draw 3 bonus cards into your hand, then discard 2 (Abbott's Booby).
    BonusDraw3Discard2,
    /// WHEN PLAYED: keep 1 card of the bonus discard pile (Wrybill).
    BonusFromDiscard,
    /// GAME END: draw 4 bonus cards, keep 1 (Kākāpō).
    BonusDraw4Keep1,
    /// Another player takes the lay-eggs action: lay 1 egg on a bird with
    /// wingspan < `below` (Horsfield's Bronze-Cuckoo).
    PinkLaySmall { below: u16 },
    /// Another player takes the lay-eggs action: lay 1 egg on this bird.
    PinkLayThis,
    /// Another player gains [nectar]: gain 1 [nectar] (Spangled Drongo).
    PinkNectar,
    /// Another player takes the gain-food action: at the end of their turn
    /// gain 1 die in `mask`; a predator power (Sacred Kingfisher).
    PinkFoodActionEotPred { mask: u8 },

    // ---- Asia (RULES-ASIA §AS-5) ---------------------------------------------
    /// Gain 1 food of one type in `mask` from the supply (Azure Tit).
    GainSupplyOf { mask: u8 },
    /// Tuck up to `max` cards from hand here; if at least 1, `then`.
    TuckUpTo { max: u8, then: Option<TuckBenefit> },
    /// Discard any number of tray cards, then refill the tray; if one of
    /// them is a [grassland] bird (`predator`: a predator), lay 1 egg here.
    TrayDiscardLay { predator: bool },
    /// If no bird is to the right of this one, move it (only the card) to the
    /// `left` / right neighbour's mat; if you do, draw 3 cards.
    MoveToNeighbor { left: bool },
    /// Choose any `dice` dice; roll them up to 3 times; each roll showing a
    /// food in `mask` caches 1 here, a miss returns them (§AS-3.2).
    PushLuck { dice: u8, mask: u8 },
    /// Roll any `dice` dice; if one shows `food`, cache 1 `food` here.
    /// `all_card`: then every player may discard 1 card to gain 1 `food`.
    RollAnyCache { dice: u8, food: Food, all_card: bool },
    /// You may move 1 [fish] from this bird to your supply; then roll any 2
    /// dice; if one shows [fish], cache 1 [fish] here (Great Cormorant).
    MoveFishRoll,
    /// Choose any 1 die; roll it once per bird in `h`; if it shows [fish],
    /// gain 1 [fish], which you may cache here (Stork-Billed Kingfisher).
    RollPerBird { h: Habitat },
    /// Roll any 1 die per bird in `h` with an egg; gain 1 food of a type
    /// rolled (Desert Wheatear, White-Browed Tit-Warbler).
    RollGainShown { h: Habitat },
    /// Each player may roll any 1 die and gain that food (Olive-Backed Sunbird).
    AllRollGain,
    /// Up to 3 times draw from the deck; tuck them if their wingspans total
    /// less than 110 cm, else discard them (Eurasian Eagle-Owl family, §AS-3.3).
    DrawWingspanLuck,
    /// Draw 1 card per bird with an egg in `h` (None: this column); keep 1.
    DrawPerEggKeep1 { h: Option<Habitat> },
    /// Cache 1 food in `mask` from the birdfeeder here ("cache ... from the
    /// birdfeeder": not gained; Willow Tit).
    CacheFromFeeder { mask: u8 },
    /// Discard 1 `food`; if you do, lay 1 egg on this bird (Crested Lark).
    DiscardForLay1 { food: Food },
    /// Discard 1 card from hand; if you do, lay 1 egg here (Little Ringed Plover).
    CardForLay,
    /// Discard 1 egg from any of your birds; if you do, gain 1 `food`.
    EggForFood { food: Food },
    /// If you laid an egg on this bird this turn, tuck 1 from the deck (Grandala).
    TuckIfLaidHere,
    /// All players may tuck a card from hand under a bird in their `h` and/or
    /// cache 1 `food` from their supply on a bird in their `h` (Great Hornbill).
    AllTuckCache { h: Habitat, food: Food },
    /// All players may cache 1 `food` from their supply on a bird in their `h`.
    AllCacheFromSupply { h: Habitat, food: Food },
    /// Tuck a tray card whose cost shows a food in `mask` (Green Bee-Eater).
    TrayTuckCost { mask: u8 },
    /// All players lay `all` eggs; you lay `extra` more (any birds).
    AllLayN { all: u8, extra: u8 },
    /// All players gain 1 `food` from the supply; you lay 1 egg (Himalayan Monal).
    AllGainLay { food: Food },
    /// Cache 1 food from your supply on any bird; if you do, you may tuck 1
    /// card from hand here (Large-Billed Crow).
    CacheThenMayTuck,
    /// Draw 1 from the deck; every other player draws 1 from the deck and
    /// keeps it if it passes `test` (Little Egret, Plumbeous Redstart).
    DrawOthersKeepIf { test: crate::frame::HuntTest },
    /// Give 1 card from hand to another player; if you do, lay 2 eggs here
    /// (`lay`) or draw 2 cards (Satyr Tragopan, Red Avadavat).
    GiveCardThen { lay: bool },
    /// If your birds hold fewer than `n` eggs, lay 1 egg here (Red Junglefowl).
    LayIfFewEggs { n: u8 },
    /// If you have a `food` in your supply, lay 1 egg here (Red-Vented Bulbul).
    LayIfHas { food: Food },
    /// Cache 1 food from your supply here or tuck 1 card from hand here; if
    /// you do either, tuck 1 from the deck (Rook).
    CacheOrTuckThenTuck,
    /// Each player may discard 1 egg to draw 1 card from the deck (Sarus Crane).
    AllEggForCard,
    /// Gain 1 [seed] from the supply or tuck 1 card from the deck (Scaly-Breasted Munia).
    SeedOrDeckTuck,
    /// If you gained a `had` from the birdfeeder this turn (before or later),
    /// gain 1 `get` from the supply, once per turn (Verditer Flycatcher).
    GainIfFeederGained { had: Food, get: Food },
    /// Take the card in tray slot `k` (Yellow Bittern: the middle slot).
    DrawTraySlot { k: u8 },
    /// All players may discard 1 `food` from their supply to lay 1 egg (Zebra Dove).
    AllDiscardForLay { food: Food },
    /// Lay 1 egg on another bird in this column (Common Iora).
    LayInColumn,
    /// Another player takes the lay-eggs action: lay 1 egg on another bird
    /// with a nest in `nests` (0: any nest) and wingspan below `below` (0: no
    /// limit), up to `over` over its egg limit (Asian Koel, Violet Cuckoo).
    PinkLayOver { nests: u8, below: u16, over: u8 },
    /// ROUND END: 1 egg here per other bird in this column with an egg.
    TealLayPerColumnEggs,
    /// ROUND END: 1 egg on each bird immediately left and right of this one.
    TealLayNeighbors,
    /// ROUND END: if you used all 4 actions: gain 1 [wild], lay 1 egg, draw 1
    /// from the deck (Black-Naped Oriole).
    TealAllActionsBundle,
    /// ROUND END: draw `draw` from the deck, then tuck up to `tuck` from hand
    /// here (`must`: exactly `tuck`, as far as possible; Brambling, Twite).
    TealDrawTuck { draw: u8, tuck: u8, must: bool },
    /// ROUND END: per 3 eggs in `h` draw 1 from the deck; tuck up to 2 (Common Teal).
    TealDrawPer3Eggs { h: Habitat },
    /// ROUND END: per 3 eggs in `h` gain 1 food in `mask`; cache up to 2 of them here.
    TealGainPer3Eggs { h: Habitat, mask: u8 },
    /// ROUND END: 1 egg here per bird to its left in this row (Fire-Fronted Serin).
    TealLayPerLeft,
    /// ROUND END: if you used all 4 actions, gain `n` [wild] (Gray Wagtail).
    TealGainIfAllActions { n: u8 },
    /// ROUND END: cache 1 food from your supply on each bird in this row
    /// (`row`) or on each of your other birds (House Crow, Sri Lanka Blue-Magpie).
    TealCacheEach { row: bool },
    /// ROUND END: draw 5 from the deck; keep 1, tuck 1, `give` 1 to another
    /// player, discard the rest (Mandarin Duck, Ruddy Shelduck).
    TealDraw5 { give: bool },
    /// ROUND END: activate the brown powers of your other predators (Oriental Bay-Owl).
    TealPredators,
    /// ROUND END: roll 5 dice, reroll up to twice; 3+ [rodent]: draw 2 bonus
    /// cards, keep 1; reset the feeder (Philippine Eagle).
    TealRodentRoll,
    /// WHEN PLAYED: lay `n` eggs on each other bird in this column (Asian Emerald Dove).
    LayColumnEach { n: u8 },
    /// WHEN PLAYED: draw 2 bonus cards, keep 1; other players may discard 2
    /// resources to do the same (Crested Ibis, Spoon-Billed Sandpiper).
    BonusDraw2OthersPay,
    /// WHEN PLAYED: 1 egg here per other bird in `h` (Desert Finch).
    LayPerOtherIn { h: Habitat },
    /// WHEN PLAYED: steal 1 `food` from each neighbour; each may gain 1 [wild]
    /// (Eurasian Hoopoe).
    StealNeighbors { food: Food },
    /// WHEN PLAYED: score 1 of your bonus cards now, caching 1 food here per
    /// point; `swap`: then discard it and draw 1 (Red-Crowned Crane), else
    /// keep it (Great Indian Bustard, [seed]).
    ScoreBonusNow { swap: bool },
    /// WHEN PLAYED: all players draw 1 from the deck and gain 1 `food`; you
    /// draw 1 more from the deck (Ibisbill).
    AllDrawGainPlus { food: Food },
    /// WHEN PLAYED: all players draw 2 from the deck; you draw 1 more (Indian Peafowl).
    AllDraw2Plus1,
    /// WHEN PLAYED: copy a WHEN PLAYED power of a neighbour's bird (Rose-Ringed Parakeet).
    CopyWhite,
    /// WHEN PLAYED: play another bird in `h`, ignoring 1 egg or 1 `food` of
    /// its cost (Small Minivet, Trumpeter Finch).
    PlayIgnore { h: Habitat, food: Food },
    /// WHEN PLAYED: draw 4; tuck 2 here, keep 2 (Smew).
    Draw4Tuck2,
    /// WHEN PLAYED: draw `n` bonus cards, keep 1 (White-Headed Duck).
    BonusDrawNKeep1 { n: u8 },
    /// GAME END: lay 1 egg on each bird of a contiguous same-nest group (Common Tailorbird).
    LayNestGroup,
    /// GAME END: copy a bonus card of the `left` / right neighbour (Greater
    /// Adjutant, Indian Vulture).
    CopyBonus { left: bool },

    // ---- Americas (RULES-AMERICAS §AM-6) -------------------------------------
    /// Attract 1 hummingbird (`other_row`: to another row than this bird's).
    AttractHum { other_row: bool },
    /// Tuck 1 card from hand here to attract (`attract`) or return 1 hummingbird.
    TuckForHum { attract: bool },
    /// Tuck 1 card from hand here to return the hummingbird of this row.
    TuckReturnRow,
    /// If there is a hummingbird in your `h`, return it.
    ReturnIfIn { h: Habitat },
    /// Attract or return 1 hummingbird of the groups in `groups`.
    HumGroups { groups: u8 },
    /// All players may take a hummingbird action of `kind`, starting with
    /// the player of your choice (also white: Common Pauraque).
    AllHum { kind: HumKind },
    /// Discard 1 `food` to take 1 hummingbird action (Verdin).
    DiscardForHum { food: Food },
    /// Move 1 hummingbird token down 1 space to tuck 2 from the deck (Crested Oropendola).
    HumDownTuck2,
    /// Look at 2 hummingbirds from their deck; if either is of a group you
    /// have on your mat, tuck 1 here; discard the rest (Bat Falcon).
    BatFalcon,
    /// ROUND END: attract (`attract`) or return up to 2 hummingbirds
    /// (Muscovy Duck, Andean Cock-of-the-Rock).
    TealHum { attract: bool },
    /// WHEN PLAYED: draw 1 bonus card per hummingbird on your mat; keep 1.
    BonusPerHum,
    /// WHEN PLAYED: draw 1 bonus card per bird with a `nest` nest; keep 1.
    BonusPerNest { nest: Nest },
    /// WHEN PLAYED: draw players + 1 bonus cards; each player from you keeps
    /// 1, you also keep the last (Titicaca Grebe).
    BonusDraft,
    /// Reset the feeder; cache every die showing a food in `mask` here
    /// (predator: Amazon Kingfisher; ROUND END: Boat-Billed Heron, Roadside Hawk).
    ResetCacheAll { mask: u8 },
    /// Reset the feeder; cache 1 food in `mask` from it here; if you do, all
    /// players gain 1 of that food (Savanna Hawk).
    ResetCacheAllGain { mask: u8 },
    /// Cache 1 `food` from the supply here; a predator power (Harpy Eagle).
    CacheSupplyPred { food: Food },
    /// Discard 1 [seed] to reset the feeder; gain all [seed] and cache all
    /// [rodent] from it here (Red-Legged Seriema).
    Seriema,
    /// You may reset the feeder; gain 1 [invertebrate] from it (Great Potoo).
    PotooGain,
    /// If at least 1 / 3 adjacent birds have a `nest` nest, lay 1 / 2 eggs here.
    LayIfAdjacentNest { nest: Nest },
    /// Lay 1 egg on a bird with no egg (American Golden-Plover).
    LayOnEmpty,
    /// Discard 1 card from hand to lay 1 egg on any bird (Red-Breasted Meadowlark).
    CardForLayAny,
    /// Discard 1 cached food from any of your birds to lay 2 eggs here
    /// (Rufous-Collared Sparrow).
    CachedForLay2,
    /// Move up to 3 eggs from your other birds here, or from here to them
    /// (Firewood-Gatherer).
    MoveEggs,
    /// Discard 1 [seed]: 1 egg on each bird directly left and right; you may
    /// discard 1 more [seed] for 1 egg here (Variable Seedeater).
    Seedeater,
    /// GAME END: lay 1 egg on each of your birds meeting `cond`.
    LayEachIf(EachCond),
    /// Draw 1 from the deck; sort it by its food cost (`frame::DrawDest::CostSort`).
    DeckSort { mask: u8, tuck_match: bool },
    /// Discard up to `max` cards from hand to draw that many (Inca Tern).
    CardsForCards { max: u8 },
    /// Discard 1 egg to draw 1 card; you may discard 1 more for 2 more (Sungrebe).
    EggDraw,
    /// Take the tray card with the largest wingspan (Snowy Albatross).
    TrayLargest,
    /// Refill the tray; if you do, you may trade 1 hand card for 1 tray card
    /// (Wattled Jacana).
    Jacana,
    /// If the `left` / right neighbour has at least 2 cards in hand, draw 1.
    NeighborCards { left: bool },
    /// Discard 1 [card with invertebrate in its cost] from the tray or your
    /// hand; if you do, cache 1 [invertebrate] here (Limpkin, predator).
    Limpkin,
    /// Tuck 1 hand bird with wingspan below `below` here; if you do, cache 1
    /// [invertebrate] or [rodent] (Ferruginous Pygmy-Owl, predator).
    TuckSmallCache { below: u16 },
    /// Tuck 1 from the deck, or up to 3 from hand, here (Great-Tailed Grackle).
    Grackle,
    /// You may reset the tray; tuck 1 card from hand here to draw 1 (Scarlet Ibis).
    IbisTuckDraw,
    /// Tuck 1 card from hand here, or discard 1 tucked card from here to draw
    /// 3 (Southern Screamer, [DECISION] M16).
    Screamer,
    /// Discard 1 `food` to draw 2 cards; you may tuck either or both here
    /// (Southern Rough-Winged Swallow, Western Rockhopper Penguin).
    FoodDraw2Tuck { food: Food },
    /// Gain 1 [wild]; every player with fewer of it than you gains 1 (Great Curassow).
    Curassow,
    /// Choose a food; every player without it may gain 1 (Oilbird).
    Oilbird,
    /// Gain 1 food (not [nectar]) of a type not in the feeder (Red-Billed Scythebill).
    GainNotInFeeder,
    /// Gain 1 food of a type in another player's supply (Red-Headed Barbet).
    GainOthersHave,
    /// Give 1 `food` to another player to gain 2 (Tropical Royal Flycatcher).
    GiveForTwo { food: Food },
    /// All players may discard 1 egg from a [forest] bird for 1 food, not
    /// [nectar] (Little Tinamou).
    AllEggForCoreFood { h: Habitat },
    /// Copy the brown power of a bird in another player's `row` (Blue-Black Grassquit).
    CopyAny { row: Habitat },
    /// If rightmost in its habitat, move it with the action cube to another
    /// habitat and continue the turn there (Great Kiskadee family).
    MoveWithCube,
    /// WHEN PLAYED: activate any or all brown powers in this row (Toco Toucan).
    ActivateRowAny,
    /// WHEN PLAYED: play another bird in this column (Correndera Pipit family).
    PlayInColumn,
    /// WHEN PLAYED: a placeholder egg on the first empty space of each habitat
    /// (Rufous Hornero).
    Hornero,
    /// WHEN PLAYED: other players draw 2, keep 1, give you 1; you draw 2 more
    /// and keep 2 of those cards (Yellow Warbler).
    Warbler,
    /// ROUND END: cache 1 `food` from the supply on each of up to 3 birds
    /// with it in their cost (Keel-Billed Toucan, White-Tipped Dove).
    TealCacheOnCost { food: Food },
    /// ROUND END: lay 1 egg here per bird in `h` (Least Seedsnipe).
    TealLayPerBird { h: Habitat },
    /// ROUND END: per empty space in your [forest], gain 1 `food`; cache any
    /// of them here (Rufous-Naped Wren).
    TealGainPerEmpty { food: Food },
    /// ROUND END: per empty space in your [forest], lay 1 egg here or draw 1
    /// from the deck (Southern Lapwing).
    TealEggOrCardPerEmpty,
    /// ROUND END: tuck 1 hand card behind each of any adjacent birds; draw 1
    /// from the deck each (White-Throated Magpie-Jay).
    TealTuckAdjacent,
    /// ROUND END: all players draw 4 from the deck, keep 1, discard the rest;
    /// you may tuck 1 here instead of discarding it (Sunbittern).
    TealAllDraw4,
    /// ROUND END: draw 2 from the deck; you may tuck either or both here
    /// (Amazonian Parrotlet).
    TealDraw2Tuck,
    /// Another player tucks a card on their turn: draw 1 from the deck at the
    /// end of their turn (Andean Condor).
    PinkTuckEotDraw,
    /// Another player resets the feeder: if it shows `food`, gain 1 of it.
    PinkResetGain { food: Food },
    /// Another player resets the feeder: cache 1 food of `mask` it shows here.
    PinkResetCache { mask: u8 },
    /// Another player resets the feeder: lay 1 egg here (Ruddy Ground Dove).
    PinkResetLay,
    /// Another player takes the lay-eggs action: tuck 1 card from hand here.
    PinkLayTuck,
    /// Another player plays a bird with no brown power: draw 1 card at the
    /// end of their turn (Hoatzin).
    PinkNoBrownEot,
    /// Another player takes the draw-cards action: you both draw 1 from the deck.
    PinkDrawBoth,
    /// Another player takes the lay-eggs action: all players gain 1 `food`,
    /// you 1 more (Neotropic Cormorant).
    PinkLayAllGain { food: Food },
    /// Another player takes the lay-eggs action: lay 1 egg on another bird in
    /// this row (Shiny Cowbird).
    PinkLayRow,

    // ---- Promo packs (RULES-PROMOS §PR-6) ------------------------------------
    /// All players may tuck 1 hand card behind a bird in their `h`; if you
    /// do, tuck 1 from the deck here (American Wigeon).
    AllTuckIn { h: Habitat },
    /// Draw 1 from the deck and reveal it (it is discarded unless `then` keeps
    /// it); then `then` (§PR-2.3).
    DrawReveal { then: RevealThen },
    /// Discard 1 [wild] to draw-and-reveal 1: 2 eggs here if its beak points
    /// left, else 1 (Stitchbird).
    Stitchbird,
    /// Roll any 1 die; gain its food or the food on the opposite face
    /// (Black-and-White Warbler, §PR-2.5).
    RollOpposite,
    /// You may reset or refill the tray; discard a tray bird with a brown
    /// power; you may copy it (Brown Thrasher).
    TrayCopy,
    /// Discard 1 hand card; lay 2 eggs on a bird with its nest (Cactus Wren).
    CardNestLay2,
    /// Lay `n` eggs here; every other player lays 1 on a `nest` bird.
    LayThisOthersNest { n: u8, nest: Nest },
    /// Activate the brown power of an adjacent bird (Phainopepla).
    AdjBrown,
    /// Tuck a tray bird with wingspan below 65 here, or cache 1 [rodent]
    /// from the feeder here; predator (Prairie Falcon).
    PrairieFalcon,
    /// Draw 1 from the deck, then tuck 1 hand card here (Purple Finch).
    DrawThenTuck,
    /// You may reset the feeder; gain 1 [inv] and/or 1 [fruit] from it; if
    /// you do, every other player may gain 1 [inv] or [fruit] (Scarlet Tanager).
    Tanager,
    /// All players draw 1 from the deck; you may trade a hand card for a
    /// tray card (Surfbird).
    Surfbird,
    /// Roll the feeder's dice; cache 1 [inv] and/or 1 [rodent] shown; reset
    /// the feeder; predator (Western Screech-Owl).
    ScreechOwl,
    /// Cache 1 food from your supply here and/or gain 1 food of a type
    /// cached here (Canada Jay).
    CanadaJay,
    /// All players lay 1 egg, or all players draw 1 from the deck (Canada Warbler).
    AllLayOrDraw,
    /// Draw and discard 5 from the deck; cache 1 `food` per `food` in their
    /// costs; predator (Great Grey Owl).
    PenguinOf { food: Food },
    /// Draw `n` from the deck and look at them (`mode`, §PR-2.2).
    DeckLook { mode: LookMode },
    /// Discard 1 food of `mask` to tuck up to 2 tray cards here (Harlequin Duck).
    FoodTrayTuck2 { mask: u8 },
    /// Choose a food of the discard pile's top card's cost; cache 1 of it
    /// here; its cached food may pay bird-power costs (Ivory Gull).
    IvoryGull,
    /// If `cond`, gain 1 die from the feeder.
    GainDieIf { cond: DieCond },
    /// Tuck 1 hand card to draw 1 from the deck; up to 2 times discard the
    /// last drawn to draw again (Northern Pintail).
    Pintail,
    /// Roll the dice outside the feeder; if any shows `food`, gain 1 and
    /// cache 1 here; predator (Northern Saw-Whet Owl).
    RollOutsideGainCache { food: Food },
    /// Roll any 1 die up to 3 times; on [inv] cache 1 [inv]; predator (Piping Plover).
    PipingPlover,
    /// Cache 1 [seed] or [fruit] from the feeder here; cached food may pay
    /// for birds as any food but [nectar] (Rock Ptarmigan).
    Ptarmigan,
    /// You may reset or refill the tray; take a tray card whose cost shows
    /// a food of `mask` (Eurasian Wigeon).
    TrayCostTake { mask: u8 },
    /// Give 1 food of `mask` to another player; then `then`.
    GiveFoodThen { mask: u8, then: GiveThen },
    /// Choose 1-3 birds in this column; tuck 1 hand card behind each; if any,
    /// draw 1 (Whooper Swan).
    TuckColumn,
    /// Reset the feeder; if no die shows `food`, lay 1 egg here (Blue Duck).
    ResetLayIfNo { food: Food },
    /// Egg on an adjacent bird: draw 1; else lay 1 egg here (Paradise Shelduck).
    Shelduck,
    /// If no die shows `lack`, gain 1 `gain` (Rifleman).
    GainIfFeederLacks { lack: Food, gain: Food },
    /// Cache 1 food of `mask` from your supply here; if you do, `then`.
    CacheFor { mask: u8, then: CacheThen },
    /// You may reset the feeder; gain 1 food of `mask` from it (Kōkako).
    MayResetGain { mask: u8 },
    /// If the discard pile's top card shows `food`, gain 1 of it (Common Crane).
    TopDiscardGain { food: Food },
    /// Move 1 egg from here to an adjacent bird to draw 1 (Common Eider).
    EggToAdjDraw,
    /// If another player has `food` in their supply, gain 1; predator.
    OtherHasGain { food: Food },
    /// If 2 dice show the same face, gain 1 of them (Common Wood Pigeon).
    PairGain,
    /// Discard all your food (at least 1) to tuck 3 from the deck (European Serin).
    DiscardAllTuck3,
    /// If this bird holds 2-3 eggs, lay 1 here (Italian Sparrow).
    LayIfEggs23,
    /// Gain 1 `food`; every other player may discard 1 egg to gain 1 (Tree Pipit).
    GainOthersEggFor { food: Food },
    /// Gain 1 food (any type in play) not shown in the feeder (Blood Pheasant).
    GainNotShown,
    /// Draw from the deck until a non-[forest] bird; cache 1 [inv] per forest
    /// bird; discard them; predator (Great Eared Nightjar).
    Nightjar,
    /// Tuck a hand bird with a brown power here; you may copy it (Greater
    /// Racket-Tailed Drongo).
    TuckCopy,
    /// You may refill the tray; tuck tray cards of total wingspan below 45
    /// here; predator (Greater Spotted Eagle).
    TrayTuckTotal { below: u16 },
    /// Up to 3 times draw from the deck; tuck them if their points total less
    /// than 6, else discard (Luzon Bleeding-Heart).
    PointsLuck,
    /// Reset the feeder; each player from you gains 1 die (Purple Sunbird).
    ResetEachGain,
    /// Discard 1 food, egg or card: gain 2 dice, cache 1 of them (Taiwan Blue-Magpie).
    ResourceFor2Dice,
    // white
    /// Draw 2 bonus; keep 1; score the other: 1 egg here per point (Black Rosy Finch).
    RosyFinch,
    /// Draw 3 bonus, score 1, discard all: 1 [seed] here per point (Bengal Florican).
    Florican,
    /// Play another bird (`h`: None = this bird's habitat), then `then`.
    PlayPlus { h: Option<Habitat>, then: PlusThen },
    /// Play a bird from the tray (Black-Capped Chickadee).
    PlayFromTray,
    /// Draw 2 bonus, keep 1, or discard 2 [wild] to keep both (Eastern Whip-Poor-Will).
    WhipPoorWill,
    /// Draw 2 bonus, keep 1; the other is shared by all at game end
    /// (Lesser Prairie-Chicken, §PR-3.1).
    PrairieChicken,
    /// Reset the feeder, gain all [seed]; tuck 1 from the deck per die left (Pyrrhuloxia).
    Pyrrhuloxia,
    /// Discard any hand cards, draw as many plus 1 (Virginia Rail).
    VirginiaRail,
    /// All players draw 1 bonus; you 1 more (Evening Grosbeak).
    AllBonusPlus1,
    /// Tuck up to 5 hand cards here; draw that many bonus cards, keep 1 (Qupanuaq).
    TuckForBonus,
    /// Draw as many bonus cards as players; each from you keeps 1 (Rufous Hummingbird).
    BonusDraftN,
    /// Discard any bonus cards, draw as many plus 1 (Rusty Blackbird).
    BonusSwapPlus1,
    /// All players lay 1 egg on each of their `nest` birds.
    AllLayEachNest { nest: Nest },
    /// Tuck 1 from the deck here per bird counted by `per`.
    TuckDeckPer { per: PerCount },
    /// Draw 2 bonus; keep 1, give 1 to another player (Western Capercaillie).
    BonusKeepGive,
    /// Draw 2 bonus; from you, each player passes 1 bonus to the left; you
    /// discard 1 (Black Robin).
    BonusPass,
    /// Give 1 bonus card to another player; if you do, draw 2 bonus and lay
    /// 1 egg here (Magenta Petrel).
    BonusGiveDraw2,
    /// Discard up to 3 bonus cards, 3 [fish] here each; draw 1 bonus (NZ Fairy Tern).
    BonusForFish,
    /// Draw 1 bonus; up to 2 times discard 1 bonus to draw 1 (NZ Rock Wren).
    BonusCycle,
    /// Draw 2 bonus; discard [rodent] for 2 more each; keep 1 (Shore Plover).
    ShorePlover,
    /// Draw 2 bonus; with more than 1 bird in this habitat, discard 1 (Takahē).
    Takahe,
    /// Shuffle the discard pile, draw players + 1; each from you keeps 1,
    /// you also the last (Variable Oystercatcher).
    DiscardDraft,
    /// Move the action cube to this habitat and take its action (Alpine Swift).
    AlpineSwift,
    /// Each other player may give you 1 [wild] to lay 2 eggs; fewer than 3
    /// received: tuck 2 from the deck here (Eurasian Siskin).
    Siskin,
    /// Per food type in the `left` / right neighbour's supply, gain 1 of it.
    NeighborTypes { left: bool },
    /// You may discard 1 bonus to draw 4, keep 1; then draw 1 card
    /// (Mediterranean Shearwater).
    BonusSwap4Draw,
    /// Draw 1 bonus; up to 3 times discard the last drawn to draw 1 (Bali Starling).
    BonusRedraw,
    /// Cache this round's goal tile here (Daurian Jackdaw, §PR-3.3).
    Jackdaw,
    /// Draw 1 bonus; you may discard 1 bonus to cache 3 [fish] here (Giant Fish Owl).
    FishOwl,
    /// All players gain 1 [wild], lay 1 egg, draw 1 from the deck; you again
    /// (Indian Paradise Flycatcher).
    ParadiseFlycatcher,
    /// Draw 3 from the bonus discard pile, keep 1 (Steppe Eagle).
    BonusFromDiscard3,
    // teal
    /// Reset the feeder; draw 1 per [seed] shown; tuck any (Blue-Winged Teal).
    ResetDrawSeed,
    /// Reset the feeder; remove every die of a chosen face; 1 egg here each
    /// (Mountain Quail).
    MountainQuail,
    /// Move up to 4 eggs between your birds (Greater Snow Goose).
    MoveEggs4,
    /// Fewer than 2 [seed] here: cache 2 [seed]; [seed] here is spendable (Pine Grosbeak).
    Grosbeak,
    /// Roll the dice outside the feeder 3 times; cache every [fish]; predator
    /// (Tufted Puffin).
    Puffin,
    /// Cache up to 3 food from your supply here; 1 die each (Western Jackdaw).
    CacheForDice,
    /// Choose 1 other player; per cube on their `h`, tuck 1 from the deck here.
    TealCubesTuckDeck { h: Habitat },
    /// Cache 2 [inv] here; [inv] here is spendable while it holds an egg
    /// (Great Spotted Kiwi).
    Kiwi,
    /// A bird with 2+ eggs in each habitat: lay 3 eggs here (Common Pheasant).
    PheasantLay,
    /// Draw 1 per action type used this round; keep or tuck 1 (Common Snipe).
    Snipe,
    /// Same habitat as a predator: lay 2 here (Eurasian Curlew).
    CurlewLay,
    /// In each filled column lay 1 egg on a bird (Chinese Copper Pheasant).
    ColumnLay,
    /// Tuck 1 hand card here; 1 `food` per `food` in its cost; predator.
    TuckHandCount { food: Food },
    // yellow
    /// Lay 1 egg on each bird in this row and column (American Cliff Swallow).
    LayRowColumn,
    /// Activate each brown predator power; 1 [wild] here per success
    /// (Yellow-Billed Magpie).
    ActivatePredators,
    /// Per forest bird with [inv] or [fruit] in its cost, cache 1 here (Varied Thrush).
    CachePerForestCost,
    /// Choose a player; draw 1 per yellow bird of theirs; play 1 free (Dovekie).
    Dovekie,
    /// Copy a game-end power of yours or a neighbour's (Marsh Warbler).
    CopyYellow,
    /// Counts double for your bonus cards (Western Yellow Wagtail, §PR-3.2).
    Wagtail,
    /// Draw 5; play 1 free; [fish] in its cost: 2 [fish] here (Yellow-Eyed Penguin).
    PenguinPlay,
    /// Reset the feeder twice, caching every [inv] each time (Yellowhead).
    ResetCacheTwice { mask: u8 },
    /// Exactly 5 food types in your supply: cache 4 [wild] here (Crested Tit).
    CrestedTit,
    /// Lay `n` eggs on each adjacent `nest` bird (Iberian Magpie).
    LayAdjNest { nest: Nest, n: u8 },
    /// Choose 1 other player; draw 1 bonus per bonus-power bird of theirs; keep 1.
    BonusPerOtherBonusBirds,
    // pink
    /// Another player caches food: cache 1 from your supply here (`die`: then
    /// gain 1 die at the end of their turn; else from the general supply).
    PinkCache { from_supply: bool, die: bool },
    /// Another player pays for a mat upgrade (California Scrub-Jay, §PR-4.2).
    PinkUpgrade,
    /// Another player resets the feeder: at the end of their turn gain
    /// (`cache`: cache here) 1 die.
    PinkResetEot { cache: bool },
    /// Another player plays a bird matching `cond`; then the effect.
    PinkPlayed { cond: PlayedCond },
    /// Another player plays a bird in `h`: lay 1 egg here.
    PinkPlayLay { h: Habitat },
    /// Another player gains `food`: gain 1 `food`.
    PinkGain { food: Food },
    /// Another player draws a bonus card: draw 1, discard 1 at the end of
    /// their turn (Eurasian Skylark).
    PinkBonus,
    /// Another player takes the draw-cards action: at the end of their turn,
    /// draw 1 from the deck (`tray`: from the tray).
    PinkDrawEot { tray: bool },
    /// Another player tucks behind a flocking bird: tuck 1 from the deck here.
    PinkFlockTuck,
}

/// What a revealed deck card does (`Power::DrawReveal`, RULES-PROMOS §PR-2.3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RevealThen {
    /// [inv] in its cost: gain 1 [inv] and cache 1 [inv] here (Acadian Flycatcher).
    GainCacheInv,
    /// [inv] in its cost: gain 1 [inv] (Ruddy Turnstone).
    GainInv,
    /// [inv] in its cost: keep it or discard it for 1 egg here (Fernbird).
    Fernbird,
    /// Beak left: 2 eggs here, else 1 (Stitchbird).
    Beak,
    /// A brown power: you may copy it (Spotless Starling).
    Copy,
}

/// How a `DeckLook` power treats its cards (§PR-2.2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LookMode {
    /// Draw 3; keep 1 or tuck 1; the other 2 on top of the deck (Greater Scaup).
    Scaup,
    /// Draw 3; tuck 1 below 100 cm; the rest on top; predator (Gyrfalcon).
    Gyrfalcon,
    /// Draw 3; keep 1, 1 on top, discard 1 (NZ Dabchick).
    Dabchick,
    /// Draw 2; keep 1, 1 on top (Demoiselle Crane).
    Crane,
}

impl LookMode {
    pub fn n(self) -> u8 {
        match self {
            LookMode::Crane => 2,
            _ => 3,
        }
    }
}

/// Conditions of `Power::GainDieIf`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DieCond {
    /// Fewer than this many food in your supply (King Eider).
    FewerFood(u8),
    /// More food than each neighbour (Eurasian Wryneck).
    MoreThanNeighbors,
}

/// What follows `Power::GiveFoodThen`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GiveThen {
    /// Tuck 1 from the deck here and lay 1 egg here (Sandwich Tern).
    TuckLay,
    /// Lay 2 eggs here (Crimson-Bellied Tragopan).
    Lay2,
}

/// What follows `Power::CacheFor`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CacheThen {
    /// Lay 1 egg here (Tomtit).
    LayThis,
    /// Lay 1 egg on a bird in this habitat (Great Argus: [forest]).
    LayIn(Habitat),
    /// Draw 1 card (Whiskered Treeswift).
    Draw,
}

/// What follows a `Power::PlayPlus` play.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PlusThen {
    /// You may activate its brown power (Brown Creeper).
    Brown,
    /// Draw 1 bonus card (Blackpoll Warbler).
    Bonus,
    /// Lay 1 egg on both birds (Garden Warbler).
    LayBoth,
    /// Cache the food spent on this bird (South Island Saddleback).
    CacheSpent,
}

/// Which birds a `TuckDeckPer` counts.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PerCount {
    /// Birds with a star nest, this one included (Manx Shearwater).
    StarNests,
    /// Other birds in this habitat (Sand Martin).
    OthersInRow,
    /// Other birds in this row and column (Common Murre).
    RowColumnOthers,
    /// Birds with a flocking power, this one included (Pinktail).
    Flocking,
}

/// Which plays a `PinkPlayed` reacts to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PlayedCond {
    /// A star nest: lay 1 egg on a star-nest bird (Ovenbird).
    StarNest,
    /// A food cost of 3: draw 1 (Black-Necked Grebe).
    Cost3,
    /// A WHEN PLAYED power: gain 1 die (Eurasian Wren).
    White,
}

use Food::*;
use Habitat::*;
use Power::*;

/// The encoding for a core bird, by printed name. `None` for an unknown name;
/// `Some(Power::None)` for a bird with no power.
pub fn core_power(name: &str) -> Option<Power> {
    Some(match name {
        // ---- no power --------------------------------------------------
        "American Woodcock" | "Blue-Winged Warbler" | "Hooded Warbler" | "Prothonotary Warbler"
        | "Trumpeter Swan" | "Wild Turkey" => None,

        // ---- brown: food ----------------------------------------------
        "American Redstart" => GainFeeder { mask: ANY_FOOD, may_cache: false },
        "Great Crested Flycatcher" => GainFeeder { mask: INV, may_cache: false },
        "Indigo Bunting" | "Western Tanager" => GainFeeder { mask: INV | FRUIT, may_cache: false },
        "Rose-Breasted Grosbeak" => GainFeeder { mask: SEED | FRUIT, may_cache: false },
        "Acorn Woodpecker" | "Blue Jay" | "Clark's Nutcracker" | "Red-Bellied Woodpecker"
        | "Red-Headed Woodpecker" | "Steller's Jay" => GainFeeder { mask: SEED, may_cache: true },
        "Blue-Gray Gnatcatcher" | "Painted Whitestart" | "Yellow-Bellied Sapsucker" => {
            GainSupply { food: Invertebrate, n: 1 }
        }
        "Spotted Towhee" => GainSupply { food: Seed, n: 1 },
        "Northern Cardinal" => GainSupply { food: Fruit, n: 1 },
        "Osprey" => AllGainSupply { food: Fish },
        "Baltimore Oriole" | "Black-Chinned Hummingbird" => AllGainSupply { food: Fruit },
        "Eastern Phoebe" | "Scissor-Tailed Flycatcher" => AllGainSupply { food: Invertebrate },
        "Red Crossbill" => AllGainSupply { food: Seed },
        "Carolina Chickadee" | "Juniper Titmouse" | "Mountain Chickadee" | "Red-Breasted Nuthatch"
        | "White-Breasted Nuthatch" => CacheSupply { food: Seed },
        "American Crow" | "Black-Crowned Night-Heron" | "Fish Crow" => EggForWild { n: 1 },
        "Chihuahuan Raven" | "Common Raven" => EggForWild { n: 2 },
        "Anna's Hummingbird" | "Ruby-Throated Hummingbird" => EachGainFeeder,
        "Hermit Thrush" => FewestGainFeeder { h: Forest },
        "Green Heron" => Trade,

        // ---- brown: eggs -----------------------------------------------
        "Lazuli Bunting" => AllLay { nest: Nest::Bowl },
        "Pileated Woodpecker" => AllLay { nest: Nest::Cavity },
        "Western Meadowlark" => AllLay { nest: Nest::Ground },
        "Baird's Sparrow" | "Cassin's Sparrow" | "Chipping Sparrow" | "Grasshopper Sparrow" => LayAny,
        "California Quail" | "Mourning Dove" | "Northern Bobwhite" | "Scaled Quail" => LayThis,

        // ---- brown: cards ----------------------------------------------
        "Mallard" => Draw { n: 1 },
        "Black Tern" | "Clark's Grebe" | "Forster's Tern" => DrawThenDiscardEot { n: 1 },
        "Common Yellowthroat" | "Pied-Billed Grebe" | "Red-Breasted Merganser" | "Ruddy Duck"
        | "Wood Duck" => DrawThenDiscardEot { n: 2 },
        "Franklin's Gull" | "Killdeer" => EggForDraw2,
        "Canvasback" | "Northern Shoveler" | "Purple Gallinule" | "Spotted Sandpiper"
        | "Wilson's Snipe" => AllDrawDeck,
        "American Bittern" | "Common Loon" => FewestDraw { h: Wetland },

        // ---- brown: flocking -------------------------------------------
        "American White Pelican" | "Double-Crested Cormorant" => FoodForTuck2 { food: Fish },
        "Black-Bellied Whistling-Duck" | "Canada Goose" | "Sandhill Crane" => FoodForTuck2 { food: Seed },
        "American Coot" | "American Robin" | "Barn Swallow" | "House Finch" | "Purple Martin"
        | "Ring-Billed Gull" | "Tree Swallow" | "Violet-Green Swallow" | "Yellow-Rumped Warbler" => {
            TuckThen(TuckBenefit::Draw)
        }
        "Cedar Waxwing" => TuckThen(TuckBenefit::Gain(FRUIT)),
        "Vaux's Swift" => TuckThen(TuckBenefit::Gain(INV)),
        "Pygmy Nuthatch" => TuckThen(TuckBenefit::Gain(INV | SEED)),
        "Dark-Eyed Junco" | "Pine Siskin" => TuckThen(TuckBenefit::Gain(SEED)),
        "White-Throated Swift" => TuckThen(TuckBenefit::LayAny),
        "Brewer's Blackbird" | "Bushtit" | "Common Grackle" | "Dickcissel" | "Red-Winged Blackbird"
        | "Yellow-Headed Blackbird" => TuckThen(TuckBenefit::LayThis),

        // ---- brown: predators ------------------------------------------
        "Golden Eagle" | "Great Horned Owl" | "Peregrine Falcon" => Hunt { below: 100 },
        "Greater Roadrunner" => Hunt { below: 50 },
        "Barred Owl" | "Cooper's Hawk" | "Northern Harrier" | "Red-Shouldered Hawk" | "Red-Tailed Hawk"
        | "Swainson's Hawk" => Hunt { below: 75 },
        "Anhinga" | "Black Skimmer" | "Common Merganser" | "Snowy Egret" | "White-Faced Ibis"
        | "Willet" => RollOutside { food: Fish },
        "American Kestrel" | "Barn Owl" | "Broad-Winged Hawk" | "Burrowing Owl" | "Eastern Screech-Owl"
        | "Ferruginous Hawk" | "Mississippi Kite" => RollOutside { food: Rodent },

        // ---- brown: other ----------------------------------------------
        "Bewick's Wren" | "Blue Grosbeak" | "Chimney Swift" | "Common Nighthawk" | "Lincoln's Sparrow"
        | "Song Sparrow" | "White-Crowned Sparrow" | "Yellow-Breasted Chat" => Move,
        "Gray Catbird" | "Northern Mockingbird" => RepeatBrown,
        "Hooded Merganser" => RepeatPredator,

        // ---- white -----------------------------------------------------
        "Bald Eagle" => GainAllFeeder { food: Fish },
        "Northern Flicker" => GainAllFeeder { food: Invertebrate },
        "American Goldfinch" => GainSupply { food: Seed, n: 3 },
        "Brown Pelican" => GainSupply { food: Fish, n: 3 },
        "Black-Necked Stilt" | "Carolina Wren" => Draw { n: 2 },
        "American Oystercatcher" => DraftPlayersPlusOne,
        "Brant" => DrawTray,
        "Say's Phoebe" => LayEachNest { nest: Nest::Bowl },
        "Ash-Throated Flycatcher" => LayEachNest { nest: Nest::Cavity },
        "Bobolink" => LayEachNest { nest: Nest::Ground },
        "Inca Dove" => LayEachNest { nest: Nest::Platform },
        "Atlantic Puffin" | "Bell's Vireo" | "California Condor" | "Cassin's Finch" | "Cerulean Warbler"
        | "Chestnut-Collared Longspur" | "Greater Prairie-Chicken" | "King Rail" | "Painted Bunting"
        | "Red-Cockaded Woodpecker" | "Roseate Spoonbill" | "Spotted Owl" | "Sprague's Pipit"
        | "Whooping Crane" | "Wood Stork" => BonusDraw2Keep1,
        "House Wren" => PlayAnother(Option::None),
        "Downy Woodpecker" | "Red-Eyed Vireo" | "Ruby-Crowned Kinglet" | "Tufted Titmouse" => {
            PlayAnother(Some(Forest))
        }
        "Eastern Bluebird" | "Mountain Bluebird" | "Savannah Sparrow" => PlayAnother(Some(Grassland)),
        "Great Blue Heron" | "Great Egret" => PlayAnother(Some(Wetland)),

        // ---- pink ------------------------------------------------------
        "Bronzed Cowbird" | "Brown-Headed Cowbird" | "Yellow-Billed Cuckoo" => {
            PinkLayOnLayAction { nest: Nest::Bowl, another: false }
        }
        "Barrow's Goldeneye" => PinkLayOnLayAction { nest: Nest::Cavity, another: true },
        "American Avocet" => PinkLayOnLayAction { nest: Nest::Ground, another: true },
        "Loggerhead Shrike" => PinkShrike,
        "Eastern Kingbird" => PinkPlayGain { h: Forest, food: Invertebrate },
        "Belted Kingfisher" => PinkPlayGain { h: Wetland, food: Fish },
        "Horned Lark" => PinkPlayTuck { h: Grassland },
        "Black Vulture" | "Black-Billed Magpie" | "Turkey Vulture" => PinkPredator,

        _ => return Option::None,
    })
}

/// The encoding for a European bird, by printed name (RULES-EUROPEAN §EU-7).
/// No card text is reproduced; each arm names the birds it covers.
pub fn european_power(name: &str) -> Option<Power> {
    Some(match name {
        // ---- food (§EU-7.3) --------------------------------------------
        "Coal Tit" | "Eurasian Nuthatch" => CacheSpendable,
        "Black Woodpecker" => GainAllFeeder { food: Invertebrate },
        "Bullfinch" => ResetGain { mask: SEED | FRUIT },
        "Hawfinch" => ResetGain { mask: SEED },
        "European Bee-Eater" => ResetGain { mask: INV },
        "Great Tit" => ResetGain { mask: ANY_FOOD },
        "Parrot Crossbill" => RemoveDieGainSeed,
        "Black-Headed Gull" => Steal { mask: ANY_FOOD, cache: false },
        "Common Kingfisher" => Steal { mask: FISH, cache: true },
        "Eurasian Jay" => Steal { mask: SEED, cache: true },
        "Red-Backed Shrike" => Steal { mask: INV, cache: true },
        "Little Owl" => Steal { mask: RODENT, cache: true },
        "European Robin" => GainAlreadyGained,
        "Bluethroat" | "Common Nightingale" => AllGainChosen,
        "White-Backed Woodpecker" => GainFeeder { mask: ANY_FOOD, may_cache: false },
        "Eurasian Nutcracker" => CacheOnForestBirds,
        "European Honey Buzzard" => TealResetGainAll { food: Invertebrate },
        "Carrion Crow" | "Griffon Vulture" => TealCachePerPredator,
        "Eurasian Magpie" => TealCubesCache { h: Grassland },
        "Eurasian Tree Sparrow" => PinkFoodActionEot { mask: SEED },
        "Eurasian Golden Oriole" => PinkFoodActionEot { mask: INV | FRUIT },

        // ---- eggs (§EU-7.4) --------------------------------------------
        "Dunnock" => TealCubesLay { h: Grassland },
        "Thekla's Lark" => DiscardForLay2 { food: Seed },
        "Common Goldeneye" => TealLayPerNest { nest: Nest::Cavity },
        "Common Cuckoo" => PinkLayOnLayActionNests { nests: nest_bit(Nest::Bowl) | nest_bit(Nest::Ground) },
        "Lesser Whitethroat" | "Black Redstart" => TealLayHabitatNoEggs,
        "Red-Legged Partridge" => LayColumn,
        "Eleonora's Falcon" => RollOutsideLay { food: Rodent },

        // ---- cards (§EU-7.5) -------------------------------------------
        "Black-Throated Diver" | "White-Throated Dipper" | "White Stork" => TrayRefresh,
        "Common Little Bittern" => TrayTakeLiving { h: Grassland },
        "Squacco Heron" => TrayTakeLiving { h: Wetland },
        "Savi's Warbler" => DrawOthersDeck { n: 2 },
        "Great Crested Grebe" | "Wilson's Storm Petrel" => DrawAsidePerEmpty,

        // ---- flocking (§EU-7.6) ----------------------------------------
        "Common Chaffinch" | "Common Chiffchaff" => TuckBehindBirds { max: 5, draw: false },
        "Mute Swan" => TuckBehindBirds { max: 3, draw: true },
        "Ruff" => TealTuckDraw { max: 3 },
        "Hooded Crow" => TuckPerCubes { h: Grassland },
        "Greater Flamingo" => TuckPerCubes { h: Wetland },
        "Audouin's Gull" => DeckDraw2Tuck1,
        "Common Swift" => TealDiscardTuck { mask: INV },
        "House Sparrow" => TealDiscardTuck { mask: SEED },
        "Common Starling" | "Eurasian Collared-Dove" => TealDiscardTuck { mask: ANY_FOOD },
        "European Goldfinch" => PinkTuckDeck,
        "Snow Bunting" => PinkTuckHandDrawEot,

        // ---- hunting and fishing (§EU-7.1, §EU-7.2) ----------------------
        "Bonelli's Eagle" | "Eastern Imperial Eagle" | "Eurasian Sparrowhawk" | "Northern Goshawk" => {
            PayRodentsWithCards
        }
        "Common Buzzard" | "Red Kite" | "Eurasian Hobby" | "Montagu's Harrier" => PlayOnTop,
        "Northern Gannet" => RollOutsideEach { food: Fish },

        // ---- other (§EU-7.7, §EU-7.8) ----------------------------------
        "Long-Tailed Tit" | "Common Blackbird" | "European Roller" | "Grey Heron" => Sideways,
        "Eurasian Green Woodpecker" | "Greylag Goose" | "Cetti's Warbler" => CountsDouble,
        "Common Moorhen" => PayThenPlay { pay: PlayPayment::AnyFood, h: Wetland },
        "Goldcrest" => PayThenPlay { pay: PlayPayment::Card, h: Forest },
        "Short-Toed Treecreeper" => PayThenPlay { pay: PlayPayment::Egg, h: Forest },
        "Yellowhammer" | "Moltoni's Warbler" | "White Wagtail" => TealPlayIfAllActions,
        "Red Knot" | "Black-Tailed Godwit" => BonusThen(BonusThen::Draw3Keep1),
        "Corsican Nuthatch" => BonusThen(BonusThen::Die),
        "Snowy Owl" | "Little Bustard" => BonusThen(BonusThen::CardOrEgg),
        "European Turtle Dove" => BonusThen(BonusThen::DieEggOrCard),

        _ => return Option::None,
    })
}

/// The encoding for an Oceania bird, by printed name (RULES-OCEANIA §OC-7).
/// No card text is reproduced; each arm names the birds it covers.
pub fn oceania_power(name: &str) -> Option<Power> {
    let nests = |a: Nest| nest_bit(a) | nest_bit(Nest::Wild);
    Some(match name {
        // ---- food (§OC-7.1) --------------------------------------------
        "Spangled Drongo" => PinkNectar,
        "Lesser Frigatebird" => AllEggForWild { h: Wetland },
        "Silvereye" => AllGainSupply { food: Nectar },
        "Eastern Rosella" => AllGainPlus { all: Nectar, me: Seed },
        "Many-Colored Fruit-Dove" => AllGainPlus { all: Fruit, me: Fruit },
        "Count Raggi's Bird-of-Paradise" => ChooseOther(OtherKind::BothGain(Fruit)),
        "Eastern Whipbird" => ChooseOther(OtherKind::BothGain(Seed)),
        "Lewin's Honeyeater" => ChooseOther(OtherKind::BothGain(Nectar)),
        "Regent Bowerbird" => ChooseOther(OtherKind::BothGain(Invertebrate)),
        "Rufous-Banded Honeyeater" => DiscardGain { give: Invertebrate, get: Nectar },
        "Korimako" => DiscardEach { mask: RODENT, max: 255, per: PerDiscard::Nectar },
        "Mistletoebird" => GainOrTrade { gain: Fruit, give: Fruit, get: Nectar },
        "New Holland Honeyeater" => GainFeeder { mask: NECTAR, may_cache: false },
        "Kererū" => NeighborHas { side: Side::Left, food: Nectar, then: NeighborThen::Gain },
        "Pesquet's Parrot" => NeighborHas { side: Side::Right, food: Nectar, then: NeighborThen::Gain },
        "Red-Capped Robin" => NeighborHas { side: Side::Left, food: Invertebrate, then: NeighborThen::Gain },
        "Red-Necked Avocet" => NeighborHas { side: Side::Either, food: Invertebrate, then: NeighborThen::Gain },
        "Emu" => GainAllShare { food: Seed },
        "Rainbow Lorikeet" => NectarFor2Dice,
        "Red Wattlebird" => NectarPerSmallForest { below: 49 },
        "Masked Lapwing" => ResetGainEachType,
        "Australian Owlet-Nightjar" => PinkFoodActionEot { mask: INV },

        // ---- cards (§OC-7.2) -------------------------------------------
        "Brolga" => ChooseOther(OtherKind::LayDraw2),
        "Australasian Shoveler" => ChooseOther(OtherKind::BothDrawDeck),
        "Pink-Eared Duck" | "Green Pygmy-Goose" => Draw2KeepGive,
        "Kelp Gull" => DiscardEach { mask: ANY_FOOD, max: 255, per: PerDiscard::Draw },
        "Australian Shelduck" => TrayNest { nests: nests(Nest::Cavity) },
        "Musk Duck" => TrayNest { nests: nests(Nest::Ground) },
        "Royal Spoonbill" => TrayNest { nests: nests(Nest::Platform) },
        "Willie-Wagtail" => TrayNest { nests: nests(Nest::Bowl) },

        // ---- eggs (§OC-7.3) --------------------------------------------
        "Horsfield's Bronze-Cuckoo" => PinkLaySmall { below: 30 },
        "Pheasant Coucal" => PinkLayThis,
        "Princess Stephanie's Astrapia" => ChooseOther(OtherKind::BothLay),
        "Horsfield's Bushlark" => DiscardForLay2 { food: Seed },
        "Peaceful Dove" => DiscardEach { mask: SEED, max: 255, per: PerDiscard::LayThis },
        "Stubble Quail" => DiscardEach { mask: ANY_FOOD, max: 6, per: PerDiscard::LayThis },
        "Pūkeko" => LayAdjacent,
        "White-Breasted Woodswallow" => LayEachInRow { h: Some(Grassland) },
        "Pacific Black Duck" => LayPer2Eggs { h: Wetland },
        "Spotless Crake" => LayEachInRow { h: Some(Wetland) },
        "Little Pied Cormorant" => LayEachNest { nest: Nest::Platform },
        "Malleefowl" | "Orange-Footed Scrubfowl" => LayEachNest { nest: Nest::Ground },
        "Red-Backed Fairywren" => LayEachNest { nest: Nest::Wild },
        "Black Swan" => LayEachWingspan { over: true, cm: 100 },
        "Splendid Fairywren" => LayEachWingspan { over: false, cm: 30 },

        // ---- flocking (§OC-7.4) ----------------------------------------
        "Galah" => ChooseOther(OtherKind::Galah),
        "Crimson Chat" => DiscardEach { mask: ANY_FOOD, max: 1, per: PerDiscard::TuckDeck },
        "Cockatiel" => DiscardTuckTray { food: Seed },
        "Australian Zebra Finch" => NeighborHas { side: Side::Right, food: Seed, then: NeighborThen::TuckDeck },
        "Sulphur-Crested Cockatoo" => TuckThen(TuckBenefit::AllGain(Nectar)),
        "Major Mitchell's Cockatoo" => TuckThen(TuckBenefit::AllGain(Seed)),
        "Noisy Miner" => TuckThen(TuckBenefit::Lay2ThisOthersLay1),
        "Budgerigar" => TuckSmallestTray,
        "Maned Duck" => TuckUpTo3GainSeed,
        "Australasian Pipit" => TuckDeckEachInRow { h: Some(Grassland) },
        "Blyth's Hornbill" => EggsForTucks { nest: Nest::Cavity },
        "Welcome Swallow" => TuckDeckEachInRow { h: Option::None },
        "Black Noddy" => ResetGainAllTuck { food: Fish },
        "Grey Teal" => Look3KeepLiving { h: Wetland },
        "Australian Ibis" => DiscardPileDraw2,

        // ---- hunting and fishing (§OC-7.5) -----------------------------
        "Little Penguin" => Penguin,
        "Rufous Owl" => TrayTuckBelow { below: 75 },
        "Rufous Night-Heron" => HuntX { test: HuntTest::LivesIn(Wetland), cache: Option::None },
        "Brown Falcon" => HuntX { test: HuntTest::CostHas(INV | RODENT), cache: Option::None },
        "Wedge-Tailed Eagle" => HuntX { test: HuntTest::Over(65), cache: Some(Rodent) },
        "Grey Butcherbird" => HuntX { test: HuntTest::Below(40), cache: Some(Rodent) },
        "Black-Shouldered Kite" => ResetGainGive,
        "Grey Shrikethrush" => ResetGainAllMayCache { food: Rodent },
        "White-Faced Heron" => ResetGainAllMayCache { food: Fish },
        "Tawny Frogmouth" => ResetCache { mask: INV | RODENT, gain: false },
        "White-Bellied Sea-Eagle" => ResetCache { mask: FISH | RODENT, gain: true },
        "Laughing Kookaburra" => ResetGainPred { mask: INV | FISH | RODENT },
        "Sacred Kingfisher" => PinkFoodActionEotPred { mask: INV | FISH | RODENT },

        // ---- bonus cards (§OC-7.6) -------------------------------------
        "North Island Brown Kiwi" => BonusSwap4Keep2,
        "Plains-Wanderer" => BonusPerBirdKeep1 { h: Grassland },
        "Kea" => BonusKea,
        "Abbott's Booby" => BonusDraw3Discard2,
        "Wrybill" => BonusFromDiscard,
        "Kākāpō" => BonusDraw4Keep1,

        // ---- other (§OC-7.7–7.10) --------------------------------------
        "Superb Lyrebird" => Copy { left: false, row: Forest },
        "Tūī" => Copy { left: true, row: Forest },
        "Red-Winged Parrot" => GiveNectar,
        "Southern Cassowary" => ReplaceForest,
        "Australian Reed Warbler" => PlayDiscount(Wetland),
        "Golden-Headed Cisticola" => PlayDiscount(Grassland),
        "Grey Warbler" => PlayDiscount(Forest),
        "Magpie-Lark" => EggsThenPlay,
        "Grey-Headed Mannikin" => PlayAtGameEnd { disc: 1 },
        "Gould's Finch" => PlayAtGameEnd { disc: 0 },
        "Australian Raven" => CacheFromSupply { mask: ANY_FOOD, max: 5 },
        "Crested Pigeon" => CacheFromSupply { mask: SEED, max: 8 },
        "Australian Magpie" => MagpieRowColumn,
        "South Island Robin" => NeighborHas { side: Side::Right, food: Invertebrate, then: NeighborThen::Cache },

        _ => return Option::None,
    })
}

/// The encoding for an Asia bird, by printed name (RULES-ASIA §AS-5). No card
/// text is reproduced; each arm names the birds it covers.
/// The encoding for an Americas bird (RULES-AMERICAS §AM-6), by printed name.
pub fn americas_power(name: &str) -> Option<Power> {
    Some(match name {
        // ---- hummingbirds (§AM-6.1) ------------------------------------
        "Altamira Oriole" => AttractHum { other_row: true },
        "Blue-Grey Tanager" => AttractHum { other_row: false },
        "Blue-and-Yellow Macaw" => TuckForHum { attract: true },
        "Scarlet Macaw" => TuckForHum { attract: false },
        "Strange-Tailed Tyrant" => TuckReturnRow,
        "Bananaquit" => ReturnIfIn { h: Forest },
        "Clay-Colored Thrush" => ReturnIfIn { h: Wetland },
        "Golden-Headed Manakin" => HumGroups { groups: EMERALD | MANGO },
        "Orange-Breasted Bunting" => HumGroups { groups: MANGO | TOPAZ },
        "Resplendent Quetzal" => HumGroups { groups: BRILLIANT | EMERALD },
        "Tropical Parula" => HumGroups { groups: BEE | TOPAZ },
        "Vermilion Flycatcher" => HumGroups { groups: BEE | BRILLIANT },
        "Common Pauraque" => AllHum { kind: HumKind::Attract },
        "Screaming Piha" => AllHum { kind: HumKind::Any },
        "Turquoise-Browed Motmot" => AllHum { kind: HumKind::Return },
        "Verdin" => DiscardForHum { food: Invertebrate },
        "Crested Oropendola" => HumDownTuck2,
        "Bat Falcon" => BatFalcon,
        "Muscovy Duck" => TealHum { attract: true },
        "Andean Cock-of-the-Rock" => TealHum { attract: false },

        // ---- bonus cards (§AM-6.2) -------------------------------------
        "Antioquia Brushfinch" => BonusPerHum,
        "Black Rail" => BonusPerNest { nest: Nest::Ground },
        "Horned Guan" => BonusPerNest { nest: Nest::Platform },
        "Marsh Seedeater" => BonusPerNest { nest: Nest::Bowl },
        "Sun Parakeet" => BonusPerNest { nest: Nest::Cavity },
        "Brazilian Merganser" => BonusPerBirdKeep1 { h: Wetland },
        "White-Browed Tit-Spinetail" => BonusPerBirdKeep1 { h: Forest },
        "Titicaca Grebe" => BonusDraft,

        // ---- cards and tucking (§AM-6.3) -------------------------------
        "Amazonian Parrotlet" => TealDraw2Tuck,
        "American Flamingo" => TuckUpTo { max: 2, then: Some(TuckBenefit::Gain(INV)) },
        "Blue-Headed Parrot" => DeckSort { mask: SEED | FRUIT, tuck_match: false },
        "Hooded Siskin" => DeckSort { mask: SEED, tuck_match: true },
        "Brazilian Teal" => NeighborCards { left: false },
        "Chiloé Wigeon" => NeighborCards { left: true },
        "Great-Tailed Grackle" => Grackle,
        "Inca Tern" => CardsForCards { max: 3 },
        "Scarlet Ibis" => IbisTuckDraw,
        "Snowy Albatross" => TrayLargest,
        "Southern Rough-Winged Swallow" => FoodDraw2Tuck { food: Invertebrate },
        "Western Rockhopper Penguin" => FoodDraw2Tuck { food: Fish },
        "Southern Screamer" => Screamer,
        "Sungrebe" => EggDraw,
        "Sunbittern" => TealAllDraw4,
        "Wattled Jacana" => Jacana,
        "White-Throated Magpie-Jay" => TealTuckAdjacent,
        "Yellow Warbler" => Warbler,

        // ---- food and caching (§AM-6.4) --------------------------------
        "Amazon Kingfisher" => ResetCacheAll { mask: FISH },
        "Boat-Billed Heron" => ResetCacheAll { mask: INV | FISH },
        "Roadside Hawk" => ResetCacheAll { mask: INV | RODENT },
        "Cocoi Heron" => ResetCache { mask: FISH | RODENT, gain: false },
        "Jabiru" => ResetCache { mask: INV | FISH, gain: false },
        "Little Blue Heron" => ResetCache { mask: INV | FISH, gain: false },
        "Rufescent Tiger-Heron" => ResetCache { mask: INV | FISH | RODENT, gain: false },
        "Spectacled Owl" => ResetCache { mask: RODENT, gain: false },
        "Savanna Hawk" => ResetCacheAllGain { mask: INV | RODENT },
        "Harpy Eagle" => CacheSupplyPred { food: Rodent },
        "Red-Legged Seriema" => Seriema,
        "Great Potoo" => PotooGain,
        "Spotted Puffbird" => GainSupply { food: Invertebrate, n: 1 },
        "Squirrel Cuckoo" => CacheFromSupply { mask: ANY_FOOD, max: 1 },
        "Great Curassow" => Curassow,
        "Oilbird" => Oilbird,
        "Red-Billed Scythebill" => GainNotInFeeder,
        "Red-Headed Barbet" => GainOthersHave,
        "Tropical Royal Flycatcher" => GiveForTwo { food: Invertebrate },
        "Little Tinamou" => AllEggForCoreFood { h: Forest },
        "Limpkin" => Limpkin,
        "Ferruginous Pygmy-Owl" => TuckSmallCache { below: 75 },
        "Keel-Billed Toucan" => TealCacheOnCost { food: Fruit },
        "White-Tipped Dove" => TealCacheOnCost { food: Seed },
        "Rufous-Naped Wren" => TealGainPerEmpty { food: Invertebrate },

        // ---- eggs (§AM-6.5) --------------------------------------------
        "American Golden-Plover" => LayOnEmpty,
        "Elegant Trogon" => DiscardForLay1 { food: Invertebrate },
        "Grassland Sparrow" => DiscardEach { mask: SEED, max: 255, per: PerDiscard::LayThis },
        "Rufous-Collared Sparrow" => CachedForLay2,
        "Red-Breasted Meadowlark" => CardForLayAny,
        "Variable Seedeater" => Seedeater,
        "Firewood-Gatherer" => MoveEggs,
        "Greater Rhea" => LayIfAdjacentNest { nest: Nest::Ground },
        "Orinoco Goose" => LayIfAdjacentNest { nest: Nest::Cavity },
        "Peruvian Sierra-Finch" => LayIfAdjacentNest { nest: Nest::Bowl },
        "Smooth-Billed Ani" => LayIfAdjacentNest { nest: Nest::Platform },
        "Monk Parakeet" => LayEachNest { nest: Nest::Wild },
        "Least Seedsnipe" => TealLayPerBird { h: Wetland },
        "Southern Lapwing" => TealEggOrCardPerEmpty,
        "King Vulture" => LayEachIf(EachCond::CostHas(RODENT)),
        "Long-Wattled Umbrellabird" => LayEachNest { nest: Nest::Bowl },
        "Ocellated Turkey" => LayEachIf(EachCond::NotBrown),
        "Spotted Nothura" => LayEachIf(EachCond::LimitAtLeast(5)),
        "Vampire Ground-Finch" => LayEachIf(EachCond::CostWild),

        // ---- movement, copies, plays (§AM-6.6-6.9) ---------------------
        "Great Kiskadee" | "Lineated Woodpecker" | "Tropical Kingbird" => MoveWithCube,
        "Blue-Black Grassquit" => CopyAny { row: Grassland },
        "Nanday Parakeet" => TuckThen(TuckBenefit::CopyRight),
        "Toco Toucan" => ActivateRowAny,
        "Correndera Pipit" | "Red-Crested Cardinal" | "Ultramarine Grosbeak" => PlayInColumn,
        "Rufous Hornero" => Hornero,

        // ---- pink (§AM-6.10) -------------------------------------------
        "Andean Condor" => PinkTuckEotDraw,
        "Barred Antshrike" => PinkResetGain { food: Invertebrate },
        "Paradise Tanager" => PinkResetGain { food: Fruit },
        "Plain Chachalaca" => PinkResetGain { food: Seed },
        "Yellow-Headed Caracara" => PinkResetCache { mask: INV | RODENT },
        "Ruddy Ground Dove" => PinkResetLay,
        "Blue-Footed Booby" => PinkLayTuck,
        "Hoatzin" => PinkNoBrownEot,
        "Magnificent Frigatebird" => PinkDrawBoth,
        "Neotropic Cormorant" => PinkLayAllGain { food: Fish },
        "Shiny Cowbird" => PinkLayRow,

        _ => return Option::None,
    })
}

pub fn asia_power(name: &str) -> Option<Power> {
    Some(match name {
        // ---- food (§AS-5.1) --------------------------------------------
        "Azure Tit" => GainSupplyOf { mask: INV | SEED | FRUIT },
        "Common Green Magpie" => GainFeeder { mask: INV | RODENT, may_cache: true },
        "Coppersmith Barbet" => GainFeeder { mask: INV | FRUIT, may_cache: false },
        "Great Spotted Woodpecker" => GainFeeder { mask: INV | SEED, may_cache: false },
        "Desert Wheatear" => RollGainShown { h: Grassland },
        "White-Browed Tit-Warbler" => RollGainShown { h: Forest },
        "Olive-Backed Sunbird" => AllRollGain,
        "Graceful Prinia" => EggForFood { food: Invertebrate },
        "Scaly-Breasted Munia" => SeedOrDeckTuck,
        "Verditer Flycatcher" => GainIfFeederGained { had: Invertebrate, get: Fruit },
        "White-Crested Laughingthrush" => TuckThen(TuckBenefit::Feeder(INV | SEED | FRUIT)),
        "Himalayan Monal" => AllGainLay { food: Seed },
        "Eurasian Hoopoe" => StealNeighbors { food: Invertebrate },
        "Eurasian Treecreeper" => TealGainPer3Eggs { h: Forest, mask: INV | SEED },
        "Oriental Magpie-Robin" => TealGainPer3Eggs { h: Grassland, mask: INV | SEED },
        "Gray Wagtail" => TealGainIfAllActions { n: 2 },

        // ---- caching (§AS-5.2) -----------------------------------------
        "Willow Tit" => CacheFromFeeder { mask: INV | SEED | FRUIT },
        "Brown Shrike" => AllCacheFromSupply { h: Grassland, food: Invertebrate },
        "Large-Billed Crow" => CacheThenMayTuck,
        "Rook" => CacheOrTuckThenTuck,
        "House Crow" => TealCacheEach { row: true },
        "Sri Lanka Blue-Magpie" => TealCacheEach { row: false },

        // ---- eggs (§AS-5.3) --------------------------------------------
        "Common Tailorbird" => LayNestGroup,
        "Violet Cuckoo" => PinkLayOver { nests: 0, below: 30, over: 2 },
        "Asian Koel" => PinkLayOver { nests: nest_bit(Nest::Platform), below: 0, over: 3 },
        "Bearded Reedling" => TealLayPerColumnEggs,
        "Black Stork" => TealLayNeighbors,
        "Fire-Fronted Serin" => TealLayPerLeft,
        "Green Pheasant" => AllLayN { all: 1, extra: 0 },
        "Rock Pigeon" => AllLayN { all: 1, extra: 1 },
        "Golden Pheasant" => AllLayN { all: 2, extra: 2 },
        "Zebra Dove" => AllDiscardForLay { food: Seed },
        "Red Junglefowl" => LayIfFewEggs { n: 6 },
        "Crested Lark" => DiscardForLay1 { food: Seed },
        "Little Ringed Plover" => CardForLay,
        "Black Drongo" => TrayDiscardLay { predator: false },
        "Red-Wattled Lapwing" => TrayDiscardLay { predator: true },
        "Satyr Tragopan" => GiveCardThen { lay: true },
        "Red-Vented Bulbul" => LayIfHas { food: Fruit },
        "Common Iora" => LayInColumn,
        "Desert Finch" => LayPerOtherIn { h: Grassland },
        "Asian Emerald Dove" => LayColumnEach { n: 2 },

        // ---- cards and flocking (§AS-5.4) ------------------------------
        "Brambling" => TealDrawTuck { draw: 2, tuck: 2, must: false },
        "Twite" => TealDrawTuck { draw: 2, tuck: 2, must: true },
        "Mandarin Duck" => TealDraw5 { give: true },
        "Ruddy Shelduck" => TealDraw5 { give: false },
        "Common Teal" => TealDrawPer3Eggs { h: Wetland },
        "Common Sandpiper" => DrawPerEggKeep1 { h: Some(Wetland) },
        "Little Grebe" => DrawPerEggKeep1 { h: Option::None },
        "Little Egret" => DrawOthersKeepIf { test: HuntTest::LivesIn(Wetland) },
        "Plumbeous Redstart" => DrawOthersKeepIf { test: HuntTest::CostHas(INV | SEED) },
        "Yellow Bittern" => DrawTraySlot { k: 1 },
        "Sarus Crane" => AllEggForCard,
        "Red Avadavat" => GiveCardThen { lay: false },
        "Green Bee-Eater" => TrayTuckCost { mask: INV },
        "Grandala" => TuckIfLaidHere,
        "Eurasian Coot" => TuckUpTo { max: 3, then: Option::None },
        "Baya Weaver" => TuckUpTo { max: 3, then: Some(TuckBenefit::LayThis) },
        "Rosy Starling" => TuckUpTo { max: 3, then: Some(TuckBenefit::Gain(INV)) },
        "Ibisbill" => AllDrawGainPlus { food: Invertebrate },
        "Indian Peafowl" => AllDraw2Plus1,
        "Smew" => Draw4Tuck2,
        "Great Hornbill" => AllTuckCache { h: Forest, food: Fruit },
        "Blue Rock-Thrush" => MoveToNeighbor { left: true },
        "Spotted Dove" => MoveToNeighbor { left: false },

        // ---- hunting and fishing (§AS-5.5) -----------------------------
        "Oriental Bay-Owl" => TealPredators,
        "Philippine Eagle" => TealRodentRoll,
        "Stork-Billed Kingfisher" => RollPerBird { h: Wetland },
        "White-Throated Kingfisher" => PushLuck { dice: 1, mask: INV | FISH | RODENT },
        "Purple Heron" => PushLuck { dice: 2, mask: INV | FISH },
        "Forest Owlet" => PushLuck { dice: 2, mask: INV | RODENT },
        "Brahminy Kite" => PushLuck { dice: 3, mask: FISH | RODENT },
        "Sri Lanka Frogmouth" => RollAnyCache { dice: 1, food: Invertebrate, all_card: true },
        "Rhinoceros Auklet" => RollAnyCache { dice: 2, food: Fish, all_card: true },
        "Eurasian Kestrel" => RollAnyCache { dice: 3, food: Rodent, all_card: false },
        "Eurasian Marsh-Harrier" | "Eurasian Eagle-Owl" => DrawWingspanLuck,
        "Great Cormorant" => MoveFishRoll,

        // ---- bonus cards (§AS-5.6) -------------------------------------
        "Indian Vulture" => CopyBonus { left: false },
        "Greater Adjutant" => CopyBonus { left: true },
        "White-Headed Duck" => BonusDrawNKeep1 { n: 3 },
        "Spoon-Billed Sandpiper" | "Crested Ibis" => BonusDraw2OthersPay,
        "Red-Crowned Crane" => ScoreBonusNow { swap: true },
        "Great Indian Bustard" => ScoreBonusNow { swap: false },

        // ---- other (§AS-5.7) -------------------------------------------
        "Rose-Ringed Parakeet" => CopyWhite,
        "Black-Naped Oriole" => TealAllActionsBundle,
        "Common Myna" => Copy { left: true, row: Grassland },
        "Small Minivet" => PlayIgnore { h: Forest, food: Invertebrate },
        "Trumpeter Finch" => PlayIgnore { h: Grassland, food: Seed },

        _ => return Option::None,
    })
}

/// The encoding for a bird of the promo packs (RULES-PROMOS §PR-6), by printed name.
pub fn promo_power(name: &str) -> Option<Power> {
    use TuckBenefit as T;
    Some(match name {
        // ---- promoUS (Birds of the U.S.A.) -------------------------------
        "Acadian Flycatcher" => DrawReveal { then: RevealThen::GainCacheInv },
        "American Cliff Swallow" => LayRowColumn,
        "American Wigeon" => AllTuckIn { h: Wetland },
        "Black Rosy Finch" => RosyFinch,
        "Black-and-White Warbler" => RollOpposite,
        "Blue-Winged Teal" => ResetDrawSeed,
        "Boat-Tailed Grackle" => PinkCache { from_supply: false, die: true },
        "Brown Creeper" => PlayPlus { h: Some(Forest), then: PlusThen::Brown },
        "Brown Thrasher" => TrayCopy,
        "Cactus Wren" => CardNestLay2,
        "California Scrub-Jay" => PinkUpgrade,
        "Eastern Meadowlark" => LayThisOthersNest { n: 2, nest: Nest::Ground },
        "Eastern Whip-Poor-Will" => WhipPoorWill,
        "Laughing Gull" => PinkResetEot { cache: false },
        "Lesser Prairie-Chicken" => PrairieChicken,
        "Mountain Quail" => MountainQuail,
        "Phainopepla" => AdjBrown,
        "Prairie Falcon" => PrairieFalcon,
        "Purple Finch" => DrawThenTuck,
        "Pyrrhuloxia" => Pyrrhuloxia,
        "Scarlet Tanager" => Tanager,
        "Surfbird" => Surfbird,
        "Virginia Rail" => VirginiaRail,
        "Western Screech-Owl" => ScreechOwl,
        "Yellow-Billed Magpie" => ActivatePredators,
        // ---- promoCA (Birds of Canada) -----------------------------------
        "Black-Capped Chickadee" => PlayFromTray,
        "Blackpoll Warbler" => PlayPlus { h: Option::None, then: PlusThen::Bonus },
        "Canada Jay" => CanadaJay,
        "Canada Warbler" => AllLayOrDraw,
        "Dovekie" => Dovekie,
        "Evening Grosbeak" => AllBonusPlus1,
        "Great Grey Owl" => PenguinOf { food: Rodent },
        "Greater Scaup" => DeckLook { mode: LookMode::Scaup },
        "Greater Snow Goose" => MoveEggs4,
        "Gyrfalcon" => DeckLook { mode: LookMode::Gyrfalcon },
        "Harlequin Duck" => FoodTrayTuck2 { mask: INV | FISH },
        "Ivory Gull" => IvoryGull,
        "King Eider" => GainDieIf { cond: DieCond::FewerFood(4) },
        "Northern Pintail" => Pintail,
        "Northern Saw-Whet Owl" => RollOutsideGainCache { food: Rodent },
        "Ovenbird" => PinkPlayed { cond: PlayedCond::StarNest },
        "Pine Grosbeak" => Grosbeak,
        "Piping Plover" => PipingPlover,
        "Qupanuaq" => TuckForBonus,
        "Rock Ptarmigan" => Ptarmigan,
        "Rufous Hummingbird" => BonusDraftN,
        "Rusty Blackbird" => BonusSwapPlus1,
        "Sharp-Tailed Grouse" => PinkPlayLay { h: Grassland },
        "Tufted Puffin" => Puffin,
        "Varied Thrush" => CachePerForestCost,
        // ---- promoUK (British Birds) -------------------------------------
        "Dartford Warbler" => AllLayEachNest { nest: Nest::Bowl },
        "Eurasian Blackcap" => LayEachIf(EachCond::CostHas(FRUIT)),
        "Eurasian Blue Tit" => PinkGain { food: Seed },
        "Eurasian Skylark" => PinkBonus,
        "Eurasian Wigeon" => TrayCostTake { mask: SEED },
        "European Golden Plover" => TuckThen(T::EachGains),
        "European Greenfinch" => GainAllFeeder { food: Seed },
        "European Shag" => TuckThen(T::Gain(FISH)),
        "European Stonechat" => DiscardEach { mask: INV | SEED | FRUIT, max: 3, per: PerDiscard::LayThis },
        "Garden Warbler" => PlayPlus { h: Option::None, then: PlusThen::LayBoth },
        "Lesser Spotted Woodpecker" => DiscardForLay2 { food: Invertebrate },
        "Manx Shearwater" => TuckDeckPer { per: PerCount::StarNests },
        "Marsh Warbler" => CopyYellow,
        "Meadow Pipit" => AllLayEachNest { nest: Nest::Ground },
        "Ruddy Turnstone" => DrawReveal { then: RevealThen::GainInv },
        "Sand Martin" => TuckDeckPer { per: PerCount::OthersInRow },
        "Sandwich Tern" => GiveFoodThen { mask: FISH, then: GiveThen::TuckLay },
        "Song Thrush" => PinkGain { food: Invertebrate },
        "Tawny Owl" => TuckHandCount { food: Rodent },
        "Tundra Swan" => PinkDrawEot { tray: false },
        "Western Capercaillie" => BonusKeepGive,
        "Western Jackdaw" => CacheForDice,
        "Western Yellow Wagtail" => Wagtail,
        "Whooper Swan" => TuckColumn,
        "Willow Warbler" => TealCubesTuckDeck { h: Forest },
        // ---- promoNZ (Birds of New Zealand) ------------------------------
        "Black Robin" => BonusPass,
        "Blue Duck" => ResetLayIfNo { food: Rodent },
        "Fernbird" => DrawReveal { then: RevealThen::Fernbird },
        "Great Spotted Kiwi" => Kiwi,
        "Long-Tailed Cuckoo" => PinkLayRow,
        "Magenta Petrel" => BonusGiveDraw2,
        "New Zealand Dabchick" => DeckLook { mode: LookMode::Dabchick },
        "New Zealand Fairy Tern" => BonusForFish,
        "New Zealand Falcon" => TuckSmallCache { below: 65 },
        "New Zealand Rock Wren" => BonusCycle,
        "New Zealand Scaup" => DeckSort { mask: INV, tuck_match: false },
        "North Island Kōkako" => MayResetGain { mask: FRUIT | NECTAR },
        "Paradise Shelduck" => Shelduck,
        "Red-Crowned Parakeet" => TuckThen(T::Feeder(ANY_FOOD)),
        "Rifleman" => GainIfFeederLacks { lack: Rodent, gain: Invertebrate },
        "Shore Plover" => ShorePlover,
        "South Island Saddleback" => PlayPlus { h: Some(Forest), then: PlusThen::CacheSpent },
        "South Island Takahē" => Takahe,
        "Spotted Shag" => TuckUpTo { max: 5, then: Option::None },
        "Stitchbird" => Stitchbird,
        "Tomtit" => CacheFor { mask: INV, then: CacheThen::LayThis },
        "Variable Oystercatcher" => DiscardDraft,
        "Weka" => PinkResetEot { cache: true },
        "Yellow-Eyed Penguin" => PenguinPlay,
        "Yellowhead" => ResetCacheTwice { mask: INV },
        // ---- promoEurope (Birds of Continental Europe) -------------------
        "Alpine Swift" => AlpineSwift,
        "Black-Necked Grebe" => PinkPlayed { cond: PlayedCond::Cost3 },
        "Common Crane" => TopDiscardGain { food: Seed },
        "Common Eider" => EggToAdjDraw,
        "Common Murre" => TuckDeckPer { per: PerCount::RowColumnOthers },
        "Common Pheasant" => PheasantLay,
        "Common Snipe" => Snipe,
        "Common Tern" => OtherHasGain { food: Fish },
        "Common Wood Pigeon" => PairGain,
        "Crested Tit" => CrestedTit,
        "Eurasian Curlew" => CurlewLay,
        "Eurasian Siskin" => Siskin,
        "Eurasian Wren" => PinkPlayed { cond: PlayedCond::White },
        "Eurasian Wryneck" => GainDieIf { cond: DieCond::MoreThanNeighbors },
        "European Herring Gull" => TuckThen(T::DiscardTop),
        "European Serin" => DiscardAllTuck3,
        "Iberian Magpie" => LayAdjNest { nest: Nest::Platform, n: 2 },
        "Italian Sparrow" => LayIfEggs23,
        "Marsh Tit" => NeighborTypes { left: false },
        "Mediterranean Shearwater" => BonusSwap4Draw,
        "Merlin" => PinkFlockTuck,
        "Red-Footed Falcon" => OtherHasGain { food: Rodent },
        "Spotless Starling" => DrawReveal { then: RevealThen::Copy },
        "Tree Pipit" => GainOthersEggFor { food: Invertebrate },
        "Western House Martin" => NeighborTypes { left: true },
        // ---- promoAsia (Additional Asian Avians) -------------------------
        "Bali Starling" => BonusRedraw,
        "Bengal Florican" => Florican,
        "Black-and-Yellow Broadbill" => PinkCache { from_supply: true, die: false },
        "Blood Pheasant" => GainNotShown,
        "Brahminy Starling" => DiscardEach { mask: ANY_FOOD, max: 3, per: PerDiscard::TuckDeckDie },
        "Chinese Copper Pheasant" => ColumnLay,
        "Crimson-Bellied Tragopan" => GiveFoodThen { mask: ANY_FOOD, then: GiveThen::Lay2 },
        "Daurian Jackdaw" => Jackdaw,
        "Demoiselle Crane" => DeckLook { mode: LookMode::Crane },
        "Giant Fish Owl" => FishOwl,
        "Great Argus" => CacheFor { mask: INV | SEED | FRUIT, then: CacheThen::LayIn(Forest) },
        "Great Eared Nightjar" => Nightjar,
        "Greater Racket-Tailed Drongo" => TuckCopy,
        "Greater Spotted Eagle" => TrayTuckTotal { below: 45 },
        "Indian Courser" => PinkDrawEot { tray: true },
        "Indian Paradise Flycatcher" => ParadiseFlycatcher,
        "Luzon Bleeding-Heart" => PointsLuck,
        "Nicobar Pigeon" => TuckUpTo { max: 5, then: Option::None },
        "Pacific Sea-Eagle" => TuckHandCount { food: Fish },
        "Pinktail" => TuckDeckPer { per: PerCount::Flocking },
        "Purple Sunbird" => ResetEachGain,
        "Steppe Eagle" => BonusFromDiscard3,
        "Sulu Hornbill" => BonusPerOtherBonusBirds,
        "Taiwan Blue-Magpie" => ResourceFor2Dice,
        "Whiskered Treeswift" => CacheFor { mask: INV, then: CacheThen::Draw },
        _ => return Option::None,
    })
}

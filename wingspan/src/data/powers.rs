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
    /// Copy a brown power in the forest of the `left` / right neighbour.
    Copy { left: bool },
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
        "Superb Lyrebird" => Copy { left: false },
        "Tūī" => Copy { left: true },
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

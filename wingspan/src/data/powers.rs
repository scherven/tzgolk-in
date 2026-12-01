//! Per-bird power encodings (RULES-CORE §5). Hand-written; no card text is
//! reproduced here (DESIGN.md §5). Each arm names the birds it covers.
//!
//! Review protocol: a line is marked `// reviewed` only after an independent
//! agent has checked that encoding against the printed power text and the
//! bird's rulings. tools/status.py counts names on encoded and reviewed lines.

use crate::data::Nest;
use crate::ids::{Food, Habitat};

/// Food masks (bit = `Food as u8`).
pub const INV: u8 = 1 << Food::Invertebrate as u8;
pub const SEED: u8 = 1 << Food::Seed as u8;
pub const FISH: u8 = 1 << Food::Fish as u8;
pub const FRUIT: u8 = 1 << Food::Fruit as u8;
pub const RODENT: u8 = 1 << Food::Rodent as u8;
pub const ANY_FOOD: u8 = INV | SEED | FISH | FRUIT | RODENT;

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

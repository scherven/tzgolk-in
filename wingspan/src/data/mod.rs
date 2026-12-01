//! Static card data. `cards.rs` is generated (tools/gen_cards.py); everything
//! else here is hand-written and cites RULES-CORE.md.

mod cards;
pub mod powers;
pub use cards::{BIRDS, BONUS_FLAG_NAMES, N_BIRDS, N_CORE_BIRDS};

use crate::ids::{CardId, Food, Habitat};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Set {
    Core,
    European,
    Oceania,
    Asia,
    Americas,
    PromoUs,
    PromoCa,
    PromoUk,
    PromoNz,
    PromoEurope,
    PromoAsia,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Nest {
    Platform,
    Bowl,
    Cavity,
    Ground,
    /// Star nest: wild for goals, bonuses and powers (RULES-CORE §5.17).
    Wild,
    NoNest,
}

impl Nest {
    /// Does a bird with this nest count as `target` (star nests match all four)?
    pub fn matches(self, target: Nest) -> bool {
        self == target || (self == Nest::Wild && target != Nest::NoNest)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum PowerColor {
    Brown,
    White,
    Pink,
    Teal,
    Yellow,
    NoPower,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Beak {
    Left,
    Right,
    Both,
    LeftLeft,
    NoBeak,
}

/// A bird's printed food cost.
///
/// `either == false`: pay every listed food (`food[f]` tokens of type f) plus
/// `wild` tokens of any type. `either == true`: pay exactly one token of any type
/// f with `food[f] > 0` (RULES-CORE §4.3). An all-zero cost is free.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Cost {
    pub food: [u8; 6],
    pub wild: u8,
    pub either: bool,
    /// Expansion "*" alternative cost exists (not used in core).
    pub alt: bool,
}

impl Cost {
    pub fn is_free(&self) -> bool {
        self.wild == 0 && self.food.iter().all(|&n| n == 0)
    }
    /// Does the printed cost contain this food icon (bonus cards: RULES-CORE §8.3)?
    pub fn shows(&self, f: Food) -> bool {
        self.food[f as usize] > 0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BirdDef {
    /// wingsearch `id`, for provenance only.
    pub ws_id: u32,
    pub name: &'static str,
    pub set: Set,
    pub points: u8,
    pub nest: Nest,
    pub egg_limit: u8,
    /// Centimetres. 0 = star (wild) wingspan (expansion flightless birds).
    pub wingspan: u16,
    /// Bit h set = can live in `Habitat` h.
    pub habitats: u8,
    pub cost: Cost,
    pub color: PowerColor,
    pub predator: bool,
    pub flocking: bool,
    pub bonus_power: bool,
    pub beak: Beak,
    pub swift_start: bool,
    pub continents: u8,
    /// Bit i set = qualifies for bonus card `BONUS_FLAG_NAMES[i]`.
    pub bonus_mask: u32,
}

impl BirdDef {
    pub fn lives_in(&self, h: Habitat) -> bool {
        self.habitats & (1 << h as u8) != 0
    }
    pub fn n_habitats(&self) -> u32 {
        self.habitats.count_ones()
    }
    pub fn has_bonus_flag(&self, flag: BonusFlag) -> bool {
        self.bonus_mask & (1 << flag as u32) != 0
    }
}

pub fn bird(id: CardId) -> &'static BirdDef {
    &BIRDS[id.0 as usize]
}

/// Bit positions of `BirdDef::bonus_mask`. Must match `BONUS_FLAG_NAMES`
/// (checked by `tests/data.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum BonusFlag {
    Anatomist,
    BackyardBirder,
    BirdBander,
    BirdCounter,
    BirdFeeder,
    Cartographer,
    DietSpecialist,
    EnclosureBuilder,
    EndangeredSpeciesProtector,
    Falconer,
    FisheryManager,
    FoodWebExpert,
    Forester,
    Historian,
    LargeBirdSpecialist,
    NestBoxBuilder,
    OmnivoreExpert,
    PasserineSpecialist,
    Photographer,
    PlatformBuilder,
    PrairieManager,
    Rodentologist,
    SmallClutchSpecialist,
    Viticulturalist,
    WetlandScientist,
    WildlifeGardener,
}

// ---------------------------------------------------------------------------
// Bonus cards (core). RULES-CORE §8.
// ---------------------------------------------------------------------------

/// How a bonus card counts qualifying birds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BonusCount {
    /// Birds on the mat with this `bonus_mask` flag (master.json column).
    Flag(BonusFlag),
    /// Birds on the mat with at least this many eggs (Breeding Manager 4, Oologist 1).
    EggsAtLeast(u8),
    /// Birds in the habitat with the fewest birds (Ecologist).
    FewestHabitat,
    /// Bird cards in hand (Visionary Leader).
    InHand,
    /// Birds with at least 1 tucked card (Citizen Scientist, RULES-EUROPEAN §EU-6.3).
    Tucked,
    /// Columns whose 3 birds show 3 different power colours (Behaviorist, §EU-6.1).
    ColourColumns,
    /// Distinct power colours in the best single habitat (Ethologist, §EU-6.5).
    ColoursInOneRow,
    /// Longest run of consecutive birds in `h` with ascending or descending
    /// wingspans; star wingspans are wild (Data Analysts, RULES-OCEANIA §OC-6.1).
    WingspanRun(Habitat),
    /// Complete sets of the 4 nest types, a star nest in one set each
    /// (Mechanical Engineer, §OC-6.2).
    NestSets,
    /// Points directly: 1 per column with 2 matching nests, 3 per column
    /// with 3 (Site Selection Expert, §OC-6.3).
    MatchingNestColumns,
    // ---- Asia (RULES-ASIA §AS-4) ----
    /// Birds holding at least as many eggs as their egg limit, limit > 0
    /// (Avian Theriogenologist).
    FullNests,
    /// Different nest types among the birds in `h`; each star nest is any
    /// type or a fifth type (Population Monitors).
    NestTypesIn(Habitat),
    /// Longest run of consecutive birds in `h` with strictly ascending or
    /// descending printed points (Rangers).
    PointsRun(Habitat),
    /// Food tokens of the types in the mask cached on your birds (Pellet
    /// Dissector: [fish] and [rodent]).
    CachedFood(u8),
    /// Food tokens in your personal supply (Winter Feeder).
    FoodInSupply,
}

/// How the count turns into points.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BonusVp {
    PerBird(u8),
    /// (min count for low tier, low points, min count for high tier, high points)
    Tiered(u8, u8, u8, u8),
    /// Three tiers: (min, points) for each, ascending (Data Analysts).
    Tiered3(u8, u8, u8, u8, u8, u8),
}

impl BonusVp {
    pub fn score(self, count: u32) -> u32 {
        match self {
            BonusVp::PerBird(v) => count * v as u32,
            BonusVp::Tiered(lo_n, lo, hi_n, hi) => {
                if count >= hi_n as u32 {
                    hi as u32
                } else if count >= lo_n as u32 {
                    lo as u32
                } else {
                    0
                }
            }
            BonusVp::Tiered3(a, va, b, vb, c, vc) => {
                if count >= c as u32 {
                    vc as u32
                } else if count >= b as u32 {
                    vb as u32
                } else if count >= a as u32 {
                    va as u32
                } else {
                    0
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BonusDef {
    pub name: &'static str,
    pub set: Set,
    pub count: BonusCount,
    pub vp: BonusVp,
    /// The VP value is provisional until the user reads the printed card
    /// (RULES-CORE Q2).
    pub vp_provisional: bool,
}

use BonusCount::*;
use BonusFlag as F;
use BonusVp::*;

/// Every bonus card, core first (ids 0..26 are the core cards forever).
/// Core: bonus.json `Set == core`, excluding fan card 1031; VP tiers from
/// bonus.json except where RULES-CORE §8.1 / Q2 flags a conflict.
/// European (RULES-EUROPEAN §EU-6): bonus.json `Set == european`, excluding
/// the two Automa-only cards; VP checked against the rulebook's card images.
/// Oceania (RULES-OCEANIA §OC-6): bonus.json `Set == oceania`; VP checked
/// against the rulebook's card images (OE p.4).
/// Asia (RULES-ASIA §AS-4): bonus.json `Set == asia` without the Automa
/// cards; the reprinted Photographer / Cartographer / Anatomist are not added
/// (the core cards stay, [DECISION] A1).
pub static BONUS_CARDS: [BonusDef; 47] = [
    BonusDef { name: "Anatomist", set: Set::Core, count: Flag(F::Anatomist), vp: Tiered(2, 3, 4, 7), vp_provisional: true },
    BonusDef { name: "Backyard Birder", set: Set::Core, count: Flag(F::BackyardBirder), vp: Tiered(5, 3, 7, 6), vp_provisional: true },
    BonusDef { name: "Bird Counter", set: Set::Core, count: Flag(F::BirdCounter), vp: PerBird(2), vp_provisional: false },
    BonusDef { name: "Bird Feeder", set: Set::Core, count: Flag(F::BirdFeeder), vp: Tiered(5, 3, 8, 7), vp_provisional: false },
    BonusDef { name: "Breeding Manager", set: Set::Core, count: EggsAtLeast(4), vp: PerBird(1), vp_provisional: false },
    BonusDef { name: "Cartographer", set: Set::Core, count: Flag(F::Cartographer), vp: Tiered(2, 3, 4, 7), vp_provisional: false },
    BonusDef { name: "Ecologist", set: Set::Core, count: FewestHabitat, vp: PerBird(2), vp_provisional: false },
    BonusDef { name: "Enclosure Builder", set: Set::Core, count: Flag(F::EnclosureBuilder), vp: Tiered(4, 4, 6, 7), vp_provisional: false },
    BonusDef { name: "Falconer", set: Set::Core, count: Flag(F::Falconer), vp: PerBird(2), vp_provisional: false },
    BonusDef { name: "Fishery Manager", set: Set::Core, count: Flag(F::FisheryManager), vp: Tiered(2, 3, 4, 8), vp_provisional: false },
    BonusDef { name: "Food Web Expert", set: Set::Core, count: Flag(F::FoodWebExpert), vp: PerBird(2), vp_provisional: false },
    BonusDef { name: "Forester", set: Set::Core, count: Flag(F::Forester), vp: Tiered(3, 4, 5, 8), vp_provisional: false },
    BonusDef { name: "Historian", set: Set::Core, count: Flag(F::Historian), vp: PerBird(2), vp_provisional: false },
    BonusDef { name: "Large Bird Specialist", set: Set::Core, count: Flag(F::LargeBirdSpecialist), vp: Tiered(4, 3, 6, 6), vp_provisional: false },
    BonusDef { name: "Nest Box Builder", set: Set::Core, count: Flag(F::NestBoxBuilder), vp: Tiered(4, 4, 6, 7), vp_provisional: false },
    BonusDef { name: "Omnivore Expert", set: Set::Core, count: Flag(F::OmnivoreExpert), vp: PerBird(2), vp_provisional: false },
    BonusDef { name: "Oologist", set: Set::Core, count: EggsAtLeast(1), vp: Tiered(7, 3, 9, 6), vp_provisional: false },
    BonusDef { name: "Passerine Specialist", set: Set::Core, count: Flag(F::PasserineSpecialist), vp: Tiered(4, 3, 6, 6), vp_provisional: false },
    BonusDef { name: "Photographer", set: Set::Core, count: Flag(F::Photographer), vp: Tiered(4, 3, 6, 6), vp_provisional: true },
    BonusDef { name: "Platform Builder", set: Set::Core, count: Flag(F::PlatformBuilder), vp: Tiered(4, 4, 6, 7), vp_provisional: false },
    BonusDef { name: "Prairie Manager", set: Set::Core, count: Flag(F::PrairieManager), vp: Tiered(2, 3, 4, 8), vp_provisional: false },
    BonusDef { name: "Rodentologist", set: Set::Core, count: Flag(F::Rodentologist), vp: PerBird(2), vp_provisional: false },
    BonusDef { name: "Visionary Leader", set: Set::Core, count: InHand, vp: Tiered(5, 4, 8, 7), vp_provisional: false },
    BonusDef { name: "Viticulturalist", set: Set::Core, count: Flag(F::Viticulturalist), vp: Tiered(2, 3, 4, 7), vp_provisional: false },
    BonusDef { name: "Wetland Scientist", set: Set::Core, count: Flag(F::WetlandScientist), vp: Tiered(3, 3, 5, 7), vp_provisional: false },
    BonusDef { name: "Wildlife Gardener", set: Set::Core, count: Flag(F::WildlifeGardener), vp: Tiered(4, 4, 6, 7), vp_provisional: false },
    // ---- European (§EU-6) ----
    BonusDef { name: "Behaviorist", set: Set::European, count: ColourColumns, vp: PerBird(3), vp_provisional: false },
    BonusDef { name: "Bird Bander", set: Set::European, count: Flag(F::BirdBander), vp: Tiered(4, 4, 6, 7), vp_provisional: false },
    BonusDef { name: "Citizen Scientist", set: Set::European, count: Tucked, vp: Tiered(4, 3, 7, 6), vp_provisional: false },
    BonusDef { name: "Diet Specialist", set: Set::European, count: Flag(F::DietSpecialist), vp: Tiered(2, 3, 4, 6), vp_provisional: false },
    BonusDef { name: "Ethologist", set: Set::European, count: ColoursInOneRow, vp: PerBird(2), vp_provisional: false },
    // ---- Oceania (§OC-6) ----
    BonusDef { name: "Forest Data Analyst", set: Set::Oceania, count: WingspanRun(Habitat::Forest), vp: Tiered3(3, 3, 4, 5, 5, 8), vp_provisional: false },
    BonusDef { name: "Grassland Data Analyst", set: Set::Oceania, count: WingspanRun(Habitat::Grassland), vp: Tiered3(3, 3, 4, 5, 5, 8), vp_provisional: false },
    BonusDef { name: "Wetland Data Analyst", set: Set::Oceania, count: WingspanRun(Habitat::Wetland), vp: Tiered3(3, 3, 4, 5, 5, 8), vp_provisional: false },
    BonusDef { name: "Mechanical Engineer", set: Set::Oceania, count: NestSets, vp: Tiered(1, 3, 2, 8), vp_provisional: false },
    BonusDef { name: "Site Selection Expert", set: Set::Oceania, count: MatchingNestColumns, vp: PerBird(1), vp_provisional: false },
    // ---- Asia (§AS-4): bonus.json `Set == asia`, excluding the two Automa cards ----
    BonusDef { name: "Avian Theriogenologist", set: Set::Asia, count: FullNests, vp: Tiered(5, 4, 7, 7), vp_provisional: false },
    BonusDef { name: "Endangered Species Protector", set: Set::Asia, count: Flag(F::EndangeredSpeciesProtector), vp: PerBird(3), vp_provisional: false },
    BonusDef { name: "Forest Population Monitor", set: Set::Asia, count: NestTypesIn(Habitat::Forest), vp: Tiered3(2, 3, 4, 5, 5, 8), vp_provisional: false },
    BonusDef { name: "Forest Ranger", set: Set::Asia, count: PointsRun(Habitat::Forest), vp: Tiered3(3, 3, 4, 5, 5, 8), vp_provisional: false },
    BonusDef { name: "Grassland Population Monitor", set: Set::Asia, count: NestTypesIn(Habitat::Grassland), vp: Tiered3(2, 3, 4, 5, 5, 8), vp_provisional: false },
    BonusDef { name: "Grassland Ranger", set: Set::Asia, count: PointsRun(Habitat::Grassland), vp: Tiered3(3, 3, 4, 5, 5, 8), vp_provisional: false },
    BonusDef { name: "Pellet Dissector", set: Set::Asia, count: CachedFood(powers::FISH | powers::RODENT), vp: Tiered(2, 3, 4, 6), vp_provisional: false },
    BonusDef { name: "Small Clutch Specialist", set: Set::Asia, count: Flag(F::SmallClutchSpecialist), vp: Tiered(5, 3, 8, 7), vp_provisional: false },
    BonusDef { name: "Wetland Population Monitor", set: Set::Asia, count: NestTypesIn(Habitat::Wetland), vp: Tiered3(2, 3, 4, 5, 5, 8), vp_provisional: false },
    BonusDef { name: "Wetland Ranger", set: Set::Asia, count: PointsRun(Habitat::Wetland), vp: Tiered3(3, 3, 4, 5, 5, 8), vp_provisional: false },
    BonusDef { name: "Winter Feeder", set: Set::Asia, count: FoodInSupply, vp: Tiered(4, 4, 7, 7), vp_provisional: false },
];

pub const N_BONUS: usize = 47;
/// The 26 core bonus cards are ids 0..26.
pub const N_CORE_BONUS: usize = 26;

// ---------------------------------------------------------------------------
// End-of-round goals. RULES-CORE §9, RULES-EUROPEAN §EU-5.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Goal {
    BirdsIn(Habitat),
    EggsIn(Habitat),
    /// Eggs on birds whose nest matches (star counts).
    EggsInNest(Nest),
    /// Birds whose nest matches and that hold >= 1 egg (star counts).
    NestBirdsWithEgg(Nest),
    /// min over habitats of eggs in that habitat (G20190122).
    EggSets,
    TotalBirds,
    // ---- European (§EU-5) ----
    /// Food tokens in the personal supply (not cached food).
    FoodInSupply,
    /// Bird cards in hand.
    CardsInHand,
    /// Birds with printed points > 4.
    BirdsWorthOver4,
    /// Birds with no eggs.
    BirdsNoEggs,
    /// Birds in the habitat with the most birds.
    BirdsInOneRow,
    /// Columns whose 3 spaces are all covered.
    FilledColumns,
    /// Birds with a brown power.
    BrownPowers,
    /// Birds with a white power or no power.
    WhiteOrNoPower,
    /// Birds with >= 1 tucked card.
    BirdsWithTucked,
    /// Sum of the printed food cost of played birds ("/" costs count 1).
    FoodCostOfPlayed,
    // ---- Oceania (RULES-OCEANIA §OC-5) ----
    /// Action cubes on "play a bird" this round.
    CubesOnPlayBird,
    /// Birds with printed points <= 3.
    BirdsWorthAtMost3,
    /// Birds whose beak points left (Common Loon counts for both).
    BeakLeft,
    /// Birds whose beak points right.
    BeakRight,
    /// Food icons of the types in the mask (bit = `Food`) in the costs of
    /// played birds; a "/" cost counts at most 1; wild and nectar never count.
    FoodInCost(u8),
    /// No goal this round: nobody scores, and every later round has one more
    /// turn (the cube is kept).
    NoGoal,
}

/// Every goal tile as (set, side A, side B), paired as in goals.json.
/// Core tiles are 0..8 forever.
pub static GOAL_TILES: [(Set, Goal, Goal); 17] = [
    (Set::Core, Goal::BirdsIn(Habitat::Forest), Goal::EggsIn(Habitat::Forest)),
    (Set::Core, Goal::BirdsIn(Habitat::Grassland), Goal::EggsIn(Habitat::Grassland)),
    (Set::Core, Goal::BirdsIn(Habitat::Wetland), Goal::EggsIn(Habitat::Wetland)),
    (Set::Core, Goal::NestBirdsWithEgg(Nest::Bowl), Goal::EggsInNest(Nest::Bowl)),
    (Set::Core, Goal::NestBirdsWithEgg(Nest::Cavity), Goal::EggsInNest(Nest::Cavity)),
    (Set::Core, Goal::NestBirdsWithEgg(Nest::Ground), Goal::EggsInNest(Nest::Ground)),
    (Set::Core, Goal::NestBirdsWithEgg(Nest::Platform), Goal::EggsInNest(Nest::Platform)),
    (Set::Core, Goal::EggSets, Goal::TotalBirds),
    (Set::European, Goal::BirdsInOneRow, Goal::FilledColumns),
    (Set::European, Goal::BirdsNoEggs, Goal::BirdsWorthOver4),
    (Set::European, Goal::BirdsWithTucked, Goal::FoodCostOfPlayed),
    (Set::European, Goal::CardsInHand, Goal::FoodInSupply),
    (Set::European, Goal::BrownPowers, Goal::WhiteOrNoPower),
    (Set::Oceania, Goal::CubesOnPlayBird, Goal::BirdsWorthAtMost3),
    (Set::Oceania, Goal::BeakLeft, Goal::BeakRight),
    (Set::Oceania, Goal::FoodInCost(powers::FRUIT | powers::SEED), Goal::FoodInCost(powers::INV)),
    (Set::Oceania, Goal::FoodInCost(powers::RODENT | powers::FISH), Goal::NoGoal),
];

/// Green (majority) goal points by round: [1st, 2nd, 3rd] (RULES-CORE §9.2).
pub const GREEN_POINTS: [[u8; 3]; 4] = [[4, 1, 0], [5, 2, 1], [6, 3, 2], [7, 4, 3]];

// ---------------------------------------------------------------------------
// Player mat (core). RULES-CORE §4.2, confirmed by the user (Q1).
// ---------------------------------------------------------------------------

/// Dice / eggs / cards gained by the action at column c (0..=5).
pub const MAT_GAIN: [[u8; 6]; 3] = [
    [1, 1, 2, 2, 3, 3], // forest: food dice
    [2, 2, 3, 3, 4, 4], // grassland: eggs
    [1, 1, 2, 2, 3, 3], // wetland: cards
];
/// Does column c offer the one-for-one bonus conversion?
pub const MAT_BONUS: [bool; 6] = [false, true, false, true, false, true];
/// Egg cost to play a bird into column c (0..5).
pub const EGG_COST: [u8; 5] = [0, 1, 1, 2, 2];

// ---------------------------------------------------------------------------
// Oceania player mat (RULES-OCEANIA §OC-3), read from the mat printed on OE p.1.
// The egg cost row is unchanged.
// ---------------------------------------------------------------------------

/// Dice / eggs / cards gained by the action at column c (0..=5), every row.
pub const OC_MAT_GAIN: [u8; 6] = [1, 2, 2, 2, 3, 4];
/// Forest: may discard 1 card from hand for 1 more die.
pub const OC_FOOD_BONUS: [bool; 6] = [true, false, true, true, true, false];
/// Grassland: how many times one may discard 1 card or 1 food for 1 more egg.
pub const OC_EGG_BONUS: [u8; 6] = [1, 0, 1, 2, 1, 0];
/// Wetland: may discard 1 egg or 1 nectar for 1 more card.
pub const OC_CARD_BONUS: [bool; 6] = [true, false, true, true, true, false];
/// Forest / wetland: may discard 1 food to reset the birdfeeder / the tray
/// before gaining (OE p.3 "New Player Mat Action: Reset").
pub const OC_RESET: [bool; 6] = [false, true, false, true, false, false];

/// Look a bird up by its printed name (test and tooling convenience).
pub fn bird_by_name(name: &str) -> Option<CardId> {
    BIRDS.iter().position(|b| b.name == name).map(|i| CardId(i as u16))
}

//! Small identifier types.

pub const MAX_PLAYERS: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Seat(pub u8);

impl Seat {
    pub fn idx(self) -> usize {
        self.0 as usize
    }
    /// The next seat clockwise among `n` players.
    pub fn next(self, n: u8) -> Seat {
        Seat((self.0 + 1) % n)
    }
}

/// Dense bird card index into `data::BIRDS`. Core birds are 0..180.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct CardId(pub u16);

/// Dense bonus card index into `data::BONUS_CARDS`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct BonusId(pub u8);

/// Food types, in the order of the generated `Cost::food` arrays.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum Food {
    Invertebrate = 0,
    Seed = 1,
    Fish = 2,
    Fruit = 3,
    Rodent = 4,
    Nectar = 5,
}

pub const N_FOOD: usize = 6;
/// The five core food types.
pub const CORE_FOODS: [Food; 5] = [Food::Invertebrate, Food::Seed, Food::Fish, Food::Fruit, Food::Rodent];
/// Every food type, nectar included (RULES-OCEANIA §OC-2).
pub const ALL_FOODS: [Food; 6] = [Food::Invertebrate, Food::Seed, Food::Fish, Food::Fruit, Food::Rodent, Food::Nectar];

impl Food {
    pub fn from_index(i: usize) -> Food {
        [Food::Invertebrate, Food::Seed, Food::Fish, Food::Fruit, Food::Rodent, Food::Nectar][i]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum Habitat {
    Forest = 0,
    Grassland = 1,
    Wetland = 2,
}

pub const HABITATS: [Habitat; 3] = [Habitat::Forest, Habitat::Grassland, Habitat::Wetland];

impl Habitat {
    pub fn from_index(i: usize) -> Habitat {
        HABITATS[i]
    }
}

/// Faces of a birdfeeder die (RULES-CORE §1.6; Oceania dice, RULES-OCEANIA
/// §OC-1.4). A dual face is its own face for "all dice show the same face"
/// (§6.3). Core dice use faces 0..6, Oceania dice `OCEANIA_DIE`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum Face {
    Invertebrate = 0,
    Seed = 1,
    Fish = 2,
    Fruit = 3,
    Rodent = 4,
    InvertebrateSeed = 5,
    /// Oceania: nectar or fruit.
    NectarFruit = 6,
    /// Oceania: nectar or seed.
    NectarSeed = 7,
}

pub const N_FACES: usize = 8;
pub const FACES: [Face; N_FACES] = [
    Face::Invertebrate,
    Face::Seed,
    Face::Fish,
    Face::Fruit,
    Face::Rodent,
    Face::InvertebrateSeed,
    Face::NectarFruit,
    Face::NectarSeed,
];
/// The six faces of a core die (RULES-CORE §1.6).
pub const CORE_DIE: [Face; 6] =
    [Face::Invertebrate, Face::Seed, Face::Fish, Face::Fruit, Face::Rodent, Face::InvertebrateSeed];
/// The six faces of an Oceania die (RULES-OCEANIA §OC-1.4).
pub const OCEANIA_DIE: [Face; 6] =
    [Face::Invertebrate, Face::Fish, Face::Rodent, Face::InvertebrateSeed, Face::NectarFruit, Face::NectarSeed];

impl Face {
    pub fn from_index(i: usize) -> Face {
        FACES[i]
    }
    /// The food(s) a die showing this face can give: (first, second).
    pub fn foods(self) -> (Food, Option<Food>) {
        match self {
            Face::InvertebrateSeed => (Food::Invertebrate, Some(Food::Seed)),
            Face::NectarFruit => (Food::Nectar, Some(Food::Fruit)),
            Face::NectarSeed => (Food::Nectar, Some(Food::Seed)),
            f => (Food::from_index(f as usize), None),
        }
    }
    /// Can a die showing this face give food `f`?
    pub fn gives(self, f: Food) -> bool {
        let (a, b) = self.foods();
        a == f || b == Some(f)
    }
}

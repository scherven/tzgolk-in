//! Static game data: board, industry tiles, cards, merchants, tracks.
//!
//! Provenance (see RULES.md §Data): tile stats and the link list follow the
//! Tabletop Simulator mod `ikegami/tts_brass` (lib/App/Birmingham.ttslua);
//! build spaces, card counts and merchant tiles were cross-checked against
//! `AndreSteenbergen/brass-birmingham` and `npow/brass-birmingham`. Where those
//! disagreed (merchant tile mix) the TTS mod's merchant decks were used. Deck
//! sizes are checked against the rulebook's round counts in `tests/data.rs`.

// ---------------------------------------------------------------- industries

pub const N_IND: usize = 6;
pub const COTTON: u8 = 0;
pub const COAL: u8 = 1;
pub const IRON: u8 = 2;
pub const MANU: u8 = 3;
pub const POTTERY: u8 = 4;
pub const BREWERY: u8 = 5;

pub const IND_NAME: [&str; N_IND] = ["Cotton Mill", "Coal Mine", "Iron Works", "Manufacturer", "Pottery", "Brewery"];
pub const IND_SHORT: [&str; N_IND] = ["cotton", "coal", "iron", "manu", "pottery", "brewery"];

/// One Industry tile as printed (one entry per physical tile on the mat).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub level: u8,
    /// £ cost printed beside the mat slot.
    pub cost: u8,
    pub coal: u8,
    pub iron: u8,
    /// Beer to sell (Cotton/Manufacturer/Pottery only).
    pub beer: u8,
    /// VPs on the flipped side.
    pub vp: u8,
    /// Income-track *spaces* gained when the tile flips.
    pub income: u8,
    /// Link-VP icons on the flipped side.
    pub link: u8,
    /// May be built in the Canal / Rail era.
    pub canal: bool,
    pub rail: bool,
    /// May be removed by Develop (false = Pottery lightbulb).
    pub dev: bool,
    /// Coal/iron cubes placed when built (Breweries: see `brewery_beer`).
    pub cubes: u8,
}

macro_rules! t {
    ($lvl:expr, $cost:expr, $coal:expr, $iron:expr, $beer:expr, $vp:expr, $inc:expr, $link:expr, $canal:expr, $rail:expr, $dev:expr, $cubes:expr) => {
        Tile { level: $lvl, cost: $cost, coal: $coal, iron: $iron, beer: $beer, vp: $vp, income: $inc, link: $link, canal: $canal, rail: $rail, dev: $dev, cubes: $cubes }
    };
}
const C: bool = true;
const X: bool = false;

//                       lvl cost coal iron beer vp inc link canal rail dev cubes
const COTTON_TILES: [Tile; 11] = [
    t!(1, 12, 0, 0, 1, 5, 5, 1, C, X, C, 0),
    t!(1, 12, 0, 0, 1, 5, 5, 1, C, X, C, 0),
    t!(1, 12, 0, 0, 1, 5, 5, 1, C, X, C, 0),
    t!(2, 14, 1, 0, 1, 5, 4, 2, C, C, C, 0),
    t!(2, 14, 1, 0, 1, 5, 4, 2, C, C, C, 0),
    t!(3, 16, 1, 1, 1, 9, 3, 1, C, C, C, 0),
    t!(3, 16, 1, 1, 1, 9, 3, 1, C, C, C, 0),
    t!(3, 16, 1, 1, 1, 9, 3, 1, C, C, C, 0),
    t!(4, 18, 1, 1, 1, 12, 2, 1, C, C, C, 0),
    t!(4, 18, 1, 1, 1, 12, 2, 1, C, C, C, 0),
    t!(4, 18, 1, 1, 1, 12, 2, 1, C, C, C, 0),
];
const COAL_TILES: [Tile; 7] = [
    t!(1, 5, 0, 0, 0, 1, 4, 2, C, X, C, 2),
    t!(2, 7, 0, 0, 0, 2, 7, 1, C, C, C, 3),
    t!(2, 7, 0, 0, 0, 2, 7, 1, C, C, C, 3),
    t!(3, 8, 0, 1, 0, 3, 6, 1, C, C, C, 4),
    t!(3, 8, 0, 1, 0, 3, 6, 1, C, C, C, 4),
    t!(4, 10, 0, 1, 0, 4, 5, 1, C, C, C, 5),
    t!(4, 10, 0, 1, 0, 4, 5, 1, C, C, C, 5),
];
const IRON_TILES: [Tile; 4] = [
    t!(1, 5, 1, 0, 0, 3, 3, 1, C, X, C, 4),
    t!(2, 7, 1, 0, 0, 5, 3, 1, C, C, C, 4),
    t!(3, 9, 1, 0, 0, 7, 2, 1, C, C, C, 5),
    t!(4, 12, 1, 0, 0, 9, 1, 1, C, C, C, 6),
];
const MANU_TILES: [Tile; 11] = [
    t!(1, 8, 1, 0, 1, 3, 5, 2, C, X, C, 0),
    t!(2, 10, 0, 1, 1, 5, 1, 1, C, C, C, 0),
    t!(2, 10, 0, 1, 1, 5, 1, 1, C, C, C, 0),
    t!(3, 12, 2, 0, 0, 4, 4, 0, C, C, C, 0),
    t!(4, 8, 0, 1, 1, 3, 6, 1, C, C, C, 0),
    t!(5, 16, 1, 0, 2, 8, 2, 2, C, C, C, 0),
    t!(5, 16, 1, 0, 2, 8, 2, 2, C, C, C, 0),
    t!(6, 20, 0, 0, 1, 7, 6, 1, C, C, C, 0),
    t!(7, 16, 1, 1, 0, 9, 4, 0, C, C, C, 0),
    t!(8, 20, 0, 2, 1, 11, 1, 1, C, C, C, 0),
    t!(8, 20, 0, 2, 1, 11, 1, 1, C, C, C, 0),
];
const POTTERY_TILES: [Tile; 5] = [
    t!(1, 17, 0, 1, 1, 10, 5, 1, C, C, X, 0),
    t!(2, 0, 1, 0, 1, 1, 1, 1, C, C, C, 0),
    t!(3, 22, 2, 0, 2, 11, 5, 1, C, C, X, 0),
    t!(4, 0, 1, 0, 1, 1, 1, 1, C, C, C, 0),
    t!(5, 24, 2, 0, 2, 20, 5, 1, X, C, C, 0),
];
const BREWERY_TILES: [Tile; 7] = [
    t!(1, 5, 0, 1, 0, 4, 4, 2, C, X, C, 0),
    t!(1, 5, 0, 1, 0, 4, 4, 2, C, X, C, 0),
    t!(2, 7, 0, 1, 0, 5, 5, 2, C, C, C, 0),
    t!(2, 7, 0, 1, 0, 5, 5, 2, C, C, C, 0),
    t!(3, 9, 0, 1, 0, 7, 5, 2, C, C, C, 0),
    t!(3, 9, 0, 1, 0, 7, 5, 2, C, C, C, 0),
    t!(4, 9, 0, 1, 0, 10, 5, 2, X, C, C, 0),
];

/// Each industry's Player Mat stack, lowest level first.
pub const MAT: [&[Tile]; N_IND] = [&COTTON_TILES, &COAL_TILES, &IRON_TILES, &MANU_TILES, &POTTERY_TILES, &BREWERY_TILES];

pub fn tile(ind: u8, tix: u8) -> &'static Tile {
    &MAT[ind as usize][tix as usize]
}

/// Beer barrels placed on a newly built Brewery (Build Action 4).
pub fn brewery_beer(era: u8) -> u8 {
    if era == 0 { 1 } else { 2 }
}

pub fn is_resource(ind: u8) -> bool {
    ind == COAL || ind == IRON || ind == BREWERY
}
pub fn is_sellable(ind: u8) -> bool {
    ind == COTTON || ind == MANU || ind == POTTERY
}

// ----------------------------------------------------------------- locations

pub const N_TOWN: usize = 20;
pub const FARM_N: u8 = 20; // farm brewery beside Cannock
pub const FARM_S: u8 = 21; // farm brewery on the Kidderminster–Worcester line
pub const FIRST_MERCHANT: u8 = 22;
pub const SHREWSBURY: u8 = 22;
pub const GLOUCESTER: u8 = 23;
pub const OXFORD: u8 = 24;
pub const WARRINGTON: u8 = 25;
pub const NOTTINGHAM: u8 = 26;
pub const N_LOC: usize = 27;

pub const LOC_NAME: [&str; N_LOC] = [
    "Belper", "Derby", "Leek", "Stoke-on-Trent", "Stone", "Uttoxeter", "Stafford", "Burton-on-Trent", "Cannock",
    "Tamworth", "Walsall", "Wolverhampton", "Coalbrookdale", "Dudley", "Kidderminster", "Worcester", "Birmingham",
    "Coventry", "Nuneaton", "Redditch", "Farm Brewery (Cannock)", "Farm Brewery (Kidderminster)", "Shrewsbury",
    "Gloucester", "Oxford", "Warrington", "Nottingham",
];

pub fn is_merchant(loc: u8) -> bool {
    loc >= FIRST_MERCHANT
}

const CT: u8 = 1 << COTTON;
const CO: u8 = 1 << COAL;
const IR: u8 = 1 << IRON;
const MA: u8 = 1 << MANU;
const PO: u8 = 1 << POTTERY;
const BR: u8 = 1 << BREWERY;

/// Build spaces: (location, industry icon mask). Grouped by location.
pub const SLOTS: [(u8, u8); 49] = [
    (0, CT | MA), (0, CO), (0, PO),                 // Belper
    (1, CT | BR), (1, CT | MA), (1, IR),            // Derby
    (2, CT | MA), (2, CT | CO),                     // Leek
    (3, CT | MA), (3, PO | IR), (3, MA),            // Stoke-on-Trent
    (4, CT | BR), (4, MA | CO),                     // Stone
    (5, MA | BR), (5, CT | BR),                     // Uttoxeter
    (6, MA | BR), (6, PO),                          // Stafford
    (7, MA | CO), (7, BR),                          // Burton-on-Trent
    (8, MA | CO), (8, CO),                          // Cannock
    (9, CT | CO), (9, CT | CO),                     // Tamworth
    (10, IR | MA), (10, MA | BR),                   // Walsall
    (11, MA), (11, MA | CO),                        // Wolverhampton
    (12, IR | BR), (12, IR), (12, CO),              // Coalbrookdale
    (13, CO), (13, IR),                             // Dudley
    (14, CT | CO), (14, CT),                        // Kidderminster
    (15, CT), (15, CT),                             // Worcester
    (16, CT | MA), (16, MA), (16, IR), (16, MA),    // Birmingham
    (17, PO), (17, MA | CO), (17, IR | MA),         // Coventry
    (18, MA | BR), (18, CT | CO),                   // Nuneaton
    (19, MA | CO), (19, IR),                        // Redditch
    (FARM_N, BR),                                   // farm breweries
    (FARM_S, BR),
];
pub const N_SLOT: usize = SLOTS.len();

pub fn slot_loc(slot: u8) -> u8 {
    SLOTS[slot as usize].0
}
pub fn slot_mask(slot: u8) -> u8 {
    SLOTS[slot as usize].1
}

// --------------------------------------------------------------------- links

#[derive(Clone, Copy, Debug)]
pub struct Line {
    /// Locations the line touches (2, or 3 for the Kidderminster–farm–Worcester line).
    pub locs: [u8; 3],
    pub n: u8,
    pub canal: bool,
    pub rail: bool,
}
const fn l2(a: u8, b: u8, canal: bool, rail: bool) -> Line {
    Line { locs: [a, b, 255], n: 2, canal, rail }
}

pub const LINES: [Line; 39] = [
    l2(0, 1, C, C),      // Belper - Derby
    l2(0, 2, X, C),      // Belper - Leek
    l2(16, 17, C, C),    // Birmingham - Coventry
    l2(16, 13, C, C),    // Birmingham - Dudley
    l2(16, 18, X, C),    // Birmingham - Nuneaton
    l2(16, OXFORD, C, C),
    l2(16, 19, X, C),    // Birmingham - Redditch
    l2(16, 9, C, C),     // Birmingham - Tamworth
    l2(16, 10, C, C),    // Birmingham - Walsall
    l2(16, 15, C, C),    // Birmingham - Worcester
    l2(7, 8, X, C),      // Burton - Cannock
    l2(7, 1, C, C),      // Burton - Derby
    l2(7, 4, C, C),      // Burton - Stone
    l2(7, 9, C, C),      // Burton - Tamworth
    l2(7, 10, C, X),     // Burton - Walsall (canal only)
    l2(8, 6, C, C),      // Cannock - Stafford
    l2(8, FARM_N, C, C), // Cannock - farm brewery
    l2(8, 10, C, C),     // Cannock - Walsall
    l2(8, 11, C, C),     // Cannock - Wolverhampton
    l2(12, 14, C, C),    // Coalbrookdale - Kidderminster
    l2(12, SHREWSBURY, C, C),
    l2(12, 11, C, C),    // Coalbrookdale - Wolverhampton
    l2(17, 18, X, C),    // Coventry - Nuneaton
    l2(1, NOTTINGHAM, C, C),
    l2(1, 5, X, C),      // Derby - Uttoxeter
    l2(13, 14, C, C),    // Dudley - Kidderminster
    l2(13, 11, C, C),    // Dudley - Wolverhampton
    l2(GLOUCESTER, 19, C, C),
    l2(GLOUCESTER, 15, C, C),
    Line { locs: [14, FARM_S, 15], n: 3, canal: C, rail: C }, // Kidderminster - farm - Worcester
    l2(2, 3, C, C),      // Leek - Stoke
    l2(18, 9, C, C),     // Nuneaton - Tamworth
    l2(19, OXFORD, C, C),
    l2(6, 4, C, C),      // Stafford - Stone
    l2(3, 4, C, C),      // Stoke - Stone
    l2(3, WARRINGTON, C, C),
    l2(4, 5, X, C),      // Stone - Uttoxeter
    l2(9, 10, X, C),     // Tamworth - Walsall
    l2(10, 11, C, C),    // Walsall - Wolverhampton
];
pub const N_LINK: usize = LINES.len();

pub fn line_locs(l: u8) -> &'static [u8] {
    let line = &LINES[l as usize];
    &line.locs[..line.n as usize]
}

// ----------------------------------------------------------------- merchants

/// Merchant tile kinds. 0 = no tile (space not used at this player count).
pub const M_NONE: u8 = 0;
pub const M_BLANK: u8 = 1;
pub const M_COTTON: u8 = 2;
pub const M_MANU: u8 = 3;
pub const M_POTTERY: u8 = 4;
pub const M_ALL: u8 = 5;
pub const N_MKIND: usize = 6;
pub const MKIND_NAME: [&str; N_MKIND] = ["-", "blank", "buys cotton", "buys goods", "buys pottery", "buys all"];

pub fn merchant_buys(kind: u8, ind: u8) -> bool {
    match kind {
        M_COTTON => ind == COTTON,
        M_MANU => ind == MANU,
        M_POTTERY => ind == POTTERY,
        M_ALL => is_sellable(ind),
        _ => false,
    }
}

/// Merchant spaces: (location, minimum player count).
pub const MSPACES: [(u8, u8); 9] = [
    (SHREWSBURY, 2),
    (GLOUCESTER, 2), (GLOUCESTER, 2),
    (OXFORD, 2), (OXFORD, 2),
    (WARRINGTON, 3), (WARRINGTON, 3),
    (NOTTINGHAM, 4), (NOTTINGHAM, 4),
];
pub const N_MSPACE: usize = MSPACES.len();

/// Merchant tiles in play, by player count (index n-2), counts per kind.
/// From the TTS mod's three merchant decks: 2p = cotton, goods, all, 2 blank;
/// 3p adds blank + pottery; 4p adds cotton + goods.
pub const MERCHANT_TILES: [[u8; N_MKIND]; 3] = [
    [0, 2, 1, 1, 0, 1],
    [0, 3, 1, 1, 1, 1],
    [0, 3, 2, 2, 1, 1],
];

/// Link-VP icons printed beside each merchant location.
pub const MERCHANT_LINK_VP: u8 = 2;

/// Merchant Beer Bonus (Sell Action 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bonus {
    Develop,
    Income(u8),
    Vp(u8),
    Money(u8),
}
pub fn merchant_bonus(loc: u8) -> Bonus {
    match loc {
        SHREWSBURY => Bonus::Vp(4),
        GLOUCESTER => Bonus::Develop,
        OXFORD => Bonus::Income(2),
        WARRINGTON => Bonus::Money(5),
        NOTTINGHAM => Bonus::Vp(3),
        _ => unreachable!("not a merchant location"),
    }
}

// --------------------------------------------------------------------- cards

/// Card kinds: 0..20 are Location cards for the 20 towns (same index as the
/// location); then the Industry cards and the two Wild cards.
pub const CARD_IRON: u8 = 20;
pub const CARD_COAL: u8 = 21;
pub const CARD_POTTERY: u8 = 22;
pub const CARD_BREWERY: u8 = 23;
pub const CARD_COTTON_MANU: u8 = 24;
pub const WILD_LOC: u8 = 25;
pub const WILD_IND: u8 = 26;
pub const N_CARD: usize = 27;

pub fn card_name(c: u8) -> String {
    match c {
        0..=19 => LOC_NAME[c as usize].to_string(),
        CARD_IRON => "Iron Works card".into(),
        CARD_COAL => "Coal Mine card".into(),
        CARD_POTTERY => "Pottery card".into(),
        CARD_BREWERY => "Brewery card".into(),
        CARD_COTTON_MANU => "Cotton/Manufacturer card".into(),
        WILD_LOC => "Wild Location".into(),
        WILD_IND => "Wild Industry".into(),
        _ => "?".into(),
    }
}

/// Industries an Industry card builds (bit mask); 0 for non-industry cards.
pub fn card_industries(c: u8) -> u8 {
    match c {
        CARD_IRON => IR,
        CARD_COAL => CO,
        CARD_POTTERY => PO,
        CARD_BREWERY => BR,
        CARD_COTTON_MANU => CT | MA,
        WILD_IND => CT | CO | IR | MA | PO | BR,
        _ => 0,
    }
}

pub fn is_wild(c: u8) -> bool {
    c == WILD_LOC || c == WILD_IND
}

/// Draw Deck composition by player count (index n-2). Cards marked for more
/// players than are playing are removed (Board Setup 2): 40 / 54 / 64 cards.
pub const DECK: [[u8; N_CARD]; 3] = [
    //Bel Der Lee Sto Stn Utt Staf Bur Can Tam Wal Wol Cbd Dud Kid Wor Bir Cov Nun Red | Iron Coal Pot Brew C/M | WL WI
    [0, 0, 0, 0, 0, 0, 2, 2, 2, 1, 1, 2, 3, 2, 2, 2, 3, 3, 1, 1, 4, 2, 2, 5, 0, 0, 0],
    [0, 0, 2, 3, 2, 1, 2, 2, 2, 1, 1, 2, 3, 2, 2, 2, 3, 3, 1, 1, 4, 2, 2, 5, 6, 0, 0],
    [2, 3, 2, 3, 2, 2, 2, 2, 2, 1, 1, 2, 3, 2, 2, 2, 3, 3, 1, 1, 4, 3, 3, 5, 8, 0, 0],
];

pub const HAND_SIZE: u8 = 8;

// ------------------------------------------------------------- markets/money

pub const COAL_CAP: u8 = 14;
pub const IRON_CAP: u8 = 10;
pub const COAL_START: u8 = 13;
pub const IRON_START: u8 = 8;
pub const COAL_EMPTY_PRICE: i32 = 8;
pub const IRON_EMPTY_PRICE: i32 = 6;

/// Price of the cheapest cube when the market holds `count` cubes (spaces are
/// two per price, £1 upward; cubes sit on the most expensive spaces).
pub fn market_buy_price(count: u8, cap: u8, empty: i32) -> i32 {
    if count == 0 {
        empty
    } else {
        ((cap - count) / 2) as i32 + 1
    }
}

/// Money received for moving one cube into a market holding `count` cubes
/// (fills the most expensive empty space).
pub fn market_sell_price(count: u8, cap: u8) -> i32 {
    debug_assert!(count < cap);
    ((cap - count - 1) / 2) as i32 + 1
}

pub const START_MONEY: i32 = 17;
pub const START_INCOME_SPACE: u8 = 10;
pub const MAX_INCOME_SPACE: u8 = 99;
pub const LOAN: i32 = 30;

/// Income level printed beside a Progress Track space.
pub fn income_level(space: u8) -> i32 {
    let s = space as i32;
    if s <= 10 {
        s - 10
    } else if s <= 30 {
        (s - 10 + 1) / 2
    } else if s <= 60 {
        10 + (s - 30 + 2) / 3
    } else if s <= 96 {
        20 + (s - 60 + 3) / 4
    } else {
        30
    }
}

/// Highest Progress Track space within an income level (Loan Action).
pub fn top_space(level: i32) -> u8 {
    let s = if level <= 0 {
        level + 10
    } else if level <= 10 {
        10 + 2 * level
    } else if level <= 20 {
        30 + 3 * (level - 10)
    } else if level <= 29 {
        60 + 4 * (level - 20)
    } else {
        99
    };
    s as u8
}

/// Link tiles per player (p.1 Components).
pub const LINK_TILES: usize = 14;
pub const CANAL_LINK_COST: i32 = 3;
pub const RAIL_LINK_COST: i32 = 5;
/// Second rail Link in one Network action: £15 total for both.
pub const RAIL_SECOND_COST: i32 = 10;

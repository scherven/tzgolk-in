//! Card data checks (RULES-CORE §1, §8).
use wingspan::data::*;
use wingspan::engine;
use wingspan::frame::Outcome;
use wingspan::ids::*;
use wingspan::state::GameState;
use wingspan::Config;

fn core() -> impl Iterator<Item = &'static BirdDef> {
    BIRDS.iter().filter(|b| b.set == Set::Core)
}

/// §1.1 the deck is the 180 core birds (170 + 10 Swift-Start), ids 0..180.
#[test]
fn core_deck() {
    assert_eq!(core().count(), 180);
    assert_eq!(core().filter(|b| b.swift_start).count(), 10);
    assert!(BIRDS[..180].iter().all(|b| b.set == Set::Core));
    assert_eq!(GameState::all_birds_in_game(&Config::core(4)).len(), 180);
    // §5.1 colour counts.
    let n = |c: PowerColor| core().filter(|b| b.color == c).count();
    assert_eq!((n(PowerColor::Brown), n(PowerColor::White), n(PowerColor::Pink), n(PowerColor::NoPower)), (125, 37, 12, 6));
}

/// §1.4 26 core bonus cards, no fan card.
#[test]
fn core_bonus_deck() {
    assert_eq!(BONUS_CARDS.iter().filter(|b| b.set == Set::Core).count(), 26);
    assert!(BONUS_CARDS[..26].iter().all(|b| b.set == Set::Core), "core bonus ids are 0..26");
    assert!(BONUS_CARDS.iter().all(|b| !b.name.contains("Fan")));
    let provisional: Vec<&str> = BONUS_CARDS.iter().filter(|b| b.vp_provisional).map(|b| b.name).collect();
    assert_eq!(provisional, ["Anatomist", "Backyard Birder", "Photographer"], "Q2 still open for exactly these");
}

/// The bonus flag bit order matches the generated column names.
#[test]
fn bonus_flag_order() {
    let flags = [
        BonusFlag::Anatomist, BonusFlag::BackyardBirder, BonusFlag::BirdBander, BonusFlag::BirdCounter,
        BonusFlag::BirdFeeder, BonusFlag::Cartographer, BonusFlag::DietSpecialist, BonusFlag::EnclosureBuilder,
        BonusFlag::EndangeredSpeciesProtector, BonusFlag::Falconer, BonusFlag::FisheryManager,
        BonusFlag::FoodWebExpert, BonusFlag::Forester, BonusFlag::Historian, BonusFlag::LargeBirdSpecialist,
        BonusFlag::NestBoxBuilder, BonusFlag::OmnivoreExpert, BonusFlag::PasserineSpecialist,
        BonusFlag::Photographer, BonusFlag::PlatformBuilder, BonusFlag::PrairieManager, BonusFlag::Rodentologist,
        BonusFlag::SmallClutchSpecialist, BonusFlag::Viticulturalist, BonusFlag::WetlandScientist,
        BonusFlag::WildlifeGardener,
    ];
    for (i, f) in flags.iter().enumerate() {
        assert_eq!(*f as usize, i);
        let name = format!("{f:?}");
        assert_eq!(BONUS_FLAG_NAMES[i].replace(' ', ""), name);
    }
}

/// §8.2 / §8.3 every rule-derivable bonus card's flag agrees with the
/// appendix's definition, for every core bird.
#[test]
fn bonus_flags_match_appendix_rules() {
    use BonusFlag::*;
    for b in core() {
        let f = |fl| b.has_bonus_flag(fl);
        let only = |h: Habitat| b.habitats == 1 << h as u8;
        let shows = |fd: Food| b.cost.food[fd as usize] > 0;
        let checks: [(BonusFlag, bool); 15] = [
            (LargeBirdSpecialist, b.wingspan > 65),
            (PasserineSpecialist, b.wingspan <= 30),
            (BackyardBirder, b.points < 4),
            (Forester, only(Habitat::Forest)),
            (PrairieManager, only(Habitat::Grassland)),
            (WetlandScientist, only(Habitat::Wetland)),
            (PlatformBuilder, b.nest.matches(Nest::Platform)),
            (WildlifeGardener, b.nest.matches(Nest::Bowl)),
            (NestBoxBuilder, b.nest.matches(Nest::Cavity)),
            (EnclosureBuilder, b.nest.matches(Nest::Ground)),
            (BirdFeeder, shows(Food::Seed)),
            (FisheryManager, shows(Food::Fish)),
            (Rodentologist, shows(Food::Rodent)),
            (Viticulturalist, shows(Food::Fruit)),
            (Falconer, b.predator),
        ];
        for (fl, want) in checks {
            assert_eq!(f(fl), want, "{} {fl:?}", b.name);
        }
        assert_eq!(f(BirdCounter), b.flocking, "{}", b.name);
        assert_eq!(f(OmnivoreExpert), b.cost.wild > 0, "{}: only the wild icon counts", b.name);
        let inv_only = b.cost.food[Food::Invertebrate as usize] > 0
            && b.cost.wild == 0
            && (0..6).all(|i| i == Food::Invertebrate as usize || b.cost.food[i] == 0);
        assert_eq!(f(FoodWebExpert), inv_only, "{}", b.name);
        // Historian: named after a person ('s).
        assert_eq!(f(Historian), b.name.contains("'s"), "{}", b.name);
    }
}

/// §1.6 / §6.5 five fair six-faced dice: 252 face multisets, probabilities sum to 1.
#[test]
fn dice_distribution() {
    for n in 1..=5u8 {
        let d = engine::dice_distribution(n);
        let total: f64 = d.iter().map(|(_, p)| p).sum();
        assert!((total - 1.0).abs() < 1e-12);
        let comb = |a: u64, b: u64| (1..=b).fold(1u64, |acc, i| acc * (a - b + i) / i);
        assert_eq!(d.len() as u64, comb(n as u64 + 5, 5));
        for (o, _) in d {
            let Outcome::Dice(c) = o else { panic!() };
            assert_eq!(c.iter().sum::<u8>(), n);
        }
    }
    assert_eq!(CORE_DIE.len(), 6);
}

/// RULES-OCEANIA §OC-1.9 / §OC-1.6: the rule-derivable bonus flags agree with
/// the card data for every Oceania bird; a star (flightless) wingspan counts
/// both as large and as passerine.
#[test]
fn oceania_bonus_flags() {
    use BonusFlag::*;
    let oc: Vec<&BirdDef> = BIRDS.iter().filter(|b| b.set == Set::Oceania).collect();
    assert_eq!(oc.len(), 95);
    for b in oc {
        let f = |fl| b.has_bonus_flag(fl);
        let only = |h: Habitat| b.habitats == 1 << h as u8;
        let shows = |fd: Food| b.cost.food[fd as usize] > 0;
        let wild_ws = b.wingspan == 0;
        let checks: [(BonusFlag, bool); 15] = [
            (LargeBirdSpecialist, wild_ws || b.wingspan > 65),
            (PasserineSpecialist, wild_ws || b.wingspan <= 30),
            (BackyardBirder, b.points < 4),
            (Forester, only(Habitat::Forest)),
            (PrairieManager, only(Habitat::Grassland)),
            (WetlandScientist, only(Habitat::Wetland)),
            (PlatformBuilder, b.nest.matches(Nest::Platform)),
            (WildlifeGardener, b.nest.matches(Nest::Bowl)),
            (NestBoxBuilder, b.nest.matches(Nest::Cavity)),
            (EnclosureBuilder, b.nest.matches(Nest::Ground)),
            (BirdFeeder, shows(Food::Seed)),
            (FisheryManager, shows(Food::Fish)),
            (Rodentologist, shows(Food::Rodent)),
            (Viticulturalist, shows(Food::Fruit)),
            (Falconer, b.predator),
        ];
        for (fl, want) in checks {
            assert_eq!(f(fl), want, "{} {fl:?}", b.name);
        }
        assert_eq!(f(BirdCounter), b.flocking, "{}", b.name);
        assert_eq!(f(OmnivoreExpert), b.cost.wild > 0, "{}: only the wild icon counts", b.name);
    }
}

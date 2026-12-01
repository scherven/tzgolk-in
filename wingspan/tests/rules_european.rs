//! Rule-by-rule tests for the European expansion. Each test cites the
//! RULES-EUROPEAN.md rule it checks as §EU-x.y; tools/status.py counts those
//! citations for the coverage bar.

mod common;
use common::*;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::data::{bird, BonusFlag, Goal, PowerColor, Set, BIRDS, BONUS_CARDS, EGG_COST, MAT_GAIN};
use wingspan::determinize::{determinize, view};
use wingspan::engine::{self, Node};
use wingspan::frame::{DrawTo, Frame, Outcome, Step};
use wingspan::ids::*;
use wingspan::power::PFrame;
use wingspan::score;
use wingspan::state::*;
use wingspan::{invariants, Config};

fn eu(seed: u64) -> GameState {
    to_first_turn_eu(3, seed)
}

fn round_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.first = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
}

fn bonus_id(name: &str) -> BonusId {
    BonusId(BONUS_CARDS.iter().position(|b| b.name == name).unwrap() as u8)
}

fn chance(s: &mut GameState) {
    let o = engine::sample_chance(s, &mut SmallRng::seed_from_u64(5));
    engine::apply_chance(s, o);
}

/// §EU-1.1 the expansion is an option: core games hold only core birds,
/// bonus cards and goal tiles; European games add 81 birds, 5 bonus cards
/// and 5 goal tiles. §EU-1.3 setup draws goal tiles from all 13.
#[test]
fn eu_set_is_an_option() {
    let core = Config::core(3);
    let eu_cfg = Config::with_sets(3, &[Set::European]);
    assert_eq!(GameState::all_birds_in_game(&core).len(), 180);
    assert_eq!(GameState::all_birds_in_game(&eu_cfg).len(), 261);
    assert_eq!(BIRDS.iter().filter(|b| b.set == Set::European).count(), 81);

    let mut c = core;
    c.auto_forced = false;
    let s = engine::new_game(c);
    assert_eq!(engine::chance_outcomes(&s).len(), 16, "core: 8 tiles x 2 sides");
    assert_eq!(s.bonus_deck.len(), 26);
    let mut e = eu_cfg;
    e.auto_forced = false;
    let s = engine::new_game(e);
    assert_eq!(engine::chance_outcomes(&s).len(), 26, "european: 13 tiles x 2 sides");
    assert_eq!(s.bonus_deck.len(), 31);
}

/// §EU-1.2 the 5 European bonus cards, without the Automa-only ones.
#[test]
fn eu_bonus_cards() {
    let eu: Vec<&str> = BONUS_CARDS.iter().filter(|b| b.set == Set::European).map(|b| b.name).collect();
    assert_eq!(eu, ["Behaviorist", "Bird Bander", "Citizen Scientist", "Diet Specialist", "Ethologist"]);
}

/// §EU-1.4 blue side: 1 point per item, max 5, for the new goals too.
#[test]
fn eu_blue_side() {
    let mut s = eu(1);
    s.cfg.goal_side = GoalSide::Blue;
    s.goals[0] = Goal::FoodInSupply;
    s.players[0].food = [3, 3, 0, 0, 0, 0];
    s.players[1].food = [1, 0, 0, 0, 0, 0];
    s.players[2].food = [0; N_FOOD];
    let pts = score::goal_points(&s, 0);
    assert_eq!(&pts[..3], &[5, 1, 0]);
}

/// §EU-1.5 name keywords added to Cartographer / Anatomist / Photographer;
/// honey no longer counts; Black Redstart is not an Anatomist bird.
#[test]
fn eu_bonus_keywords() {
    for b in BIRDS.iter().filter(|b| b.set == Set::European) {
        let n = b.name.to_lowercase();
        if ["eurasian", "european", "corsican", "moor"].iter().any(|k| n.contains(k)) {
            assert!(b.has_bonus_flag(BonusFlag::Cartographer), "{}", b.name);
        }
        if ["back", "leg", "toe"].iter().any(|k| n.contains(k)) {
            assert!(b.has_bonus_flag(BonusFlag::Anatomist), "{}", b.name);
        }
        if ["coal", "grey"].iter().any(|k| n.contains(k)) {
            assert!(b.has_bonus_flag(BonusFlag::Photographer), "{}", b.name);
        }
    }
    assert!(!bird(card("European Honey Buzzard")).has_bonus_flag(BonusFlag::Photographer));
    assert!(!bird(card("Black Redstart")).has_bonus_flag(BonusFlag::Anatomist));
}

/// §EU-1.6 colour counts; §EU-6.2 / §EU-6.4 the Bird Bander and Diet
/// Specialist columns agree with their definitions for every bird.
#[test]
fn eu_card_data() {
    let eu = || BIRDS.iter().filter(|b| b.set == Set::European);
    let n = |c: PowerColor| eu().filter(|b| b.color == c).count();
    assert_eq!((n(PowerColor::Brown), n(PowerColor::White), n(PowerColor::Pink), n(PowerColor::Teal)), (38, 18, 5, 20));
    for b in BIRDS.iter() {
        assert_eq!(b.has_bonus_flag(BonusFlag::BirdBander), b.n_habitats() > 1, "{}", b.name);
        assert_eq!(b.has_bonus_flag(BonusFlag::DietSpecialist), score::food_cost_count(&b.cost) == 3, "{}", b.name);
    }
}

/// §EU-2.1 round end: teal powers first (in player order from the round's
/// first player), then the goal, then cubes are removed; teal powers trigger
/// no pinks.
#[test]
fn eu_round_end_order() {
    let mut s = eu(2);
    s.goals[0] = Goal::BirdsNoEggs;
    // Player 1 lays eggs with Lesser Whitethroat before the goal is scored.
    put(&mut s, 1, Habitat::Grassland, "Lesser Whitethroat", 0);
    put(&mut s, 1, Habitat::Grassland, "Wild Turkey", 0);
    put(&mut s, 0, Habitat::Forest, "Hooded Warbler", 0);
    // Player 2 has a Ruff; player 0 a European Goldfinch (must not trigger).
    put(&mut s, 2, Habitat::Grassland, "Ruff", 0);
    put(&mut s, 0, Habitat::Grassland, "European Goldfinch", 0);
    s.players[2].hand = Default::default();
    give(&mut s, 2, "Mallard");
    s.players[0].cubes_on = [1, 1, 1, 1];
    round_end(&mut s, 1);
    assert!(matches!(top(&s), Frame::TealPick { p: Seat(1), .. }), "first player first: {:?}", top(&s));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    step(&mut s, Step::Habitat(Habitat::Grassland));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    step(&mut s, Step::Slot(Habitat::Grassland, 1));
    step(&mut s, Step::Stop);
    // Player 1 has no other teal power left: player 2 is next.
    assert!(matches!(top(&s), Frame::TealPick { p: Seat(2), .. }), "{:?}", top(&s));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Stop);
    assert!(matches!(top(&s), Frame::DrawCards { .. }), "no Goldfinch window: {:?}", top(&s));
    step(&mut s, Step::Deck);
    chance(&mut s);
    // Goal scored after the teal powers: player 1 now has no egg-less bird.
    assert_eq!(s.players[1].goal_points[0], 0);
    assert!(s.players[0].goal_points[0] > 0);
    assert_eq!(s.players[0].slot(Habitat::Grassland, 0).tucked, 0);
    assert_eq!(s.players[0].cubes_on, [0; 4], "cubes removed after scoring");
    assert_eq!(s.round, 1);
}

/// §EU-2.2 each action cube stays on the row used.
#[test]
fn eu_cubes_by_row() {
    let mut s = eu(3);
    let p = s.active;
    step(&mut s, FOOD);
    assert_eq!(s.player(p).cubes_on, [0, 1, 0, 0]);
    let mut s = eu(3);
    step(&mut s, DRAW);
    assert_eq!(s.player(p).cubes_on, [0, 0, 0, 1]);
}

/// §EU-3.1 a steal power is unusable when no other player has the food.
#[test]
fn eu_steal_needs_a_victim() {
    let mut s = eu(4);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Eurasian Jay", 0);
    for q in 0..3 {
        s.players[q].food = [0; N_FOOD];
    }
    s.players[p as usize].food = [0, 3, 0, 0, 0, 0];
    step(&mut s, FOOD);
    let mut seen_offer = false;
    while !matches!(top(&s), Frame::ChooseAction) {
        if matches!(top(&s), Frame::OfferBrown { .. }) {
            seen_offer = true;
        }
        match engine::node(&s) {
            Node::Chance => chance(&mut s),
            _ => {
                let ls = steps(&s);
                step(&mut s, if ls.contains(&Step::Stop) { Step::Stop } else { ls[0] });
            }
        }
    }
    assert!(!seen_offer, "only the stealer has seed");
}

/// §EU-3.2 cached seed on Coal Tit is not food in the supply for goals or the
/// tie-break, but pays power costs.
#[test]
fn eu_spendable_cache() {
    let mut s = eu(5);
    put(&mut s, 0, Habitat::Forest, "Coal Tit", 0);
    s.players[0].mat[0][0].cached[Food::Seed as usize] = 2;
    s.players[0].food = [0; N_FOOD];
    assert_eq!(score::goal_count(&s.players[0], Goal::FoodInSupply), 0);
    assert_eq!(wingspan::power::avail(&s, Seat(0), Food::Seed), 2);
    // Thekla's Lark pays its seed from the cache.
    let p = s.active.0;
    let mut s = eu(5);
    put(&mut s, p, Habitat::Forest, "Coal Tit", 0);
    s.players[p as usize].mat[0][0].cached[Food::Seed as usize] = 1;
    s.players[p as usize].food = [0; N_FOOD];
    put(&mut s, p, Habitat::Grassland, "Thekla's Lark", 0);
    step(&mut s, EGGS);
    step(&mut s, Step::Stop);
    while !matches!(top(&s), Frame::OfferBrown { .. }) {
        let ls = steps(&s);
        step(&mut s, if ls.contains(&Step::Stop) { Step::Stop } else { Step::No });
    }
    step(&mut s, Step::Yes);
    let pl = &s.players[p as usize];
    assert_eq!((pl.mat[0][0].cached[1], pl.slot(Habitat::Grassland, 0).eggs), (0, 2));
}

/// §EU-3.3 food gained this turn is tracked for the active player only and
/// forgotten at the next turn.
#[test]
fn eu_gained_this_turn() {
    let mut s = eu(6);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Hooded Warbler", 0);
    put(&mut s, p, Habitat::Forest, "Blue-Winged Warbler", 0);
    set_feeder(&mut s, &[Face::Fish, Face::Fruit]);
    step(&mut s, FOOD);
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    assert_eq!(s.turn_gained, 1 << Food::Fish as u8);
    while !matches!(top(&s), Frame::ChooseAction) {
        match engine::node(&s) {
            Node::Chance => chance(&mut s),
            _ => {
                let ls = steps(&s);
                step(&mut s, if ls.contains(&Step::Stop) { Step::Stop } else { ls[0] });
            }
        }
    }
    assert_eq!(s.turn_gained, 0);
}

/// §EU-3.4 tuck pinks: never on the owner's own turn; one window however many
/// cards were tucked; a pink's tuck can trigger a third player's pink.
#[test]
fn eu_tuck_pinks() {
    // The active player owns the Snow Bunting and tucks: nothing.
    let mut s = eu(7);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Snow Bunting", 0);
    put(&mut s, p, Habitat::Forest, "Common Chaffinch", 0);
    put(&mut s, p, Habitat::Forest, "Hooded Warbler", 0);
    s.players[p as usize].hand = Default::default();
    give(&mut s, p, "Mallard");
    give(&mut s, p, "Wild Turkey");
    step(&mut s, FOOD);
    while !matches!(top(&s), Frame::OfferBrown { .. }) {
        step(&mut s, Step::Stop);
    }
    step(&mut s, Step::Yes);
    // Chaffinch: two tucks.
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    step(&mut s, Step::Card(card("Wild Turkey").min(card("Mallard"))));
    step(&mut s, Step::Slot(Habitat::Forest, 1));
    let c = steps(&s)[0];
    step(&mut s, c);
    step(&mut s, Step::Stop);
    assert!(!s.stack.iter().any(|f| matches!(f, Frame::Power(PFrame::OfferPink { .. }))), "own turn: {:?}", top(&s));

    // Opponents q (Goldfinch) and r (Snow Bunting) each get one window for
    // the two tucks; q's tuck from the deck then cannot re-trigger anything
    // already spent.
    let mut s = eu(7);
    let p = s.active.0;
    let q = (p + 1) % 3;
    let r = (p + 2) % 3;
    put(&mut s, q, Habitat::Grassland, "European Goldfinch", 0);
    put(&mut s, r, Habitat::Grassland, "Snow Bunting", 0);
    s.players[r as usize].hand = Default::default();
    give(&mut s, r, "Trumpeter Swan");
    put(&mut s, p, Habitat::Forest, "Common Chaffinch", 0);
    put(&mut s, p, Habitat::Forest, "Hooded Warbler", 0);
    s.players[p as usize].hand = Default::default();
    give(&mut s, p, "Mallard");
    give(&mut s, p, "Wild Turkey");
    step(&mut s, FOOD);
    while !matches!(top(&s), Frame::OfferBrown { .. }) {
        step(&mut s, Step::Stop);
    }
    step(&mut s, Step::Yes);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    let c = steps(&s)[0];
    step(&mut s, c);
    step(&mut s, Step::Slot(Habitat::Forest, 1));
    let c = steps(&s)[0];
    step(&mut s, c);
    step(&mut s, Step::Stop);
    // Power over: one window for q's Goldfinch and r's Snow Bunting (both
    // offered: the Goldfinch's tuck affects others, Q11).
    let snow_offers = s.stack.iter().filter(|f| matches!(f, Frame::Power(PFrame::OfferPink { q: Seat(x), .. }) if *x == r)).count();
    assert_eq!(snow_offers, 1, "{:?}", s.stack);
    assert!(matches!(top(&s), Frame::Power(PFrame::OfferPink { q: Seat(x), .. }) if x == q), "Goldfinch (left of p) first: {:?}", top(&s));
    step(&mut s, Step::Yes);
    assert!(matches!(top(&s), Frame::DrawDeck { .. }), "{:?}", top(&s));
    chance(&mut s);
    assert_eq!(s.players[q as usize].slot(Habitat::Grassland, 0).tucked, 1);
    // r's Snow Bunting: tuck from hand.
    step(&mut s, Step::Yes);
    step(&mut s, Step::Card(card("Trumpeter Swan")));
    assert_eq!(s.players[r as usize].slot(Habitat::Grassland, 0).tucked, 1);
    // r's tuck could trigger q's Goldfinch again, but it is spent.
    assert!(!s.stack.iter().any(|f| matches!(f, Frame::Power(PFrame::OfferPink { q: Seat(x), .. } | PFrame::PinkAuto { q: Seat(x), .. }) if *x == q)));
}

/// §EU-3.5 cards held aside are not in hand during the turn and are hidden
/// from the other players (§EU-8.1).
#[test]
fn eu_held_aside() {
    let mut s = eu(8);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Great Crested Grebe", 0);
    step(&mut s, DRAW);
    while !matches!(top(&s), Frame::OfferBrown { .. }) {
        let ls = steps(&s);
        if ls.contains(&Step::Stop) {
            step(&mut s, Step::Stop);
        } else {
            chance(&mut s);
        }
    }
    step(&mut s, Step::Yes);
    assert!(matches!(top(&s), Frame::DrawCards { left: 4, to: DrawTo::Aside, .. }));
    for _ in 0..4 {
        step(&mut s, Step::Deck);
        chance(&mut s);
    }
    assert_eq!(s.aside.len(), 4);
    let o = Seat((p + 1) % 3);
    let hid = wingspan::determinize::hidden_birds(&s, o);
    assert!(s.aside.iter().all(|c| hid.contains(c)), "private to the drawer");
    let mut rng = SmallRng::seed_from_u64(1);
    let t = determinize(&s, o, &mut rng);
    invariants::validate(&t).unwrap();
    assert_eq!(view(&t, o), view(&s, o));
    assert_eq!(t.aside.len(), 4);
}

/// §EU-3.6 a power reset rerolls all 5 dice, including those outside.
#[test]
fn eu_power_reset_rolls_five() {
    let mut s = eu(9);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Great Tit", 0);
    set_feeder(&mut s, &[Face::Fish, Face::Fish]);
    step(&mut s, FOOD);
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    while !matches!(top(&s), Frame::OfferBrown { .. }) {
        step(&mut s, Step::Stop);
    }
    step(&mut s, Step::Yes);
    let o = engine::chance_outcomes(&s);
    assert_eq!(o.len(), 252, "5 dice");
    engine::apply_chance(&mut s, Outcome::Dice([1, 1, 1, 1, 1, 0, 0, 0]));
    assert_eq!(s.feeder_count(), 5);
}

/// §EU-4.1 a sideways bird covers 2 spaces: the action gains the next
/// column's amount, the next bird pays the egg cost two columns on, and it is
/// 1 bird for bird-counting goals but fills 2 columns.
#[test]
fn eu_sideways_spaces() {
    let mut s = eu(10);
    let p = s.active.0;
    put_wide(&mut s, p, Habitat::Forest, "Common Blackbird", 0);
    let pl = &s.players[p as usize];
    assert_eq!((pl.birds_in(Habitat::Forest), pl.spaces_in(Habitat::Forest)), (1, 2));
    assert_eq!(score::goal_count(pl, Goal::BirdsIn(Habitat::Forest)), 1);
    assert_eq!(score::goal_count(pl, Goal::TotalBirds), 1);
    // Gain food: column 2.
    step(&mut s, FOOD);
    assert!(matches!(top(&s), Frame::TakeDice { left, .. } if left == MAT_GAIN[0][2]));
    // The next forest bird costs EGG_COST[2].
    let mut s = eu(10);
    put_wide(&mut s, p, Habitat::Forest, "Common Blackbird", 2);
    clear_hand(&mut s, p);
    let w = give(&mut s, p, "Hooded Warbler");
    s.players[p as usize].food = [2, 0, 0, 0, 0, 0];
    step(&mut s, Step::Card(w));
    step(&mut s, Step::Habitat(Habitat::Forest));
    assert!(matches!(top(&s), Frame::PlayEggs { left, .. } if left == EGG_COST[2]));
    // Filled columns: a sideways bird in each row covering 0-1.
    let mut s = eu(10);
    put_wide(&mut s, 0, Habitat::Forest, "Common Blackbird", 0);
    put_wide(&mut s, 0, Habitat::Grassland, "European Roller", 0);
    put(&mut s, 0, Habitat::Wetland, "Trumpeter Swan", 0);
    assert_eq!(score::goal_count(&s.players[0], Goal::FilledColumns), 1);
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0);
    assert_eq!(score::goal_count(&s.players[0], Goal::FilledColumns), 2);
}

/// §EU-4.2 a mover needs a free space in the other row; spaces, not birds.
#[test]
fn eu_columns_are_spaces() {
    let mut s = eu(11);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Hooded Warbler", 0);
    put(&mut s, p, Habitat::Forest, "Blue-Winged Warbler", 0);
    put(&mut s, p, Habitat::Forest, "Prothonotary Warbler", 0);
    put_wide(&mut s, p, Habitat::Forest, "Long-Tailed Tit", 0);
    let pl = &s.players[p as usize];
    assert_eq!((pl.birds_in(Habitat::Forest), pl.spaces_in(Habitat::Forest)), (4, 5));
    assert_eq!(pl.bird_at_space(Habitat::Forest, 4), Some(3));
    assert_eq!(pl.space_of(Habitat::Forest, 3), 3);
    // The row is full: nothing more can be played there.
    clear_hand(&mut s, p);
    let w = give(&mut s, p, "American Woodcock");
    s.players[p as usize].food = [2, 1, 0, 0, 0, 0];
    s.players[p as usize].mat[0][0].eggs = 0;
    assert!(!engine::can_play_into(&s, Seat(p), w, Habitat::Forest));
    assert!(engine::can_play_into(&s, Seat(p), w, Habitat::Grassland));
}

/// §EU-5.1 each new goal counts what EE p.3 says.
#[test]
fn eu_goal_counts() {
    let mut s = eu(12);
    clear_hand(&mut s, 0);
    give(&mut s, 0, "Mallard");
    give(&mut s, 0, "Killdeer");
    s.players[0].food = [1, 2, 0, 0, 0, 0];
    put(&mut s, 0, Habitat::Forest, "Hooded Warbler", 1); // no power, 2 food
    put(&mut s, 0, Habitat::Forest, "Black Woodpecker", 0); // brown, 4 pts, 3 food
    put(&mut s, 0, Habitat::Grassland, "Wild Turkey", 0); // no power, 8 pts, 3 food
    put(&mut s, 0, Habitat::Wetland, "Trumpeter Swan", 0); // no power, 9 pts
    s.players[0].mat[1][0].tucked = 1;
    let pl = &s.players[0];
    let pts = |n: &str| bird(card(n)).points;
    assert_eq!(score::goal_count(pl, Goal::FoodInSupply), 3);
    assert_eq!(score::goal_count(pl, Goal::CardsInHand), 2);
    let over4 = ["Hooded Warbler", "Black Woodpecker", "Wild Turkey", "Trumpeter Swan"].iter().filter(|n| pts(n) > 4).count();
    assert_eq!(score::goal_count(pl, Goal::BirdsWorthOver4), over4 as u32);
    assert_eq!(score::goal_count(pl, Goal::BirdsNoEggs), 3);
    assert_eq!(score::goal_count(pl, Goal::BirdsInOneRow), 2);
    assert_eq!(score::goal_count(pl, Goal::FilledColumns), 1);
    assert_eq!(score::goal_count(pl, Goal::BrownPowers), 1);
    assert_eq!(score::goal_count(pl, Goal::WhiteOrNoPower), 3);
    assert_eq!(score::goal_count(pl, Goal::BirdsWithTucked), 1);
    assert_eq!(score::goal_count(pl, Goal::FoodCostOfPlayed), 2 + 3 + 3 + 3);
    // "/" costs count 1.
    assert_eq!(score::food_cost_count(&bird(card("Mallard")).cost), 1);
}

/// §EU-5.2 doubling birds count 2 for bird-counting goals only, including
/// "birds in one row" and nest-birds-with-eggs; never for eggs or bonus cards.
#[test]
fn eu_counts_double() {
    let mut s = eu(13);
    put(&mut s, 0, Habitat::Wetland, "Greylag Goose", 1); // ground
    put(&mut s, 0, Habitat::Wetland, "Trumpeter Swan", 0);
    let pl = &s.players[0];
    assert_eq!(score::goal_count(pl, Goal::BirdsInOneRow), 3);
    assert_eq!(score::goal_count(pl, Goal::NestBirdsWithEgg(wingspan::data::Nest::Ground)), 2);
    assert_eq!(score::goal_count(pl, Goal::EggsIn(Habitat::Wetland)), 1);
    assert_eq!(score::goal_count(pl, Goal::BirdsNoEggs), 1);
    assert_eq!(score::goal_count(pl, Goal::FoodCostOfPlayed), 3 + 3);
    assert_eq!(score::bonus_count(pl, bonus_id("Wetland Scientist")), 2);
}

/// §EU-6.1 Behaviorist, §EU-6.3 Citizen Scientist, §EU-6.5 Ethologist,
/// §EU-6.2 Bird Bander, §EU-6.4 Diet Specialist.
#[test]
fn eu_bonus_scoring() {
    let mut s = eu(14);
    // Column 0: brown / no power (white) / pink. Column 1: all no power.
    put(&mut s, 0, Habitat::Forest, "Black Woodpecker", 0);
    put(&mut s, 0, Habitat::Grassland, "Wild Turkey", 0);
    put(&mut s, 0, Habitat::Wetland, "Snow Bunting", 0);
    put(&mut s, 0, Habitat::Forest, "Hooded Warbler", 0);
    put(&mut s, 0, Habitat::Grassland, "American Woodcock", 0);
    put(&mut s, 0, Habitat::Wetland, "Trumpeter Swan", 0);
    // Column 2: teal / no power / brown.
    put(&mut s, 0, Habitat::Forest, "Dunnock", 0);
    put(&mut s, 0, Habitat::Grassland, "Blue-Winged Warbler", 0);
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0);
    let pl = &s.players[0];
    let b = bonus_id("Behaviorist");
    assert_eq!(score::bonus_count(pl, b), 2, "columns 0 and 2");
    assert_eq!(BONUS_CARDS[b.0 as usize].vp.score(2), 6);
    let e = bonus_id("Ethologist");
    assert_eq!(score::bonus_count(pl, e), 3, "forest: brown, white, teal");
    assert_eq!(BONUS_CARDS[e.0 as usize].vp.score(3), 6);
    let mut s2 = s;
    for (h, c) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        s2.players[0].mat[h][c].tucked = 1;
    }
    let cs = bonus_id("Citizen Scientist");
    assert_eq!(score::bonus_count(&s2.players[0], cs), 4);
    assert_eq!(BONUS_CARDS[cs.0 as usize].vp.score(4), 3);
    assert_eq!(BONUS_CARDS[cs.0 as usize].vp.score(7), 6);
    let bb = bonus_id("Bird Bander");
    assert_eq!((BONUS_CARDS[bb.0 as usize].vp.score(3), BONUS_CARDS[bb.0 as usize].vp.score(5), BONUS_CARDS[bb.0 as usize].vp.score(6)), (0, 4, 7));
    let ds = bonus_id("Diet Specialist");
    assert_eq!((BONUS_CARDS[ds.0 as usize].vp.score(1), BONUS_CARDS[ds.0 as usize].vp.score(3), BONUS_CARDS[ds.0 as usize].vp.score(4)), (0, 3, 6));
    // Sideways birds belong to both columns they cover.
    let mut s = eu(14);
    put_wide(&mut s, 0, Habitat::Forest, "Common Blackbird", 0); // white
    put(&mut s, 0, Habitat::Grassland, "Thekla's Lark", 0); // brown
    put(&mut s, 0, Habitat::Grassland, "Eurasian Magpie", 0); // teal
    put(&mut s, 0, Habitat::Wetland, "Snow Bunting", 0); // pink
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0); // brown
    assert_eq!(score::bonus_count(&s.players[0], bonus_id("Behaviorist")), 2);
}

/// §EU-8.1 determinization keeps the observer's view in European games, with
/// cards held aside and drawn for a choice.
#[test]
fn eu_determinize() {
    let mut checked = 0;
    for seed in 0..30u64 {
        let n = 2 + (seed % 4) as u8;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::with_sets(n, &[Set::European]));
        let mut k = 0;
        loop {
            if k % 23 == 0 || !s.aside.is_empty() || !s.drawn.is_empty() {
                for o in 0..n {
                    let t = determinize(&s, Seat(o), &mut rng);
                    invariants::validate(&t).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
                    assert_eq!(view(&t, Seat(o)), view(&s, Seat(o)));
                    if engine::node(&s) == Node::Decision(Seat(o)) {
                        assert_eq!(engine::legal_steps(&t), engine::legal_steps(&s));
                    }
                    checked += 1;
                }
            }
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let oc = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, oc)
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
            k += 1;
        }
    }
    assert!(checked > 1000);
}

/// §EU-8.2 a core-only game never sees a European card, goal or bonus card.
#[test]
fn eu_core_games_unchanged() {
    let mut rng = SmallRng::seed_from_u64(3);
    let mut s = engine::new_game(Config::core(4));
    while engine::node(&s) != Node::Terminal {
        match engine::node(&s) {
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, o)
            }
            _ => {
                let ls = engine::legal_steps(&s);
                engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
            }
        }
        assert!(s.aside.is_empty() && s.drawn.is_empty() && s.pending_tuck == 0);
    }
    for g in s.goals {
        assert!(!matches!(g, Goal::FoodInSupply | Goal::CardsInHand | Goal::BirdsWorthOver4 | Goal::BirdsNoEggs
            | Goal::BirdsInOneRow | Goal::FilledColumns | Goal::BrownPowers | Goal::WhiteOrNoPower
            | Goal::BirdsWithTucked | Goal::FoodCostOfPlayed));
    }
    for p in 0..4 {
        assert!(s.players[p].bonus.iter().all(|b| BONUS_CARDS[b.0 as usize].set == Set::Core));
        for (_, _, sl) in s.players[p].birds() {
            assert_eq!(bird(CardId(sl.bird)).set, Set::Core);
        }
    }
}

/// Turn-bookkeeping invariants: nothing pending at a turn boundary, and
/// `eot_pink` never on the active player.
#[test]
fn eu_turn_boundary_invariants() {
    let s = eu(40);
    assert!(invariants::validate(&s).is_ok());
    let p = s.active.0 as usize;
    let breaks: [(&str, fn(&mut GameState, usize)); 6] = [
        ("pending_tuck", |s, _| s.pending_tuck = 1),
        ("pending_nectar", |s, _| s.pending_nectar = 1),
        ("eot_pink active", |s, p| s.players[p].eot_pink = 1),
        ("eot_pink other", |s, p| s.players[(p + 1) % 3].eot_pink = 1),
        ("turn_gained", |s, _| s.turn_gained = 1),
        ("aside_keeps", |s, _| s.aside_keeps = 1),
    ];
    for (what, f) in breaks {
        let mut t = s;
        f(&mut t, p);
        assert!(invariants::validate(&t).is_err(), "{what} not caught");
    }
}

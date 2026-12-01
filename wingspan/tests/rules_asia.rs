//! Rule-by-rule tests for the Asia expansion (birds and rules only). Each test
//! cites the RULES-ASIA.md rule it checks as §AS-x.y; tools/status.py counts
//! those citations for the coverage bar.

mod common;
use common::*;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::data::{bird, BonusFlag, Nest, PowerColor, Set, BIRDS, BONUS_CARDS, GOAL_TILES};
use wingspan::engine::{self, Node};
use wingspan::frame::{Frame, Outcome, Step};
use wingspan::ids::*;
use wingspan::power::{self, PFrame};
use wingspan::score;
use wingspan::state::*;
use wingspan::{determinize, invariants, Config};

fn asia(seed: u64) -> GameState {
    let mut s = to_first_turn_cfg(Config::with_sets(3, &[Set::Asia]), seed);
    s.goals = [wingspan::data::Goal::TotalBirds; 4];
    s
}

fn bonus_id(name: &str) -> BonusId {
    BonusId(BONUS_CARDS.iter().position(|b| b.name == name).unwrap() as u8)
}

fn chances(s: &mut GameState) {
    let mut r = SmallRng::seed_from_u64(5);
    while engine::node(s) == Node::Chance {
        let o = engine::sample_chance(s, &mut r);
        engine::apply_chance(s, o);
    }
}

fn force(s: &mut GameState, o: Outcome) {
    assert_eq!(engine::node(s), Node::Chance, "{:?}", top(s));
    engine::apply_chance(s, o);
}

fn decline_until(s: &mut GameState, pred: impl Fn(&GameState) -> bool) {
    let mut r = SmallRng::seed_from_u64(7);
    for _ in 0..600 {
        if pred(s) {
            return;
        }
        match engine::node(s) {
            Node::Chance => {
                let o = engine::sample_chance(s, &mut r);
                engine::apply_chance(s, o);
            }
            Node::Decision(_) => {
                let ls = steps(s);
                let st = [Step::Stop, Step::No].into_iter().find(|x| ls.contains(x)).unwrap_or(ls[0]);
                step(s, st);
            }
            Node::Terminal => panic!("game over"),
        }
    }
    panic!("never reached: {:?}", top(s));
}

fn is_offer(s: &GameState) -> bool {
    matches!(top(s), Frame::OfferBrown { .. })
}

fn round_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.first = Seat(first);
    s.active = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
}

/// §AS-1.1 a game option: the 90 Asia birds join the deck; without it the
/// game is unchanged. §AS-6.2 a game without Asia has no Asia card at all.
#[test]
fn as_set_is_an_option() {
    let cfg = Config::with_sets(3, &[Set::Asia]);
    assert_eq!(GameState::all_birds_in_game(&cfg).len(), 270);
    let all = Config::with_sets(3, &[Set::European, Set::Oceania, Set::Asia]);
    assert_eq!(GameState::all_birds_in_game(&all).len(), 446);
    let core = engine::new_game(Config::core(3));
    let n_asia_bonus = BONUS_CARDS.iter().filter(|b| b.set == Set::Asia).count();
    assert_eq!(n_asia_bonus, 11);
    assert!(core.bonus_deck.iter().all(|b| BONUS_CARDS[b.0 as usize].set == Set::Core));
    let s = asia(1);
    assert!(s.deck.iter().any(|c| bird(c).set == Set::Asia));
}

/// §AS-1.2 / §AS-1.4 no Duet goal tile: setup draws only the other sets'
/// tiles. §AS-1.3 the bonus deck gains the 11 Asia cards (no reprints, the
/// Historian stays).
#[test]
fn as_goals_and_bonus_cards() {
    assert!(GOAL_TILES.iter().all(|t| t.0 != Set::Asia), "Asia's goal tiles are all Duet tiles");
    let mut c = Config::with_sets(3, &[Set::Asia]);
    c.auto_forced = false;
    let s = engine::new_game(c);
    assert_eq!(engine::chance_outcomes(&s).len(), 16, "8 core tiles, 2 sides");
    assert_eq!(s.bonus_deck.len(), 37);
    for name in ["Photographer", "Cartographer", "Anatomist", "Historian"] {
        assert_eq!(BONUS_CARDS.iter().filter(|b| b.name == name).count(), 1, "{name}");
    }
    let asia: Vec<&str> = BONUS_CARDS.iter().filter(|b| b.set == Set::Asia).map(|b| b.name).collect();
    assert!(!asia.iter().any(|n| n.contains("[automa]") || n.contains("Avid") || n.contains("Rare Species")));
}

/// §AS-1.5 the mats and dice are the core ones (Oceania's with Oceania).
#[test]
fn as_mats_and_dice() {
    let c = Config::with_sets(3, &[Set::Asia]);
    assert_eq!(c.die_faces(), &CORE_DIE);
    assert_eq!(c.food_mask(), 0b11111);
    let o = Config::with_sets(3, &[Set::Asia, Set::Oceania]);
    assert_eq!(o.die_faces(), &OCEANIA_DIE);
}

/// §AS-1.6 power colours of the 90 birds.
#[test]
fn as_power_colours() {
    let count = |c: PowerColor| BIRDS.iter().filter(|b| b.set == Set::Asia && b.color == c).count();
    assert_eq!(
        [count(PowerColor::Brown), count(PowerColor::White), count(PowerColor::Pink), count(PowerColor::Teal), count(PowerColor::Yellow)],
        [54, 15, 2, 16, 3]
    );
    assert_eq!(BIRDS.iter().filter(|b| b.set == Set::Asia && b.predator).count(), 13);
    assert_eq!(BIRDS.iter().filter(|b| b.set == Set::Asia && b.flocking).count(), 16);
}

/// §AS-1.7 bonus keywords: the corrections over wingsearch and the rulings.
#[test]
fn as_bonus_keywords() {
    let f = |n: &str, fl: BonusFlag| bird(card(n)).has_bonus_flag(fl);
    assert!(!f("Coppersmith Barbet", BonusFlag::Photographer));
    assert!(f("Desert Wheatear", BonusFlag::Anatomist));
    assert!(!f("White-Browed Tit-Warbler", BonusFlag::Anatomist), "[DECISION] A2");
    assert!(!f("Azure Tit", BonusFlag::Anatomist) && !f("Willow Tit", BonusFlag::Anatomist));
    assert!(!f("Baya Weaver", BonusFlag::Photographer));
    assert!(f("Red Junglefowl", BonusFlag::Cartographer));
    assert!(f("Violet Cuckoo", BonusFlag::Photographer));
    // Small Clutch Specialist is "egg limit <= 2", every set implemented.
    for b in BIRDS.iter().filter(|b| matches!(b.set, Set::Core | Set::European | Set::Oceania | Set::Asia)) {
        assert_eq!(b.has_bonus_flag(BonusFlag::SmallClutchSpecialist), b.egg_limit <= 2, "{}", b.name);
    }
    // Endangered Species Protector: the 8 Asia birds AA p.3 lists.
    let esp: Vec<&str> =
        BIRDS.iter().filter(|b| b.set == Set::Asia && b.has_bonus_flag(BonusFlag::EndangeredSpeciesProtector)).map(|b| b.name).collect();
    assert_eq!(esp.len(), 8, "{esp:?}");
    for n in ["Indian Vulture", "Philippine Eagle", "White-Headed Duck", "Great Indian Bustard"] {
        assert!(esp.contains(&n), "{n}");
    }
}

/// §AS-2.1 round-end (teal) powers resolve in an Asia-only game, and no pink
/// power fires during them.
#[test]
fn as_round_end_teal_without_european() {
    let mut s = asia(2);
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 0);
    put(&mut s, 0, Habitat::Forest, "Fire-Fronted Serin", 0);
    put(&mut s, 1, Habitat::Forest, "Asian Koel", 0);
    round_end(&mut s, 0);
    assert!(matches!(top(&s), Frame::TealPick { p: Seat(0), .. }), "{:?}", top(&s));
    step(&mut s, Step::Slot(Habitat::Forest, 1));
    assert_eq!(s.players[0].slot(Habitat::Forest, 1).eggs, 1);
    assert!(!s.stack.iter().any(|f| matches!(f, Frame::Power(PFrame::OfferPink { .. }))));
}

/// §AS-2.2 game-end (yellow) powers run in an Asia-only game, after the
/// round-4 goal.
#[test]
fn as_game_end_powers() {
    let mut s = asia(3);
    put(&mut s, 1, Habitat::Wetland, "Greater Adjutant", 0);
    while s.stack.pop().is_some() {}
    s.round = 3;
    s.first = Seat(1);
    s.stack.push(Frame::RoundEnd);
    engine::settle(&mut s);
    chances(&mut s);
    assert!(s.game_end);
    assert!(matches!(top(&s), Frame::YellowPick { p: Seat(1), .. }), "{:?}", top(&s));
    // Without Asia (core) the game simply ends.
    let mut c = to_first_turn(3, 3);
    while c.stack.pop().is_some() {}
    c.round = 3;
    c.stack.push(Frame::RoundEnd);
    engine::settle(&mut c);
    chances(&mut c);
    assert!(c.over && !c.game_end);
}

/// §AS-2.3 "all 4 types of action": a cube on each row this round.
#[test]
fn as_all_four_actions() {
    let mut s = asia(4);
    put(&mut s, 0, Habitat::Forest, "Black-Naped Oriole", 0);
    s.players[0].cubes_on = [0, 2, 2, 2];
    assert!(!power::teal_usable(&s, Seat(0), Habitat::Forest, 0));
    s.players[0].cubes_on = [1, 1, 1, 1];
    assert!(power::teal_usable(&s, Seat(0), Habitat::Forest, 0));
}

/// §AS-3.1 roll any die: feeder dice leave the feeder; "the rest from
/// outside" needs enough dice outside; an emptied feeder refills before the roll.
#[test]
fn as_roll_any_die() {
    let mut s = asia(5);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Eurasian Kestrel", 0);
    set_feeder(&mut s, &[Face::Seed, Face::Fish, Face::Fish, Face::Fruit]); // 1 outside
    step(&mut s, FOOD);
    decline_until(&mut s, is_offer);
    step(&mut s, Step::Yes);
    assert!(!steps(&s).contains(&Step::Stop), "3 dice, 1 outside");
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    // Faces non-decreasing: seed (below fish) is gone from the choice.
    assert!(!steps(&s).contains(&Step::Die(Face::Seed, Food::Seed)));
    assert!(!steps(&s).contains(&Step::Stop), "2 more, 2 outside: 3 - 1 picked > 2? no: stop needs k <= outside");
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    // Two picked, 3 outside now: the last may come from outside.
    assert!(steps(&s).contains(&Step::Stop));
    step(&mut s, Step::Stop);
    assert_eq!(s.feeder_count(), 2);
    assert!(matches!(top(&s), Frame::RollDice { n: 3, .. }));
    // Emptying the feeder: it refills before the roll.
    let mut s = asia(5);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Rhinoceros Auklet", 0);
    set_feeder(&mut s, &[Face::Rodent]);
    step(&mut s, Step::Action(3));
    decline_until(&mut s, is_offer);
    step(&mut s, Step::Yes);
    assert!(steps(&s).contains(&Step::Stop), "2 dice, 4 outside");
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert!(matches!(top(&s), Frame::RollFeeder), "refill first: {:?}", top(&s));
    chances(&mut s);
    assert_eq!(s.feeder_count(), 5);
}

/// §AS-3.2 push your luck: a stop (or the third hit) is a predator success
/// that opens "predator succeeded" pinks; a miss is not.
#[test]
fn as_push_luck_success() {
    for (miss, pink) in [(false, true), (true, false)] {
        let mut s = asia(6);
        let p = s.active.0;
        let q = (p + 1) % 3;
        put(&mut s, p, Habitat::Forest, "Forest Owlet", 0);
        put(&mut s, q, Habitat::Forest, "Black Vulture", 0);
        set_feeder(&mut s, &[Face::Seed]);
        step(&mut s, FOOD);
        decline_until(&mut s, is_offer);
        step(&mut s, Step::Yes);
        step(&mut s, Step::Stop);
        force(&mut s, Outcome::Count(1 << Food::Rodent as u8));
        if miss {
            step(&mut s, Step::Yes);
            force(&mut s, Outcome::Count(0));
        } else {
            step(&mut s, Step::No);
        }
        let opened = matches!(top(&s), Frame::Power(PFrame::OfferPink { .. }));
        assert_eq!(opened, pink, "miss {miss}: {:?}", top(&s));
    }
}

/// §AS-3.3 wingspan push your luck: a star wingspan counts as the smallest;
/// at most 3 cards.
#[test]
fn as_wingspan_luck_star() {
    let mut s = to_first_turn_cfg(Config::with_sets(3, &[Set::Asia, Set::Oceania]), 7);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Eurasian Marsh-Harrier", 0);
    step(&mut s, Step::Action(3));
    decline_until(&mut s, is_offer);
    step(&mut s, Step::Yes);
    let stars: Vec<CardId> = (0..BIRDS.len()).map(|i| CardId(i as u16)).filter(|&c| bird(c).set == Set::Oceania && bird(c).wingspan == 0).take(3).collect();
    assert_eq!(stars.len(), 3);
    for (i, &c) in stars.iter().enumerate() {
        detach(&mut s, c);
        s.deck.insert(c);
        force(&mut s, Outcome::Card(c));
        if i < 2 {
            step(&mut s, Step::Yes);
        }
    }
    assert_eq!(s.players[p as usize].slot(Habitat::Wetland, 0).tucked, 3, "3 stars: 0 cm, tucked at the third");
}

/// §AS-3.4 neighbours: with 2 players the opponent counts once.
#[test]
fn as_two_player_neighbour() {
    let mut s = to_first_turn_cfg(Config::with_sets(2, &[Set::Asia]), 8);
    let p = s.active.0;
    let q = 1 - p;
    let c = give(&mut s, p, "Eurasian Hoopoe");
    let cost = bird(c).cost;
    s.players[p as usize].food = cost.food;
    s.players[p as usize].food[Food::Seed as usize] += cost.wild;
    s.players[q as usize].food = [3, 0, 0, 0, 0, 0];
    step(&mut s, Step::Card(c));
    while !matches!(top(&s), Frame::Power(_)) {
        let st = if matches!(top(&s), Frame::PlayHabitat { .. }) { Step::Habitat(Habitat::Grassland) } else { steps(&s)[0] };
        step(&mut s, st);
    }
    step(&mut s, Step::Yes);
    assert_eq!(s.players[q as usize].food[0], 2, "stolen once");
}

/// §AS-3.5 going over the egg limit: never on a bird with no nest; the
/// over-full bird has no room otherwise; it still has a full nest.
#[test]
fn as_over_the_limit() {
    let mut s = asia(9);
    let q = 1u8;
    put(&mut s, q, Habitat::Forest, "Violet Cuckoo", 0);
    put(&mut s, q, Habitat::Forest, "Asian Koel", 0); // no nest, 62 cm
    put(&mut s, q, Habitat::Forest, "Blue-Gray Gnatcatcher", 3);
    let pl = s.players[q as usize];
    assert!(power::over_ok(pl.slot(Habitat::Forest, 2), 0, 30, 2));
    assert!(!power::over_ok(pl.slot(Habitat::Forest, 1), 0, 0, 3), "no nest");
    s.players[q as usize].mat[0][2].eggs = 5;
    let pl = s.players[q as usize];
    assert!(!power::over_ok(pl.slot(Habitat::Forest, 2), 0, 30, 2), "3 + 2 reached");
    // Full nests count the over-full bird.
    assert_eq!(score::bonus_count(&pl, bonus_id("Avian Theriogenologist")), 1);
    invariants::validate(&s).unwrap();
}

/// §AS-3.6 moving to a neighbour's mat: only the rightmost bird; only rows
/// with room on the neighbour's mat.
#[test]
fn as_move_to_neighbour() {
    let mut s = asia(10);
    let p = s.active.0;
    let l = (p + 1) % 3;
    put(&mut s, p, Habitat::Forest, "Blue Rock-Thrush", 0);
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 0);
    assert!(!power::brown_usable(&s, Seat(p), Habitat::Forest, 0), "a bird to its right");
    let mut s = asia(10);
    put(&mut s, p, Habitat::Forest, "Blue Rock-Thrush", 0);
    for n in ["Wild Turkey", "Mallard", "Wood Duck", "Canvasback", "Killdeer"] {
        put(&mut s, l, Habitat::Wetland, n, 0);
    }
    step(&mut s, FOOD);
    decline_until(&mut s, is_offer);
    step(&mut s, Step::Yes);
    assert_eq!(steps(&s), vec![Step::Habitat(Habitat::Forest), Step::Habitat(Habitat::Grassland)]);
}

/// §AS-3.7 scoring a bonus card now uses the game as it stands (Winter
/// Feeder: the food in the supply now).
#[test]
fn as_score_now() {
    let mut s = asia(11);
    let p = s.active.0;
    let wf = bonus_id("Winter Feeder");
    for q in 0..3 {
        s.players[q].bonus.remove(wf);
    }
    s.bonus_deck.remove(wf);
    s.bonus_discard.remove(wf);
    let old = s.players[p as usize].bonus;
    s.bonus_discard.0 |= old.0;
    s.players[p as usize].bonus = Default::default();
    s.players[p as usize].bonus.insert(wf);
    let c = give(&mut s, p, "Great Indian Bustard");
    let cost = bird(c).cost;
    s.players[p as usize].food = cost.food;
    s.players[p as usize].food[Food::Seed as usize] += cost.wild;
    s.players[p as usize].food[Food::Fish as usize] += 7; // 7 left after paying
    step(&mut s, Step::Card(c));
    while !matches!(top(&s), Frame::Power(_)) {
        let st = if matches!(top(&s), Frame::PlayHabitat { .. }) { Step::Habitat(Habitat::Grassland) } else { steps(&s)[0] };
        step(&mut s, st);
    }
    step(&mut s, Step::Bonus(wf));
    let sl = s.players[p as usize].slot(Habitat::Grassland, 0);
    assert_eq!(sl.cached[Food::Seed as usize], 7, "7 food now: 7 points");
}

/// §AS-3.8 a copied bonus card scores on the copier's own birds.
#[test]
fn as_copied_bonus_scores() {
    let mut s = asia(12);
    let pd = bonus_id("Pellet Dissector");
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0);
    s.players[0].mat[2][0].cached = [0, 0, 2, 0, 2, 0];
    let before = score::breakdown(&s, Seat(0)).bonus;
    s.players[0].copied[0] = pd.0;
    s.game_end = true;
    assert_eq!(score::breakdown(&s, Seat(0)).bonus, before + 6);
}

/// §AS-3.9 Rose-Ringed Parakeet: alternative costs are never offered;
/// a copied Oystercatcher runs without a second offer.
#[test]
fn as_parakeet_copies() {
    let mut s = asia(13);
    let p = s.active.0;
    let q = (p + 1) % 3;
    put(&mut s, q, Habitat::Wetland, "American Oystercatcher", 0);
    let mut cfg_eu = to_first_turn_cfg(Config::with_sets(3, &[Set::Asia, Set::European]), 13);
    let pe = cfg_eu.active.0;
    put(&mut cfg_eu, (pe + 1) % 3, Habitat::Forest, "Common Buzzard", 0);
    assert!(power::white_targets(&cfg_eu, Seat((pe + 1) % 3), Habitat::Forest).is_empty(), "play on top: not copyable");
    let c = give(&mut s, p, "Rose-Ringed Parakeet");
    let cost = bird(c).cost;
    s.players[p as usize].food = cost.food;
    s.players[p as usize].food[Food::Seed as usize] += cost.wild;
    if cost.either {
        s.players[p as usize].food = [1, 1, 1, 1, 1, 0];
    }
    step(&mut s, Step::Card(c));
    while !matches!(top(&s), Frame::Power(_)) {
        let st = if matches!(top(&s), Frame::PlayHabitat { .. }) { Step::Habitat(Habitat::Forest) } else { steps(&s)[0] };
        step(&mut s, st);
    }
    step(&mut s, Step::Seat(Seat(q)));
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    assert!(matches!(top(&s), Frame::Power(PFrame::PoolDraw { .. })), "no second offer: {:?}", top(&s));
}

/// §AS-3.10 "this turn" bookkeeping starts empty each turn; Verditer gives
/// one [fruit] per turn.
#[test]
fn as_this_turn() {
    let mut s = asia(14);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Grandala", 0);
    step(&mut s, EGGS);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(s.laid_turn, 1 << 5);
    decline_until(&mut s, |s| matches!(top(s), Frame::ChooseAction));
    assert_eq!((s.laid_turn, s.fed_turn, s.verditer), (0, 0, 0));
    // Verditer: a second activation the same turn does nothing.
    let mut s = asia(14);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Verditer Flycatcher", 0);
    s.verditer = 2;
    assert!(!power::brown_usable(&s, Seat(p), Habitat::Forest, 0));
}

/// §AS-3.11 "each player" powers start with the owner (Olive-Backed
/// Sunbird) and every player may decline.
#[test]
fn as_each_player_order() {
    let mut s = asia(15);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Olive-Backed Sunbird", 0);
    step(&mut s, FOOD);
    decline_until(&mut s, is_offer);
    step(&mut s, Step::Yes);
    for k in 0..3u8 {
        let q = (p + k) % 3;
        assert!(matches!(top(&s), Frame::Power(PFrame::DicePick { p: x, decline: true, .. }) if x.0 == q));
        step(&mut s, Step::No);
    }
}

/// §AS-4.1 Avian Theriogenologist, §AS-4.2 Rangers (strict runs), §AS-4.3
/// Population Monitors (stars fill missing types or a fifth), Pellet
/// Dissector, Winter Feeder, Small Clutch Specialist.
#[test]
fn as_bonus_scoring() {
    let mut s = asia(16);
    for h in HABITATS {
        while s.players[0].birds_in(h) > 0 {
            let n = s.players[0].birds_in(h) - 1;
            s.players[0].mat[h as usize][n] = MatSlot::EMPTY;
            s.players[0].row_len[h as usize] -= 1;
        }
    }
    // Forest points: 4 (Asian Emerald Dove? no: forest birds) — use any birds.
    let names = ["Wild Turkey", "Mallard", "Wood Duck", "Blue-Gray Gnatcatcher", "Canvasback"];
    for n in names {
        put(&mut s, 0, Habitat::Forest, n, 0);
    }
    let pts: Vec<u8> = names.iter().map(|n| bird(card(n)).points).collect();
    let pl = s.players[0];
    assert_eq!(score::bonus_count(&pl, bonus_id("Forest Ranger")), score::longest_strict_run(&pts));
    assert_eq!(score::longest_strict_run(&[6, 5, 5, 4, 3]), 3, "B:Forest Ranger 20230615");
    assert_eq!(score::longest_strict_run(&[1, 2, 2, 3, 5]), 3);
    assert!(score::longest_strict_run(&[5, 5, 3, 3, 3]) < 3, "B:Grassland Ranger 20221106a: no sequence");
    // Population Monitor: bowl + platform + 3 stars = 5 types.
    let mut s = asia(16);
    for h in HABITATS {
        while s.players[1].birds_in(h) > 0 {
            let n = s.players[1].birds_in(h) - 1;
            s.players[1].mat[h as usize][n] = MatSlot::EMPTY;
            s.players[1].row_len[h as usize] -= 1;
        }
    }
    for n in ["Baya Weaver", "Graceful Prinia", "Red Avadavat", "Brown Shrike", "Rock Pigeon"] {
        put(&mut s, 1, Habitat::Grassland, n, 0);
    }
    let nests: Vec<Nest> = ["Baya Weaver", "Graceful Prinia", "Red Avadavat", "Brown Shrike", "Rock Pigeon"].iter().map(|n| bird(card(n)).nest).collect();
    assert_eq!(nests, vec![Nest::Wild, Nest::Wild, Nest::Wild, Nest::Bowl, Nest::Platform]);
    let pl = s.players[1];
    assert_eq!(score::bonus_count(&pl, bonus_id("Grassland Population Monitor")), 5);
    assert_eq!(BONUS_CARDS[bonus_id("Grassland Population Monitor").0 as usize].vp.score(5), 8);
    // Pellet Dissector, Winter Feeder.
    let mut pl = s.players[1];
    pl.mat[1][0].cached = [3, 0, 1, 0, 2, 0];
    assert_eq!(score::bonus_count(&pl, bonus_id("Pellet Dissector")), 3);
    pl.food = [1, 1, 1, 1, 0, 0];
    assert_eq!(BONUS_CARDS[bonus_id("Winter Feeder").0 as usize].vp.score(score::bonus_count(&pl, bonus_id("Winter Feeder"))), 4);
    // Full nests: limit 0 never counts.
    pl.mat[1][3].eggs = bird(card("Brown Shrike")).egg_limit;
    assert_eq!(score::bonus_count(&pl, bonus_id("Avian Theriogenologist")), 1);
    let sc = score::bonus_count(&pl, bonus_id("Small Clutch Specialist"));
    assert_eq!(sc, pl.birds().filter(|(_, _, s)| bird(CardId(s.bird)).egg_limit <= 2).count() as u32);
}

/// §AS-6.1 hidden information: Eagle-Owl's cards and Little Egret's kept
/// cards are public; determinization never moves them.
#[test]
fn as_public_cards_survive_determinization() {
    let mut s = asia(17);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Eurasian Eagle-Owl", 0);
    step(&mut s, FOOD);
    decline_until(&mut s, is_offer);
    step(&mut s, Step::Yes);
    let c = card("Blue-Gray Gnatcatcher");
    detach(&mut s, c);
    s.deck.insert(c);
    force(&mut s, Outcome::Card(c));
    let mut r = SmallRng::seed_from_u64(1);
    for o in 0..3u8 {
        let d = determinize::determinize(&s, Seat(o), &mut r);
        assert!(d.drawn.contains(c), "observer {o}");
    }
    let _ = r.gen::<u8>();
}

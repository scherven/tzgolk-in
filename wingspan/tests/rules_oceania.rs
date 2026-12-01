//! Rule-by-rule tests for the Oceania expansion. Each test cites the
//! RULES-OCEANIA.md rule it checks as §OC-x.y; tools/status.py counts those
//! citations for the coverage bar.

mod common;
use common::*;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::data::{bird, BonusFlag, Goal, Nest, PowerColor, Set, BIRDS, BONUS_CARDS, OC_MAT_GAIN};
use wingspan::engine::{self, Node};
use wingspan::frame::{DrawDest, Frame, Outcome, Step};
use wingspan::ids::*;
use wingspan::power::{self, PFrame};
use wingspan::score;
use wingspan::state::*;
use wingspan::{invariants, Config};

fn oc(seed: u64) -> GameState {
    to_first_turn_oc(3, seed)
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

fn round_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.first = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
}

fn nectar(s: &GameState, p: usize) -> u8 {
    s.players[p].food[Food::Nectar as usize]
}

/// §OC-1.1 the expansion is a game option: 95 birds, 5 bonus cards and 4
/// goal tiles join the core (and European) ones. §OC-1.3 setup draws from
/// all tiles.
#[test]
fn oc_set_is_an_option() {
    let cfg = Config::with_sets(3, &[Set::Oceania]);
    assert_eq!(GameState::all_birds_in_game(&cfg).len(), 275);
    let both = Config::with_sets(3, &[Set::European, Set::Oceania]);
    assert_eq!(GameState::all_birds_in_game(&both).len(), 356);
    let mut c = cfg;
    c.auto_forced = false;
    let s = engine::new_game(c);
    assert_eq!(engine::chance_outcomes(&s).len(), 24, "8 core + 4 Oceania tiles, 2 sides each");
    assert_eq!(s.bonus_deck.len(), 31);
    let oc: Vec<&str> = BONUS_CARDS.iter().filter(|b| b.set == Set::Oceania).map(|b| b.name).collect();
    assert_eq!(oc, ["Forest Data Analyst", "Grassland Data Analyst", "Wetland Data Analyst", "Mechanical Engineer", "Site Selection Expert"]);
    // Without Oceania: no nectar, core dice.
    let s = to_first_turn(3, 1);
    assert!(s.players.iter().all(|p| p.food[Food::Nectar as usize] == 0));
    assert_eq!(s.cfg.die_faces(), &CORE_DIE);
}

/// §OC-1.2 after the keep choices every player gains 1 [nectar].
#[test]
fn setup_nectar() {
    let s = oc(1);
    for p in 0..3 {
        assert_eq!(nectar(&s, p), 1);
    }
}

/// §OC-1.4 the Oceania dice replace the core dice: only their faces are
/// rolled; a nectar face gives either of its foods.
#[test]
fn oceania_dice() {
    let mut rng = SmallRng::seed_from_u64(3);
    for seed in 0..20 {
        let mut s = oc(seed);
        s.stack.push(Frame::RollFeeder);
        let o = engine::sample_chance(&s, &mut rng);
        engine::apply_chance(&mut s, o);
        assert!(FACES.iter().all(|f| s.feeder[*f as usize] == 0 || OCEANIA_DIE.contains(f)));
        assert_eq!(s.feeder[Face::Seed as usize] + s.feeder[Face::Fruit as usize], 0);
    }
    let d = engine::dice_distribution_for(5, &OCEANIA_DIE);
    assert_eq!(d.len(), 252);
    assert!((d.iter().map(|(_, p)| p).sum::<f64>() - 1.0).abs() < 1e-12);
    let mut s = oc(2);
    set_feeder(&mut s, &[Face::NectarFruit, Face::NectarSeed]);
    step(&mut s, FOOD);
    while matches!(top(&s), Frame::MatReset { .. }) {
        step(&mut s, Step::Stop);
    }
    let ls = steps(&s);
    for st in [
        Step::Die(Face::NectarFruit, Food::Nectar),
        Step::Die(Face::NectarFruit, Food::Fruit),
        Step::Die(Face::NectarSeed, Food::Nectar),
        Step::Die(Face::NectarSeed, Food::Seed),
    ] {
        assert!(ls.contains(&st), "{st:?} in {ls:?}");
    }
    // Distinct action ids.
    let mut ids: Vec<u16> = ls.iter().map(|s| s.index()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), ls.len());
}

/// §OC-1.6 a star (flightless) wingspan is wild: core predators tuck it.
#[test]
fn flightless_birds_are_wild() {
    let mut s = oc(4);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Great Horned Owl", 0); // wingspan < 100
    step(&mut s, FOOD);
    let mut r = SmallRng::seed_from_u64(1);
    while !matches!(top(&s), Frame::OfferBrown { .. }) {
        if engine::node(&s) == Node::Chance {
            let o = engine::sample_chance(&s, &mut r);
            engine::apply_chance(&mut s, o);
        } else {
            step(&mut s, Step::Stop);
        }
    }
    step(&mut s, Step::Yes);
    let emu = card("Emu");
    detach(&mut s, emu);
    s.deck.insert(emu);
    engine::apply_chance(&mut s, Outcome::Card(emu));
    assert!(s.tucked.contains(emu));
    // Bonus columns: both large and passerine for the wild wingspan.
    for b in BIRDS.iter().filter(|b| b.wingspan == 0) {
        assert!(b.has_bonus_flag(BonusFlag::LargeBirdSpecialist) && b.has_bonus_flag(BonusFlag::PasserineSpecialist), "{}", b.name);
    }
}

/// §OC-1.7 the player to your left is the next seat clockwise.
#[test]
fn left_and_right() {
    let s = oc(5);
    assert_eq!(power::neighbor(&s, Seat(0), true), Seat(1));
    assert_eq!(power::neighbor(&s, Seat(0), false), Seat(2));
    assert_eq!(power::neighbor(&s, Seat(2), true), Seat(0));
}

/// §OC-1.8 adjacency is orthogonal: left, right, and the birds on the same
/// spaces directly above or below (a sideways bird through both spaces).
#[test]
fn adjacency() {
    let mut s = oc(6);
    put(&mut s, 0, Habitat::Forest, "Hooded Warbler", 0);
    put(&mut s, 0, Habitat::Forest, "Blue Jay", 0);
    put_wide(&mut s, 0, Habitat::Grassland, "Wild Turkey", 0); // spaces 0 and 1
    put(&mut s, 0, Habitat::Grassland, "Killdeer", 0);
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0);
    let mut a = power::adjacent(&s.players[0], Habitat::Grassland, 0).to_vec();
    a.sort();
    assert_eq!(a, vec![(Habitat::Forest, 0), (Habitat::Forest, 1), (Habitat::Grassland, 1), (Habitat::Wetland, 0)]);
    let mut a = power::adjacent(&s.players[0], Habitat::Forest, 1).to_vec();
    a.sort();
    assert_eq!(a, vec![(Habitat::Forest, 0), (Habitat::Grassland, 0)]);
}

/// §OC-1.9 the bonus-card keywords added by OE p.4 are in the data; "honey"
/// and the "toe" in Mistletoebird do not count.
#[test]
fn bonus_keywords() {
    let flag = |n: &str, f: BonusFlag| bird(card(n)).has_bonus_flag(f);
    for n in ["Crimson Chat", "Orange-Footed Scrubfowl", "Pink-Eared Duck", "Rufous Owl", "Silvereye", "Sulphur-Crested Cockatoo", "Tawny Frogmouth"] {
        assert!(flag(n, BonusFlag::Photographer), "{n}");
    }
    for n in ["Lewin's Honeyeater", "New Holland Honeyeater"] {
        assert!(!flag(n, BonusFlag::Photographer), "{n}: honey is not a colour");
    }
    for n in ["Australasian Pipit", "Australian Raven", "Malleefowl", "New Holland Honeyeater", "North Island Brown Kiwi", "Pacific Black Duck", "Plains-Wanderer", "White-Bellied Sea-Eagle", "Orange-Footed Scrubfowl", "Southern Cassowary", "South Island Robin"] {
        assert!(flag(n, BonusFlag::Cartographer), "{n}");
    }
    for n in ["Pink-Eared Duck", "Orange-Footed Scrubfowl", "Grey-Headed Mannikin"] {
        assert!(flag(n, BonusFlag::Anatomist), "{n}");
    }
    assert!(!flag("Mistletoebird", BonusFlag::Anatomist));
}

/// §OC-1.10 Oceania power colours, and every bird of the set is encoded.
#[test]
fn oceania_colours() {
    let count = |c: PowerColor| BIRDS.iter().filter(|b| b.set == Set::Oceania && b.color == c).count();
    assert_eq!(count(PowerColor::Brown) + count(PowerColor::White) + count(PowerColor::Pink) + count(PowerColor::Yellow), 95);
    assert_eq!(count(PowerColor::Yellow), 16);
    assert_eq!(count(PowerColor::Pink), 5);
}

/// §OC-2.1 nectar is wild when paying a bird's cost; spent nectar goes to the
/// spent space of the row the bird is played in (§OC-2.3).
#[test]
fn nectar_pays_bird_costs() {
    let mut s = oc(7);
    let p = s.active.0 as usize;
    s.players[p].food = [0, 0, 0, 0, 0, 2];
    let c = give(&mut s, p as u8, "Anhinga"); // 2 fish
    assert!(steps(&s).contains(&Step::Card(c)));
    step(&mut s, Step::Card(c));
    step(&mut s, Step::Habitat(Habitat::Wetland));
    assert_eq!(steps(&s), vec![Step::Food(Food::Nectar)]);
    step(&mut s, Step::Food(Food::Nectar));
    step(&mut s, Step::Food(Food::Nectar));
    assert_eq!(s.players[p].spent_nectar, [0, 0, 2]);
    assert_eq!(s.players[p].birds_in(Habitat::Wetland), 1);
    // A nectar cost: nectar, or 2 other tokens (never 2 nectar).
    let mut s = oc(7);
    let p = s.active.0 as usize;
    s.players[p].food = [0, 2, 0, 0, 0, 0];
    let c = give(&mut s, p as u8, "New Holland Honeyeater");
    assert!(steps(&s).contains(&Step::Card(c)), "2-for-1 makes nectar");
    step(&mut s, Step::Card(c));
    step(&mut s, Step::Habitat(Habitat::Grassland));
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Food(Food::Seed));
    assert_eq!(s.players[p].spent_nectar, [0; 3], "no nectar token was spent");
}

/// §OC-2.2 unspent nectar is discarded at the end of each round (spent and
/// cached nectar stay).
#[test]
fn nectar_discarded_at_round_end() {
    let mut s = oc(8);
    s.players[0].food[Food::Nectar as usize] = 3;
    s.players[0].spent_nectar = [1, 0, 0];
    round_end(&mut s, 0);
    chances(&mut s);
    assert_eq!(nectar(&s, 0), 0);
    assert_eq!(s.players[0].spent_nectar, [1, 0, 0]);
}

/// §OC-2.3 nectar spent on a mat upgrade goes to that row's spent space;
/// §OC-2.5 named-food powers never take nectar, the wild icon always does.
#[test]
fn nectar_spent_spaces_and_wild() {
    let mut s = oc(9);
    let p = s.active.0 as usize;
    // Wetland column 0: discard an egg or a nectar for 1 more card.
    s.players[p].food = [0, 0, 0, 0, 0, 1];
    step(&mut s, DRAW);
    step(&mut s, Step::Deck);
    chances(&mut s);
    assert!(matches!(top(&s), Frame::CardBonus { .. }));
    assert!(steps(&s).contains(&Step::Food(Food::Nectar)));
    step(&mut s, Step::Food(Food::Nectar));
    assert_eq!(s.players[p].spent_nectar, [0, 0, 1]);
    // Canada Goose: discard 1 [seed]; nectar is not wild for it.
    let mut s = oc(9);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Canada Goose", 0);
    s.players[p as usize].food = [0, 0, 0, 0, 0, 3];
    assert!(!power::brown_usable(&s, Seat(p), Habitat::Wetland, 0));
    // American Crow's wild food may be nectar.
    put(&mut s, p, Habitat::Forest, "American Crow", 0);
    put(&mut s, p, Habitat::Forest, "Blue Jay", 1);
    s.stack.push(Frame::Power(PFrame::GainChoice { p: Seat(p), left: 1, mask: wingspan::data::powers::ANY_FOOD, min: 0 }));
    assert!(steps(&s).contains(&Step::Food(Food::Nectar)));
}

/// §OC-2.4 game end: 5 points for most spent nectar in a habitat, 2 for
/// second; ties share; at least 1 nectar to score.
#[test]
fn nectar_majorities() {
    let mut s = oc(10);
    s.players[0].spent_nectar = [3, 1, 0];
    s.players[1].spent_nectar = [3, 0, 0];
    s.players[2].spent_nectar = [1, 0, 0];
    let pts = score::nectar_points(&s);
    // Forest: tie for 1st (5+2)/2 = 3 each, nobody 2nd... the third player is 3rd: 0.
    // Grassland: player 0 alone: 5.
    assert_eq!(&pts[..3], &[3 + 5, 3, 0]);
    assert_eq!(score::breakdown(&s, Seat(0)).nectar, 8);
    let core = to_first_turn(3, 1);
    assert_eq!(score::breakdown(&core, Seat(0)).nectar, 0);
}

/// §OC-1.5 / §OC-3.1 the Oceania mat replaces the core one: gains per column
/// and the bonus conversions.
#[test]
fn oceania_mat() {
    for birds in 0..=5usize {
        let mut s = oc(11);
        let p = s.active.0;
        let fillers = ["Hooded Warbler", "Blue Jay", "Acorn Woodpecker", "Black-Capped Chickadee", "Red-Eyed Vireo"];
        for f in &fillers[..birds] {
            if wingspan::data::bird_by_name(f).is_some() {
                put(&mut s, p, Habitat::Forest, f, 0);
            } else {
                put(&mut s, p, Habitat::Forest, "Prothonotary Warbler", 0);
            }
        }
        step(&mut s, FOOD);
        let reset = matches!(top(&s), Frame::MatReset { .. });
        assert_eq!(reset, birds == 1 || birds == 3, "{birds}");
        if reset {
            step(&mut s, Step::Stop);
        }
        match top(&s) {
            Frame::TakeDice { left, .. } => assert_eq!(left, OC_MAT_GAIN[birds]),
            f => panic!("{f:?}"),
        }
        let below: Vec<Frame> = s.stack.iter().copied().collect();
        let bonus = matches!(below[below.len() - 2], Frame::FoodBonus { .. });
        assert_eq!(bonus, [true, false, true, true, true, false][birds], "{birds}");
    }
    // Grassland column 3: two card-or-food conversions.
    let mut s = oc(12);
    let p = s.active.0;
    for f in ["Wild Turkey", "Killdeer", "Bobolink"] {
        put(&mut s, p, Habitat::Grassland, f, 0);
    }
    put(&mut s, p, Habitat::Forest, "Blue Jay", 0);
    step(&mut s, EGGS);
    for _ in 0..2 {
        step(&mut s, Step::Slot(Habitat::Forest, 0));
    }
    assert!(matches!(top(&s), Frame::EggBonus2 { left: 2, .. }));
    let c = s.players[p as usize].hand.iter().next().unwrap();
    s.players[p as usize].food[Food::Nectar as usize] = 1;
    step(&mut s, Step::Card(c));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    // The second payment cannot come before the first (canonical order).
    assert!(!steps(&s).contains(&Step::Food(Food::Nectar)));
    let c2 = s.players[p as usize].hand.iter().find(|d| d.0 > c.0);
    if let Some(c2) = c2 {
        step(&mut s, Step::Card(c2));
        step(&mut s, Step::Slot(Habitat::Grassland, 1));
        assert_eq!(s.players[p as usize].total_eggs(), 4);
    }
}

/// §OC-3.2 the reset action: forest rerolls the feeder, wetland resets the
/// tray, before gaining; §OC-3.3 paying to reset a uniform feeder is pruned.
#[test]
fn mat_reset_action() {
    let mut s = oc(13);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Blue Jay", 0);
    set_feeder(&mut s, &[Face::Fish, Face::Rodent]);
    s.players[p as usize].food = [0, 0, 0, 0, 0, 1];
    step(&mut s, FOOD);
    assert_eq!(steps(&s), vec![Step::Food(Food::Nectar), Step::Stop]);
    step(&mut s, Step::Food(Food::Nectar));
    assert!(matches!(top(&s), Frame::RollFeeder));
    assert_eq!(s.players[p as usize].spent_nectar, [1, 0, 0]);
    // Uniform feeder: the free reset is better; no paid reset.
    let mut s = oc(13);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Blue Jay", 0);
    set_feeder(&mut s, &[Face::Fish, Face::Fish]);
    step(&mut s, FOOD);
    assert_eq!(steps(&s), vec![Step::Stop]);
    // Wetland: the tray is discarded and refilled.
    let mut s = oc(13);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Mallard", 0);
    s.players[p as usize].food = [1, 0, 0, 0, 0, 0];
    let tray: Vec<CardId> = s.tray_cards().collect();
    step(&mut s, DRAW);
    step(&mut s, Step::Food(Food::Invertebrate));
    assert!(tray.iter().all(|c| s.discard.contains(*c)));
    assert!(matches!(top(&s), Frame::DrawDeck { dest: DrawDest::Tray(_) }));
}

/// §OC-4.1 the end of the round: round-end powers, nectar discarded, goal
/// scored, cubes removed, tray replaced; after round 4 the game-end powers
/// (§OC-4.2) run, clockwise from round 4's first player, after the goal.
#[test]
fn game_end_order() {
    let mut s = oc(14);
    s.round = 3;
    s.goals[3] = Goal::EggsIn(Habitat::Forest);
    put(&mut s, 1, Habitat::Wetland, "Spotless Crake", 0);
    put(&mut s, 1, Habitat::Forest, "Blue Jay", 0);
    put(&mut s, 2, Habitat::Forest, "Malleefowl", 0);
    put(&mut s, 0, Habitat::Forest, "Hooded Warbler", 1);
    s.players[1].food[Food::Nectar as usize] = 2;
    round_end(&mut s, 2);
    chances(&mut s);
    assert_eq!(nectar(&s, 1), 0);
    // Goal scored with the eggs before any game-end egg.
    assert_eq!(s.players[0].goal_points[3], 7);
    assert_eq!(s.players[1].goal_points[3], 0);
    assert!(matches!(top(&s), Frame::YellowPick { p: Seat(2), .. }), "{:?}", top(&s));
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert!(matches!(top(&s), Frame::YellowPick { p: Seat(1), .. }));
    step(&mut s, Step::Stop);
    assert_eq!(engine::node(&s), Node::Terminal);
    assert!(s.over);
}

/// §OC-4.3 game-end powers trigger no pink powers: Australasian Pipit's
/// tucks do not open another player's European Goldfinch.
#[test]
fn game_end_no_pinks() {
    let mut s = to_first_turn_cfg(Config::with_sets(3, &[Set::European, Set::Oceania]), 15);
    s.round = 3;
    put(&mut s, 0, Habitat::Grassland, "Australasian Pipit", 0);
    put(&mut s, 1, Habitat::Forest, "European Goldfinch", 0);
    round_end(&mut s, 0);
    chances(&mut s);
    assert!(s.round_end && s.game_end);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    chances(&mut s);
    assert_eq!(s.players[0].slot(Habitat::Grassland, 0).tucked, 1);
    assert_eq!(s.players[1].slot(Habitat::Forest, 0).tucked, 0, "no pink at the game end");
    assert!(s.over);
}

/// §OC-5.1 the Oceania goals.
#[test]
fn oceania_goals() {
    let mut s = oc(16);
    put(&mut s, 0, Habitat::Forest, "Grey Warbler", 0); // 1 pt, beak right, inv+seed+fruit "/"
    put(&mut s, 0, Habitat::Forest, "Kākāpō", 0); // 4 pts, beak none, seed + fruit
    put(&mut s, 0, Habitat::Wetland, "Common Loon", 0); // both beaks
    let pl = &s.players[0];
    assert_eq!(score::goal_count(pl, Goal::BirdsWorthAtMost3), 1);
    assert_eq!(score::goal_count(pl, Goal::BeakRight), 2);
    assert_eq!(score::goal_count(pl, Goal::BeakLeft), 1);
    let fs = wingspan::data::powers::FRUIT | wingspan::data::powers::SEED;
    // Grey Warbler's "/" cost counts once; Kākāpō seed + fruit = 2.
    let loon = score::food_icons(&bird(card("Common Loon")).cost, fs);
    assert_eq!(score::goal_count(pl, Goal::FoodInCost(fs)), 1 + 2 + loon);
    s.players[0].cubes_on = [3, 1, 0, 0];
    assert_eq!(score::goal_count(&s.players[0], Goal::CubesOnPlayBird), 3);
    // No goal: nobody scores, and later rounds have one more turn.
    s.goals[1] = Goal::NoGoal;
    assert_eq!(score::goal_points(&s, 1), [0; MAX_PLAYERS]);
    assert_eq!(engine::turns_in_round(&s, 1), 7);
    assert_eq!(engine::turns_in_round(&s, 2), 7);
    assert_eq!(engine::turns_in_round(&s, 3), 6);
}

/// §OC-5.2 a counts-double bird counts 2 for the bird-counting Oceania
/// goals; blue scoring is 1 per item, max 5.
#[test]
fn oceania_goals_double_and_blue() {
    let mut s = to_first_turn_cfg(Config::with_sets(3, &[Set::European, Set::Oceania]), 17);
    put(&mut s, 0, Habitat::Wetland, "Cetti's Warbler", 0);
    let pts = bird(card("Cetti's Warbler")).points;
    let want = if pts <= 3 { 2 } else { 0 };
    assert_eq!(score::goal_count(&s.players[0], Goal::BirdsWorthAtMost3), want);
    s.cfg.goal_side = GoalSide::Blue;
    s.goals[0] = Goal::CubesOnPlayBird;
    s.players[1].cubes_on = [6, 0, 0, 0];
    assert_eq!(score::goal_points(&s, 0)[1], 5);
}

/// §OC-6.1 Data Analysts: the longest run of consecutive birds in the row
/// with ascending or descending wingspans (equal allowed, star wild).
#[test]
fn data_analysts() {
    assert_eq!(score::longest_monotone_run(&[10, 20, 30, 25, 40]), 3);
    assert_eq!(score::longest_monotone_run(&[50, 40, 40, 10]), 4);
    assert_eq!(score::longest_monotone_run(&[10, 0, 5, 30, 20]), 2 + 1);
    assert_eq!(score::longest_monotone_run(&[10, 0, 20, 30, 40]), 5);
    let mut s = oc(18);
    for n in ["Grey Warbler", "Red-Capped Robin", "Kākāpō", "Hooded Warbler"] {
        put(&mut s, 0, Habitat::Forest, n, 0); // 16, 17, star, 18
    }
    let b = bonus_id("Forest Data Analyst");
    assert_eq!(score::bonus_count(&s.players[0], b), 4);
    assert_eq!(BONUS_CARDS[b.0 as usize].vp.score(4), 5);
    assert_eq!(BONUS_CARDS[b.0 as usize].vp.score(5), 8);
    assert_eq!(BONUS_CARDS[b.0 as usize].vp.score(2), 0);
}

/// §OC-6.2 Mechanical Engineer: sets of the 4 nest types, a star in one set.
#[test]
fn mechanical_engineer() {
    let mut s = oc(19);
    // cavity, platform, two stars: one set.
    for n in ["Budgerigar", "Osprey", "Grey Warbler", "Kākāpō"] {
        let h = HABITATS.into_iter().find(|&h| s.players[0].birds_in(h) < 5).unwrap();
        put(&mut s, 0, h, n, 0);
    }
    let b = bonus_id("Mechanical Engineer");
    // Kākāpō is a ground nest: cavity, platform, star, ground -> needs a bowl: the star.
    assert_eq!(score::bonus_count(&s.players[0], b), 1);
    assert_eq!(BONUS_CARDS[b.0 as usize].vp.score(1), 3);
    assert_eq!(BONUS_CARDS[b.0 as usize].vp.score(2), 8);
    assert_eq!(bird(card("Grey Warbler")).nest, Nest::Wild);
}

/// §OC-6.3 Site Selection Expert: 1 point per column with a matching pair,
/// 3 with a trio; a star counts once per column.
#[test]
fn site_selection_expert() {
    let mut s = oc(20);
    put(&mut s, 0, Habitat::Forest, "Budgerigar", 0); // cavity
    put(&mut s, 0, Habitat::Grassland, "Grey Warbler", 0); // star
    put(&mut s, 0, Habitat::Wetland, "Pacific Black Duck", 0); // cavity -> trio
    put(&mut s, 0, Habitat::Forest, "Osprey", 0); // platform
    put(&mut s, 0, Habitat::Grassland, "Hooded Warbler", 0); // bowl -> no pair
    let b = bonus_id("Site Selection Expert");
    assert_eq!(score::bonus_count(&s.players[0], b), 3);
    put(&mut s, 0, Habitat::Wetland, "Willie-Wagtail", 0); // bowl: column 1 pair
    assert_eq!(score::bonus_count(&s.players[0], b), 4);
}

/// §OC-8.2 a core-only game is unchanged by the Oceania code: no nectar, no
/// Oceania frames, core dice and mat.
#[test]
fn core_unchanged() {
    let mut rng = SmallRng::seed_from_u64(1);
    for seed in 0..10 {
        let mut s = engine::new_game(Config::core(3));
        loop {
            invariants::validate(&s).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
            assert!(!matches!(
                s.stack.top(),
                Some(Frame::MatReset { .. } | Frame::EggBonus2 { .. } | Frame::YellowPick { .. })
            ));
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
        assert!(s.players.iter().all(|p| p.food[Food::Nectar as usize] == 0));
    }
}


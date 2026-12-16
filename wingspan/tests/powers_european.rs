//! Per-bird power tests for the European expansion (RULES-EUROPEAN §EU-7).
//! Every European bird is named in some test here, and each family test runs
//! the power through a real turn (or a real round end, for teal powers).
//! tools/status.py counts the names for the "power test" bar.

mod common;
use common::*;
use rand::rngs::SmallRng;
use rand::SeedableRng;
use wingspan::data::{bird, Goal, BIRDS};
use wingspan::engine::{self, Node};
use wingspan::frame::{DrawDest, DrawTo, Frame, Outcome, PlaySrc, Step};
use wingspan::ids::*;
use wingspan::power::PFrame;
use wingspan::score;
use wingspan::state::*;

/// A 3-player European game at its first turn. The goals are fixed to core
/// tiles so that no "birds with no eggs" or "food in supply" goal turns on the
/// E17 / E4 choices by chance; tests of those set the goal themselves.
fn eu(seed: u64) -> GameState {
    let mut s = to_first_turn_eu(3, seed);
    s.goals = NEUTRAL_GOALS;
    s
}

const NEUTRAL_GOALS: [Goal; 4] =
    [Goal::BirdsIn(Habitat::Forest), Goal::BirdsIn(Habitat::Grassland), Goal::BirdsIn(Habitat::Wetland), Goal::TotalBirds];

fn home(name: &str) -> Habitat {
    let b = bird(card(name));
    *HABITATS.iter().find(|&&h| b.lives_in(h)).unwrap()
}

fn action_for(h: Habitat) -> Step {
    match h {
        Habitat::Forest => FOOD,
        Habitat::Grassland => EGGS,
        Habitat::Wetland => DRAW,
    }
}

fn rng() -> SmallRng {
    SmallRng::seed_from_u64(99)
}

fn chance(s: &mut GameState) {
    let o = engine::sample_chance(s, &mut rng());
    engine::apply_chance(s, o);
}

/// Resolve chance and decline every optional step until `pred` holds.
fn drive_until(s: &mut GameState, pred: impl Fn(&GameState) -> bool) {
    let mut r = rng();
    for _ in 0..300 {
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
                let st = if ls.contains(&Step::Stop) {
                    Step::Stop
                } else if ls.contains(&Step::No) {
                    Step::No
                } else {
                    panic!("no way to decline at {:?}: {ls:?}", top(s))
                };
                step(s, st);
            }
            Node::Terminal => panic!("game over"),
        }
    }
    panic!("condition never reached; top {:?}", top(s));
}

fn is_offer(s: &GameState) -> bool {
    matches!(top(s), Frame::OfferBrown { .. })
}

fn turn_over(s: &GameState) -> bool {
    matches!(top(s), Frame::ChooseAction | Frame::EndTurn | Frame::DrawDeck { dest: DrawDest::Tray(_) })
}

/// A European game where the active player has `name` alone in its home habitat.
fn at_offer(name: &str, seed: u64) -> (GameState, u8, Habitat) {
    let mut s = eu(seed);
    let p = s.active.0;
    let h = home(name);
    put(&mut s, p, h, name, 0);
    (s, p, h)
}

/// Take the habitat's action, decline everything before the brown offer, say yes.
fn activate(s: &mut GameState, h: Habitat) {
    step(s, action_for(h));
    drive_until(s, is_offer);
    step(s, Step::Yes);
}

/// Take the habitat's action; is a brown power offered?
fn offered(s: &mut GameState, h: Habitat) -> bool {
    step(s, action_for(h));
    drive_until(s, |s| is_offer(s) || turn_over(s));
    is_offer(s)
}

fn food(s: &GameState, p: u8) -> [u8; N_FOOD] {
    s.players[p as usize].food
}

fn seat_after(s: &GameState, p: u8) -> u8 {
    (p + 1) % s.n()
}

/// Give `p` exactly the food to pay `name`'s printed cost (wild as seed,
/// "/" as the first listed food).
fn afford(s: &mut GameState, p: u8, name: &str) {
    let c = bird(card(name)).cost;
    let f = &mut s.players[p as usize].food;
    if c.either {
        let i = (0..N_FOOD).find(|&i| c.food[i] > 0).unwrap();
        f[i] += 1;
    } else {
        for i in 0..N_FOOD {
            f[i] += c.food[i];
        }
        f[Food::Seed as usize] += c.wild;
    }
}

/// Pay through a bird play (habitat `h`, first legal egg/food choices) until
/// the bird is on the mat.
fn pay_through(s: &mut GameState, h: Habitat) {
    loop {
        match top(s) {
            Frame::PlayHabitat { .. } => step(s, Step::Habitat(h)),
            Frame::PlayEggs { .. } | Frame::PlayFood { .. } => {
                let st = steps(s)[0];
                step(s, st);
            }
            Frame::PlayCards { .. } => step(s, Step::Stop),
            // E4: keep paying [seed] from the supply first.
            Frame::Power(PFrame::SeedSource { .. }) => step(s, Step::No),
            _ => return,
        }
    }
}

/// Play `name` from hand into `h` with the play-a-bird action.
fn play(s: &mut GameState, p: u8, name: &str, h: Habitat) {
    let c = give(s, p, name);
    afford(s, p, name);
    step(s, Step::Card(c));
    pay_through(s, h);
}

/// Jump to the end of the round with `first` as the round's first player.
fn round_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.first = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
}

fn teal_pick(s: &GameState) -> Option<Seat> {
    match top(s) {
        Frame::TealPick { p, .. } => Some(p),
        _ => None,
    }
}

fn slot_of(s: &GameState, p: u8, name: &str) -> (Habitat, u8) {
    let c = card(name);
    for (h, col, sl) in s.players[p as usize].birds() {
        if sl.bird == c.0 {
            return (h, col as u8);
        }
    }
    panic!("{name} not on the mat");
}

fn set_hand(s: &mut GameState, p: u8, names: &[&str]) -> Vec<CardId> {
    clear_hand(s, p);
    names.iter().map(|n| give(s, p, n)).collect()
}

// ---------------------------------------------------------------------------
// §EU-7.3 food
// ---------------------------------------------------------------------------

/// §EU-3.2 Coal Tit family: gain 1 [seed] from the supply and cache it; that
/// seed may be spent at any time, e.g. to play a bird.
#[test]
fn cache_spendable_seed() {
    for name in ["Coal Tit", "Eurasian Nuthatch"] {
        let (mut s, p, h) = at_offer(name, 1);
        let before = food(&s, p);
        activate(&mut s, h);
        assert_eq!(s.players[p as usize].slot(h, 0).cached[Food::Seed as usize], 1, "{name}");
        assert_eq!(food(&s, p), before, "{name}: cached, not in the supply");

        // Spend it: a 2-seed bird with 1 seed in the supply and 1 cached.
        let (mut s, p, h) = at_offer(name, 2);
        s.players[p as usize].mat[h as usize][0].cached[Food::Seed as usize] = 1;
        s.players[p as usize].food = [0, 1, 0, 0, 0, 0];
        let goose = set_hand(&mut s, p, &["Canada Goose"])[0];
        assert!(steps(&s).contains(&Step::Card(goose)), "{name}: cached seed makes the goose affordable");
        step(&mut s, Step::Card(goose));
        pay_through(&mut s, Habitat::Grassland);
        let pl = &s.players[p as usize];
        assert_eq!(pl.slot(h, 0).cached[Food::Seed as usize], 0, "{name}: cache spent");
        assert_eq!(pl.food[Food::Seed as usize], 0);
        assert_eq!(pl.birds_in(Habitat::Grassland), 1);
    }
}

/// §5.18 / §EU-7.3 Black Woodpecker gains every [invertebrate] (dual dice too).
#[test]
fn black_woodpecker_gains_all_invertebrates() {
    let (mut s, p, h) = at_offer("Black Woodpecker", 3);
    set_feeder(&mut s, &[Face::Invertebrate, Face::Invertebrate, Face::InvertebrateSeed, Face::Fish, Face::Seed]);
    let before = food(&s, p)[Food::Invertebrate as usize];
    step(&mut s, action_for(h));
    // Take the fish with the action, then use the power.
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    drive_until(&mut s, is_offer);
    step(&mut s, Step::Yes);
    assert_eq!(food(&s, p)[Food::Invertebrate as usize], before + 3);
    assert_eq!(s.feeder_count(), 1);
}

/// §EU-3.6 reset, then gain 1 die whose food is in the mask (dual counts).
#[test]
fn reset_then_gain() {
    let cases: [(&str, &[Food]); 4] = [
        ("Bullfinch", &[Food::Seed, Food::Fruit]),
        ("Hawfinch", &[Food::Seed]),
        ("European Bee-Eater", &[Food::Invertebrate]),
        ("Great Tit", &[Food::Invertebrate, Food::Seed, Food::Fish, Food::Fruit, Food::Rodent]),
    ];
    for (name, foods) in cases {
        let (mut s, p, h) = at_offer(name, 4);
        activate(&mut s, h);
        assert!(matches!(top(&s), Frame::RollFeeder), "{name}: the reset rolls all 5 dice");
        engine::apply_chance(&mut s, Outcome::Dice([1, 1, 1, 1, 1, 0, 0, 0]));
        let ls = steps(&s);
        for fd in CORE_FOODS {
            let off = ls.iter().any(|st| matches!(st, Step::Die(_, f) if *f == fd));
            assert_eq!(off, foods.contains(&fd), "{name} {fd:?}");
        }
        let before = food(&s, p);
        let st = ls[0];
        step(&mut s, st);
        assert_eq!(food(&s, p).iter().sum::<u8>(), before.iter().sum::<u8>() + 1, "{name}");
    }
}

/// §EU-7.3 Parrot Crossbill: remove any die, then gain [seed] from the supply.
#[test]
fn parrot_crossbill_removes_a_die() {
    let (mut s, p, h) = at_offer("Parrot Crossbill", 5);
    set_feeder(&mut s, &[Face::Fish, Face::Fruit, Face::Rodent]);
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::Power(PFrame::RemoveDie { .. })));
    let seed = food(&s, p)[Food::Seed as usize];
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert_eq!(s.feeder, [0, 0, 1, 1, 0, 0, 0, 0], "the rodent die left the feeder");
    assert_eq!(food(&s, p)[Food::Seed as usize], seed + 1);
    assert_eq!(food(&s, p)[Food::Rodent as usize], 0, "the removed die gives nothing");
}

/// §EU-3.1 steal from another player's supply; the victim then gains 1 die of
/// their choice and may decline it (Q11).
#[test]
fn steal_family() {
    let cases = [
        ("Black-Headed Gull", Food::Fish, false),
        ("Common Kingfisher", Food::Fish, true),
        ("Eurasian Jay", Food::Seed, true),
        ("Red-Backed Shrike", Food::Invertebrate, true),
        ("Little Owl", Food::Rodent, true),
    ];
    for (name, fd, cache) in cases {
        let (mut s, p, h) = at_offer(name, 6);
        let q = seat_after(&s, p);
        s.players[q as usize].food = [1, 1, 1, 1, 1, 0];
        set_feeder(&mut s, &[Face::Fruit, Face::Seed, Face::Fish, Face::Rodent, Face::Invertebrate]);
        activate(&mut s, h);
        assert_eq!(steps(&s), vec![Step::Seat(Seat(q))], "{name}: only a player with that food");
        step(&mut s, Step::Seat(Seat(q)));
        if !cache {
            // "Steal 1 [wild]": the stealer picks the food.
            assert!(matches!(top(&s), Frame::Power(PFrame::StealFood { .. })), "{name}");
            step(&mut s, Step::Food(fd));
        }
        assert_eq!(s.players[q as usize].food[fd as usize], 0, "{name}");
        let sl = s.players[p as usize].slot(h, 0);
        assert_eq!(sl.cached[fd as usize], cache as u8, "{name}");
        assert_eq!(food(&s, p)[fd as usize], !cache as u8, "{name}");
        assert!(matches!(top(&s), Frame::Power(PFrame::FeederGain { p: Seat(x), decline: true, .. }) if x == q), "{name}");
        assert!(steps(&s).contains(&Step::Stop), "{name}: the victim may decline");
        step(&mut s, Step::Die(Face::Fruit, Food::Fruit));
        assert_eq!(s.players[q as usize].food[Food::Fruit as usize], 2, "{name}");
    }
}

/// §EU-3.3 European Robin: a food type gained earlier this turn.
#[test]
fn european_robin() {
    let (mut s, p, h) = at_offer("European Robin", 7);
    set_feeder(&mut s, &[Face::Fish, Face::Fruit, Face::Rodent]);
    step(&mut s, action_for(h));
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    drive_until(&mut s, is_offer);
    step(&mut s, Step::Yes);
    assert_eq!(food(&s, p)[Food::Fish as usize], 2, "only fish was gained: gained again");

    let (mut s, _, h) = at_offer("European Robin", 7);
    assert!(!offered(&mut s, h), "nothing gained this turn: unusable");
}

/// §EU-7.3 Bluethroat family: choose a food; every player gains it.
#[test]
fn all_gain_chosen_food() {
    for name in ["Bluethroat", "Common Nightingale"] {
        let (mut s, _, h) = at_offer(name, 8);
        let before: Vec<u8> = (0..3).map(|q| s.players[q].food[Food::Fruit as usize]).collect();
        activate(&mut s, h);
        assert_eq!(steps(&s).len(), 5, "{name}: any of the five foods");
        step(&mut s, Step::Food(Food::Fruit));
        for q in 0..3 {
            assert_eq!(s.players[q].food[Food::Fruit as usize], before[q] + 1, "{name}");
        }
    }
}

/// §EU-7.3 White-Backed Woodpecker: gain any 1 die.
#[test]
fn white_backed_woodpecker() {
    let (mut s, p, h) = at_offer("White-Backed Woodpecker", 9);
    set_feeder(&mut s, &[Face::Fish, Face::Rodent, Face::Seed]);
    activate(&mut s, h);
    assert_eq!(steps(&s).len(), 3);
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert_eq!(food(&s, p)[Food::Rodent as usize], 1);
}

/// §EU-7.3 Eurasian Nutcracker: 1-5 forest birds, 1 [seed] from the supply each.
#[test]
fn eurasian_nutcracker() {
    let (mut s, p, h) = at_offer("Eurasian Nutcracker", 10);
    put(&mut s, p, Habitat::Forest, "Hooded Warbler", 0);
    s.players[p as usize].food[Food::Seed as usize] = 2;
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Slot(h, 0), Step::Slot(h, 1)], "at least one bird");
    step(&mut s, Step::Slot(h, 0));
    assert!(steps(&s).contains(&Step::Stop));
    step(&mut s, Step::Slot(h, 1));
    let pl = &s.players[p as usize];
    assert_eq!((pl.slot(h, 0).cached[1], pl.slot(h, 1).cached[1], pl.food[1]), (1, 1, 0));
}

/// §EU-2.1 / §EU-7.3 European Honey Buzzard: at round end, reset, then gain
/// every [invertebrate] showing (dual dice too).
#[test]
fn honey_buzzard_round_end() {
    let mut s = eu(11);
    put(&mut s, 0, Habitat::Forest, "European Honey Buzzard", 0);
    round_end(&mut s, 0);
    assert_eq!(teal_pick(&s), Some(Seat(0)));
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert!(matches!(top(&s), Frame::RollFeeder));
    let before = food(&s, 0)[0];
    engine::apply_chance(&mut s, Outcome::Dice([2, 0, 2, 0, 0, 1, 0, 0]));
    assert_eq!(food(&s, 0)[0], before + 3);
}

/// §EU-7.3 Carrion Crow family: [rodent] per predator of any one player.
#[test]
fn cache_per_predator() {
    for name in ["Carrion Crow", "Griffon Vulture"] {
        let mut s = eu(12);
        let h = home(name);
        put(&mut s, 0, h, name, 0);
        put(&mut s, 1, Habitat::Forest, "Barred Owl", 0);
        put(&mut s, 1, Habitat::Grassland, "Golden Eagle", 0);
        round_end(&mut s, 0);
        step(&mut s, Step::Slot(h, 0));
        assert_eq!(s.players[0].slot(h, 0).cached[Food::Rodent as usize], 2, "{name}: the best player (2 predators)");
    }
}

/// §EU-7.3 Eurasian Magpie: food per cube on another player's grassland,
/// cached as [seed] on a spendable-cache bird when there is one.
#[test]
fn eurasian_magpie() {
    let mut s = eu(13);
    put(&mut s, 0, Habitat::Grassland, "Eurasian Magpie", 0);
    s.players[1].cubes_on[2] = 3;
    s.players[2].cubes_on[2] = 1;
    round_end(&mut s, 0);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(s.players[0].slot(Habitat::Grassland, 0).cached_total(), 3);

    let mut s = eu(13);
    put(&mut s, 0, Habitat::Grassland, "Eurasian Magpie", 0);
    put(&mut s, 0, Habitat::Forest, "Coal Tit", 0);
    s.players[1].cubes_on[2] = 2;
    round_end(&mut s, 0);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(s.players[0].slot(Habitat::Forest, 0).cached[Food::Seed as usize], 2);
}

/// §EU-3.4 Eurasian Tree Sparrow family: triggered by the gain-food action,
/// the die is taken at the end of that player's turn.
#[test]
fn food_action_pink_at_end_of_turn() {
    let cases: [(&str, &[Food]); 2] =
        [("Eurasian Tree Sparrow", &[Food::Seed]), ("Eurasian Golden Oriole", &[Food::Invertebrate, Food::Fruit])];
    for (name, foods) in cases {
        let mut s = eu(14);
        let p = s.active.0;
        let q = seat_after(&s, p);
        put(&mut s, q, Habitat::Forest, name, 0);
        set_feeder(&mut s, &[Face::Seed, Face::Fruit, Face::Invertebrate, Face::Fish, Face::Fish]);
        step(&mut s, FOOD);
        step(&mut s, Step::Die(Face::Fish, Food::Fish));
        assert!(matches!(top(&s), Frame::Power(PFrame::OfferPink { q: Seat(x), .. }) if x == q), "{name}: {:?}", top(&s));
        step(&mut s, Step::Yes);
        // Nothing else happens this turn: the die is taken as the turn ends.
        assert!(matches!(top(&s), Frame::Power(PFrame::FeederGain { p: Seat(x), .. }) if x == q), "{name}: {:?}", top(&s));
        let below: Vec<Frame> = s.stack.iter().copied().collect();
        assert!(matches!(below[below.len() - 2], Frame::EndTurn), "{name}: at the end of the turn");
        for st in steps(&s) {
            if let Step::Die(_, f) = st {
                assert!(foods.contains(&f), "{name}: {f:?}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// §EU-7.4 eggs
// ---------------------------------------------------------------------------

/// §EU-2.2 Dunnock: an egg per action cube on another player's grassland.
#[test]
fn dunnock() {
    let mut s = eu(15);
    put(&mut s, 0, Habitat::Forest, "Dunnock", 0);
    s.players[2].cubes_on[2] = 2;
    round_end(&mut s, 0);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!(s.players[0].slot(Habitat::Forest, 0).eggs, 2);
}

/// §EU-7.4 Thekla's Lark: discard [seed] (a spendable cache counts) to lay 2 here.
#[test]
fn theklas_lark() {
    let (mut s, p, h) = at_offer("Thekla's Lark", 16);
    assert!(!offered(&mut s, h), "no seed: unusable");
    let (mut s, p2, h) = at_offer("Thekla's Lark", 16);
    s.players[p2 as usize].food[Food::Seed as usize] = 1;
    activate(&mut s, h);
    assert_eq!((s.players[p2 as usize].slot(h, 0).eggs, food(&s, p2)[1]), (2, 0));
    let _ = p;
}

/// §EU-7.4 Common Goldeneye: an egg here per other cavity (or star) bird.
#[test]
fn common_goldeneye() {
    let mut s = eu(17);
    put(&mut s, 0, Habitat::Forest, "Common Goldeneye", 0);
    put(&mut s, 0, Habitat::Forest, "Prothonotary Warbler", 0); // cavity
    put(&mut s, 0, Habitat::Grassland, "Barn Swallow", 0); // star
    put(&mut s, 0, Habitat::Grassland, "Wild Turkey", 0); // ground
    round_end(&mut s, 0);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!(s.players[0].slot(Habitat::Forest, 0).eggs, 2);
}

/// §EU-7.4 Common Cuckoo: on another player's lay-eggs action, lay on a bowl
/// or ground bird.
#[test]
fn common_cuckoo() {
    let mut s = eu(18);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Common Cuckoo", 0);
    put(&mut s, q, Habitat::Forest, "Hooded Warbler", 0); // bowl
    put(&mut s, q, Habitat::Wetland, "Prothonotary Warbler", 0); // cavity
    put(&mut s, q, Habitat::Grassland, "Wild Turkey", 0); // ground
    step(&mut s, EGGS);
    drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::OfferPink { .. })));
    step(&mut s, Step::Yes);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 1), Step::Slot(Habitat::Grassland, 0)]);
}

/// §EU-7.4 Lesser Whitethroat family: a habitat with no eggs; lay 1 on each
/// bird there, or on only some (ruling 20201203).
#[test]
fn lay_in_habitat_with_no_eggs() {
    for name in ["Lesser Whitethroat", "Black Redstart"] {
        let mut s = eu(19);
        put(&mut s, 0, Habitat::Grassland, name, 0);
        put(&mut s, 0, Habitat::Grassland, "Wild Turkey", 0);
        put(&mut s, 0, Habitat::Forest, "Hooded Warbler", 1);
        round_end(&mut s, 0);
        step(&mut s, Step::Slot(Habitat::Grassland, 0));
        assert_eq!(steps(&s), vec![Step::Habitat(Habitat::Grassland)], "{name}: forest has an egg, wetland no bird");
        step(&mut s, Step::Habitat(Habitat::Grassland));
        step(&mut s, Step::Slot(Habitat::Grassland, 1));
        step(&mut s, Step::Stop);
        let pl = &s.players[0];
        assert_eq!((pl.slot(Habitat::Grassland, 0).eggs, pl.slot(Habitat::Grassland, 1).eggs), (0, 1), "{name}");
    }
}

/// §EU-4.2 Red-Legged Partridge: an egg on each bird in its column (sideways
/// birds covering that column included).
#[test]
fn red_legged_partridge() {
    let (mut s, p, h) = at_offer("Red-Legged Partridge", 20);
    // Forest: a sideways bird covers columns 0-1; partridge is in grassland 1.
    put_wide(&mut s, p, Habitat::Forest, "Long-Tailed Tit", 0);
    s.players[p as usize].mat[h as usize][0] = MatSlot::EMPTY;
    s.players[p as usize].row_len[h as usize] = 0;
    put(&mut s, p, h, "Wild Turkey", 0);
    put(&mut s, p, h, "Red-Legged Partridge", 0);
    put(&mut s, p, Habitat::Wetland, "Trumpeter Swan", 0);
    activate(&mut s, h);
    let pl = &s.players[p as usize];
    assert_eq!(pl.slot(Habitat::Forest, 0).eggs, 1, "the sideways tit covers column 1");
    assert_eq!(pl.slot(h, 1).eggs, 1, "including this one");
    assert_eq!(pl.slot(h, 0).eggs, 0);
    assert_eq!(pl.slot(Habitat::Wetland, 0).eggs, 0, "column 0, not 1");
}

/// §5.13 / §EU-7.4 Eleonora's Falcon: a rodent among the outside dice lays an
/// egg here, and is a predator success.
#[test]
fn eleonoras_falcon() {
    let (mut s, p, h) = at_offer("Eleonora's Falcon", 21);
    set_feeder(&mut s, &[Face::Fish, Face::Fish, Face::Fish]);
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::RollOutside { .. }));
    engine::apply_chance(&mut s, Outcome::Flag(true));
    assert_eq!(s.players[p as usize].slot(h, 0).eggs, 1);
}

// ---------------------------------------------------------------------------
// §EU-7.5 cards
// ---------------------------------------------------------------------------

/// §EU-7.5 refresh the tray, then take 1 of the new cards.
#[test]
fn tray_refresh() {
    for name in ["Black-Throated Diver", "White-Throated Dipper", "White Stork"] {
        let (mut s, p, h) = at_offer(name, 22);
        let old: Vec<CardId> = s.tray_cards().collect();
        activate(&mut s, h);
        for c in &old {
            assert!(s.discard.contains(*c), "{name}: old tray discarded");
        }
        while matches!(top(&s), Frame::DrawDeck { .. }) {
            chance(&mut s);
        }
        let new: Vec<Step> = s.tray_cards().map(Step::Card).collect();
        assert_eq!(steps(&s), new, "{name}: take one of the new cards");
        let hand = s.players[p as usize].hand.len();
        step(&mut s, new[0]);
        assert_eq!(s.players[p as usize].hand.len(), hand + 1, "{name}");
    }
}

/// §EU-7.5 take a tray card that can live in the named habitat.
#[test]
fn tray_take_living() {
    for (name, hab) in [("Common Little Bittern", Habitat::Grassland), ("Squacco Heron", Habitat::Wetland)] {
        let (mut s, _, h) = at_offer(name, 23);
        let tray = ["Hooded Warbler", "Wild Turkey", "Trumpeter Swan"].map(|n| {
            let c = card(n);
            detach(&mut s, c);
            c
        });
        for k in 0..3 {
            if s.tray[k] != NO_BIRD {
                s.discard.insert(CardId(s.tray[k]));
            }
            s.tray[k] = tray[k].0;
        }
        activate(&mut s, h);
        let want: Vec<Step> = tray.iter().filter(|&&c| bird(c).lives_in(hab)).map(|&c| Step::Card(c)).collect();
        assert_eq!(steps(&s), want, "{name}");
    }
}

/// §EU-7.5 Savi's Warbler: draw 2; every other player draws 1 from the deck.
#[test]
fn savis_warbler() {
    let (mut s, p, h) = at_offer("Savi's Warbler", 24);
    let before: Vec<u32> = (0..3).map(|q| s.players[q].hand.len()).collect();
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::DrawCards { left: 2, .. }), "owner first: tray or deck");
    for _ in 0..2 {
        step(&mut s, Step::Deck);
        chance(&mut s);
    }
    for _ in 0..2 {
        assert!(matches!(top(&s), Frame::DrawDeck { dest: DrawDest::Hand(_) }), "others: deck only");
        chance(&mut s);
    }
    for q in 0..3u8 {
        assert_eq!(s.players[q as usize].hand.len(), before[q as usize] + if q == p { 2 } else { 1 });
    }
}

/// §EU-3.5 Great Crested Grebe family: one card per empty space in the row,
/// held aside (unusable this turn); keep 1 at the end of the turn.
#[test]
fn draw_aside_keep_one() {
    for name in ["Great Crested Grebe", "Wilson's Storm Petrel"] {
        let (mut s, p, h) = at_offer(name, 25);
        put_wide(&mut s, p, h, "Grey Heron", 0);
        // 3 spaces covered: 2 cards.
        let hand = s.players[p as usize].hand;
        activate(&mut s, h);
        assert!(matches!(top(&s), Frame::DrawCards { left: 2, to: DrawTo::Aside, .. }), "{name}: {:?}", top(&s));
        step(&mut s, Step::Deck);
        chance(&mut s);
        step(&mut s, Step::Deck);
        chance(&mut s);
        assert_eq!(s.players[p as usize].hand, hand, "{name}: not in hand this turn");
        assert_eq!(s.aside.len(), 2);
        assert!(matches!(top(&s), Frame::AsideKeep { .. }), "{name}: {:?}", top(&s));
        let keep = steps(&s)[0];
        step(&mut s, keep);
        let Step::Card(k) = keep else { panic!() };
        assert!(s.players[p as usize].hand.contains(k), "{name}");
        assert!(s.aside.is_empty());
        assert_eq!(s.players[p as usize].hand.len(), hand.len() + 1, "{name}: keep 1, discard the rest");
    }
}

// ---------------------------------------------------------------------------
// §EU-7.6 flocking
// ---------------------------------------------------------------------------

/// §EU-7.6 Chaffinch family: tuck a hand card behind each of 1-5 birds in
/// this habitat (birds and cards each in ascending order).
#[test]
fn tuck_behind_birds() {
    for name in ["Common Chaffinch", "Common Chiffchaff"] {
        let (mut s, p, h) = at_offer(name, 26);
        put(&mut s, p, h, "Hooded Warbler", 0);
        set_hand(&mut s, p, &["Wild Turkey", "Trumpeter Swan", "Mallard"]);
        activate(&mut s, h);
        assert_eq!(steps(&s), vec![Step::Slot(h, 0), Step::Slot(h, 1)], "{name}: no stop before the first tuck");
        step(&mut s, Step::Slot(h, 0));
        assert!(matches!(top(&s), Frame::Power(PFrame::TuckCardTo { .. })), "{name}");
        let c = steps(&s)[1];
        step(&mut s, c);
        assert_eq!(steps(&s), vec![Step::Slot(h, 1), Step::Stop], "{name}");
        step(&mut s, Step::Slot(h, 1));
        assert!(!steps(&s).contains(&c), "{name}: cards ascending");
        let c2 = steps(&s)[0];
        step(&mut s, c2);
        let pl = &s.players[p as usize];
        assert_eq!((pl.slot(h, 0).tucked, pl.slot(h, 1).tucked, pl.hand.len()), (1, 1, 1), "{name}");
    }
}

/// §EU-7.6 Mute Swan: 1-3 wetland birds; if any card was tucked, draw 1.
#[test]
fn mute_swan() {
    let (mut s, p, h) = at_offer("Mute Swan", 27);
    set_hand(&mut s, p, &["Wild Turkey", "Trumpeter Swan"]);
    activate(&mut s, h);
    step(&mut s, Step::Slot(h, 0));
    let c = steps(&s)[0];
    step(&mut s, c);
    step(&mut s, Step::Stop);
    assert!(matches!(top(&s), Frame::DrawCards { left: 1, .. }), "{:?}", top(&s));
    assert_eq!(s.players[p as usize].slot(h, 0).tucked, 1);
}

/// §EU-7.6 Ruff: at round end, tuck up to 3 hand cards; draw 1 per card tucked.
#[test]
fn ruff() {
    let mut s = eu(28);
    put(&mut s, 0, Habitat::Grassland, "Ruff", 0);
    set_hand(&mut s, 0, &["Wild Turkey", "Trumpeter Swan", "Mallard", "Hooded Warbler"]);
    round_end(&mut s, 0);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    for _ in 0..2 {
        let c = steps(&s)[0];
        step(&mut s, c);
    }
    step(&mut s, Step::Stop);
    assert!(matches!(top(&s), Frame::DrawCards { left: 2, .. }), "{:?}", top(&s));
    assert_eq!(s.players[0].slot(Habitat::Grassland, 0).tucked, 2);
}

/// §EU-2.2 Hooded Crow (teal) / Greater Flamingo (brown): tuck up to one card
/// per cube on another player's row, then draw as many.
#[test]
fn tuck_per_cubes() {
    // Hooded Crow: round end, grassland cubes.
    let mut s = eu(29);
    put(&mut s, 0, Habitat::Grassland, "Hooded Crow", 0);
    set_hand(&mut s, 0, &["Wild Turkey", "Trumpeter Swan", "Mallard"]);
    s.players[1].cubes_on[2] = 2;
    round_end(&mut s, 0);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    for _ in 0..2 {
        let c = steps(&s)[0];
        step(&mut s, c);
    }
    assert!(matches!(top(&s), Frame::DrawCards { left: 2, .. }), "at most 2 tucks: {:?}", top(&s));
    assert_eq!(s.players[0].slot(Habitat::Grassland, 0).tucked, 2);

    // Greater Flamingo: brown, wetland cubes.
    let (mut s, p, h) = at_offer("Greater Flamingo", 29);
    set_hand(&mut s, p, &["Wild Turkey", "Trumpeter Swan"]);
    let q = seat_after(&s, p);
    s.players[q as usize].cubes_on[3] = 1;
    activate(&mut s, h);
    let c = steps(&s)[0];
    step(&mut s, c);
    assert!(matches!(top(&s), Frame::DrawCards { left: 1, .. }), "{:?}", top(&s));
    assert_eq!(s.players[p as usize].slot(h, 0).tucked, 1);
}

/// §EU-7.6 Audouin's Gull: draw 2 from the deck, tuck 1, keep the other.
#[test]
fn audouins_gull() {
    let (mut s, p, h) = at_offer("Audouin's Gull", 30);
    let hand = s.players[p as usize].hand.len();
    activate(&mut s, h);
    chance(&mut s);
    chance(&mut s);
    assert_eq!(s.drawn.len(), 2);
    let ls = steps(&s);
    step(&mut s, ls[0]);
    let pl = &s.players[p as usize];
    assert_eq!((pl.slot(h, 0).tucked, pl.hand.len()), (1, hand + 1));
    assert!(s.drawn.is_empty());
}

/// §EU-7.6 Common Swift family: at round end, discard up to 5 of a food; tuck
/// 1 card from the deck per food.
#[test]
fn discard_food_to_tuck() {
    let cases = [
        ("Common Swift", Food::Invertebrate, &[Food::Invertebrate][..]),
        ("House Sparrow", Food::Seed, &[Food::Seed][..]),
        ("Common Starling", Food::Fish, &CORE_FOODS[..]),
        ("Eurasian Collared-Dove", Food::Rodent, &CORE_FOODS[..]),
    ];
    for (name, fd, allowed) in cases {
        let mut s = eu(31);
        let h = home(name);
        put(&mut s, 0, h, name, 0);
        s.players[0].food = [2, 2, 2, 2, 2, 0];
        round_end(&mut s, 0);
        step(&mut s, Step::Slot(h, 0));
        let offered: Vec<Food> = steps(&s).iter().filter_map(|st| if let Step::Food(f) = st { Some(*f) } else { None }).collect();
        assert_eq!(offered, allowed.to_vec(), "{name}");
        step(&mut s, Step::Food(fd));
        step(&mut s, Step::Food(fd));
        step(&mut s, Step::Stop);
        chance(&mut s);
        chance(&mut s);
        assert_eq!(s.players[0].slot(h, 0).tucked, 2, "{name}");
        assert_eq!(s.players[0].food[fd as usize], 0, "{name}");
    }
}

/// §EU-3.4 European Goldfinch: another player tucks: tuck 1 from the deck.
#[test]
fn european_goldfinch() {
    let (mut s, p2, h) = at_offer("Barn Swallow", 32);
    let q = seat_after(&s, p2);
    put(&mut s, q, Habitat::Forest, "European Goldfinch", 0);
    set_hand(&mut s, p2, &["Wild Turkey"]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Wild Turkey")));
    step(&mut s, Step::Deck);
    chance(&mut s);
    // Offered (Q11): its tuck opens other players' tuck windows and shrinks the deck.
    assert!(matches!(top(&s), Frame::Power(PFrame::OfferPink { q: Seat(x), .. }) if x == q), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    assert!(matches!(top(&s), Frame::DrawDeck { dest: DrawDest::Tuck { p: Seat(x), .. } } if x == q), "{:?}", top(&s));
    chance(&mut s);
    assert_eq!(s.players[q as usize].slot(Habitat::Forest, 0).tucked, 1);
}

/// §EU-3.4 Snow Bunting: another player tucks: tuck 1 from hand, then draw 1
/// at the end of their turn.
#[test]
fn snow_bunting() {
    let (mut s, p, h) = at_offer("Barn Swallow", 33);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Grassland, "Snow Bunting", 0);
    set_hand(&mut s, q, &["Mallard"]);
    set_hand(&mut s, p, &["Wild Turkey"]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Wild Turkey")));
    // The swallow's own draw finishes its power first (RULES-CORE §5.6).
    assert!(matches!(top(&s), Frame::DrawCards { p: Seat(x), .. } if x == p), "{:?}", top(&s));
    step(&mut s, Step::Deck);
    chance(&mut s);
    assert!(matches!(top(&s), Frame::Power(PFrame::OfferPink { q: Seat(x), .. }) if x == q), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(s.players[q as usize].slot(Habitat::Grassland, 0).tucked, 1);
    assert_eq!(s.players[q as usize].hand.len(), 0, "the draw waits for the end of the turn");
    drive_until(&mut s, |s| matches!(top(s), Frame::DrawCards { p: Seat(x), .. } if x == q));
}

// ---------------------------------------------------------------------------
// §EU-7.1 / §EU-7.2 hunting and fishing
// ---------------------------------------------------------------------------

/// §EU-7.2 Bonelli's Eagle family: pay [rodent] with hand cards, tucked behind
/// the bird once it is placed.
#[test]
fn pay_rodents_with_cards() {
    for name in ["Bonelli's Eagle", "Eastern Imperial Eagle", "Eurasian Sparrowhawk", "Northern Goshawk"] {
        let mut s = eu(34);
        let p = s.active.0;
        let rodents = bird(card(name)).cost.food[Food::Rodent as usize];
        let fillers = ["Wild Turkey", "Trumpeter Swan", "Mallard", "Hooded Warbler"];
        let mut names = vec![name];
        names.extend_from_slice(&fillers[..rodents as usize]);
        set_hand(&mut s, p, &names);
        s.players[p as usize].food = [0; N_FOOD];
        let c = card(name);
        assert!(steps(&s).contains(&Step::Card(c)), "{name}: playable with cards alone");
        step(&mut s, Step::Card(c));
        step(&mut s, Step::Habitat(home(name)));
        for _ in 0..rodents {
            assert!(matches!(top(&s), Frame::PlayCards { .. }), "{name}: {:?}", top(&s));
            assert!(!steps(&s).contains(&Step::Stop), "{name}: no food, so every rodent needs a card");
            let st = steps(&s)[0];
            step(&mut s, st);
        }
        let (bh, bc) = slot_of(&s, p, name);
        assert_eq!(s.players[p as usize].slot(bh, bc as usize).tucked, rodents, "{name}");
        assert!(s.players[p as usize].hand.is_empty(), "{name}");
    }
}

/// §EU-7.1 Common Buzzard family: play on top of one of your birds instead
/// of paying; the covered bird becomes a tucked card, its tucks stay, its
/// eggs and food go.
#[test]
fn play_on_top() {
    for name in ["Common Buzzard", "Red Kite", "Eurasian Hobby", "Montagu's Harrier"] {
        let mut s = eu(35);
        let p = s.active.0;
        let h = Habitat::Grassland;
        put(&mut s, p, h, "Wild Turkey", 2);
        s.players[p as usize].mat[h as usize][0].tucked = 1;
        s.players[p as usize].mat[h as usize][0].cached[0] = 1;
        set_hand(&mut s, p, &[name]);
        s.players[p as usize].food = [0; N_FOOD];
        let c = card(name);
        assert!(steps(&s).contains(&Step::Card(c)), "{name}: playable without paying");
        step(&mut s, Step::Card(c));
        assert!(steps(&s).contains(&Step::Slot(h, 0)), "{name}: {:?}", steps(&s));
        step(&mut s, Step::Slot(h, 0));
        let sl = *s.players[p as usize].slot(h, 0);
        assert_eq!((sl.bird, sl.eggs, sl.tucked, sl.cached_total()), (c.0, 0, 2, 0), "{name}");
        assert!(s.tucked.contains(card("Wild Turkey")) && s.tucked_public.contains(card("Wild Turkey")));
        assert_eq!(s.players[p as usize].birds_in(h), 1);
    }
    // Montagu's Harrier lives only in grassland: not on top of a forest bird.
    let mut s = eu(35);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Hooded Warbler", 0);
    set_hand(&mut s, p, &["Montagu's Harrier"]);
    s.players[p as usize].food = [0; N_FOOD];
    assert!(!steps(&s).contains(&Step::Card(card("Montagu's Harrier"))));
}

/// §EU-7.1 Northern Gannet: one [fish] cached per fish among the outside dice.
#[test]
fn northern_gannet() {
    let (mut s, p, h) = at_offer("Northern Gannet", 36);
    set_feeder(&mut s, &[Face::Seed, Face::Seed]);
    activate(&mut s, h);
    let outs = engine::chance_outcomes(&s);
    assert_eq!(outs.len(), 4, "0..=3 fish among 3 dice");
    assert!((outs.iter().map(|(_, p)| p).sum::<f64>() - 1.0).abs() < 1e-12);
    engine::apply_chance(&mut s, Outcome::Count(2));
    assert_eq!(s.players[p as usize].slot(h, 0).cached[Food::Fish as usize], 2);
}

// ---------------------------------------------------------------------------
// §EU-7.7 other
// ---------------------------------------------------------------------------

fn fillers(h: Habitat) -> [&'static str; 4] {
    match h {
        Habitat::Forest => ["Hooded Warbler", "Blue-Winged Warbler", "Prothonotary Warbler", "American Woodcock"],
        Habitat::Grassland => ["Wild Turkey", "Blue-Winged Warbler", "American Woodcock", "Killdeer"],
        Habitat::Wetland => ["Trumpeter Swan", "Prothonotary Warbler", "Mallard", "Killdeer"],
    }
}

/// §EU-4.1 sideways birds cover 2 spaces (optional; upright in the 5th column).
#[test]
fn sideways_birds() {
    for name in ["Long-Tailed Tit", "Common Blackbird", "European Roller", "Grey Heron"] {
        let mut s = eu(37);
        let p = s.active.0;
        let h = home(name);
        play(&mut s, p, name, h);
        assert!(matches!(top(&s), Frame::Power(PFrame::Sideways { .. })), "{name}: {:?}", top(&s));
        step(&mut s, Step::Yes);
        let pl = &s.players[p as usize];
        assert_eq!((pl.birds_in(h), pl.spaces_in(h)), (1, 2), "{name}");

        // In the 5th column it is played upright, forgoing the power.
        let mut s = eu(37);
        let p = s.active.0;
        for f in fillers(h) {
            put(&mut s, p, h, f, 1);
        }
        play(&mut s, p, name, h);
        assert!(!matches!(top(&s), Frame::Power(PFrame::Sideways { .. })), "{name}");
        let pl = &s.players[p as usize];
        assert_eq!((pl.birds_in(h), pl.spaces_in(h)), (5, 5), "{name}");
    }
}

/// §EU-5.2 Cetti's Warbler family counts double toward bird-counting goals.
#[test]
fn counts_double() {
    for name in ["Eurasian Green Woodpecker", "Greylag Goose", "Cetti's Warbler"] {
        let mut s = eu(38);
        let h = home(name);
        put(&mut s, 0, h, name, 0);
        let pl = &s.players[0];
        assert_eq!(score::goal_count(pl, Goal::BirdsIn(h)), 2, "{name}");
        assert_eq!(score::goal_count(pl, Goal::TotalBirds), 2, "{name}");
        assert_eq!(score::goal_count(pl, Goal::EggsIn(h)), 0, "{name}");
        assert_eq!(score::goal_count(pl, Goal::FilledColumns), 0, "{name}: columns, not birds");
    }
}

/// §EU-7.7 Moorhen family: pay food / a card / an egg, then play another bird
/// in the named habitat, paying its normal cost. Payments after which no bird
/// could be played are pruned.
#[test]
fn pay_then_play() {
    // Common Moorhen: any food, then a wetland bird.
    let (mut s, p, h) = at_offer("Common Moorhen", 39);
    set_hand(&mut s, p, &["Mallard"]);
    s.players[p as usize].mat[h as usize][0].eggs = 1;
    s.players[p as usize].food = [1, 0, 1, 0, 0, 0];
    activate(&mut s, h);
    // Paying the invertebrate leaves no food for the Mallard (inv/seed): pruned.
    assert_eq!(steps(&s), vec![Step::Food(Food::Fish)]);
    step(&mut s, Step::Food(Food::Fish));
    assert!(matches!(top(&s), Frame::PlayPick { src: PlaySrc::Paid(Habitat::Wetland, 0), .. }));
    assert!(!steps(&s).contains(&Step::Stop), "no Stop after paying (E15)");
    step(&mut s, Step::Card(card("Mallard")));
    pay_through(&mut s, Habitat::Wetland);
    assert_eq!(s.players[p as usize].birds_in(Habitat::Wetland), 2);

    // Goldcrest: discard a card, then a forest bird.
    let (mut s, p, h) = at_offer("Goldcrest", 39);
    set_hand(&mut s, p, &["Hooded Warbler", "Trumpeter Swan"]);
    s.players[p as usize].mat[h as usize][0].eggs = 1;
    s.players[p as usize].food = [2, 0, 0, 0, 0, 0];
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Card(card("Trumpeter Swan"))], "discarding the only forest bird is pruned");
    step(&mut s, Step::Card(card("Trumpeter Swan")));
    step(&mut s, Step::Card(card("Hooded Warbler")));
    pay_through(&mut s, Habitat::Forest);
    assert_eq!(s.players[p as usize].birds_in(Habitat::Forest), 2);
    assert!(s.discard.contains(card("Trumpeter Swan")));

    // Short-Toed Treecreeper: discard an egg, then a forest bird.
    let (mut s, p, h) = at_offer("Short-Toed Treecreeper", 39);
    set_hand(&mut s, p, &["Hooded Warbler"]);
    s.players[p as usize].mat[h as usize][0].eggs = 2;
    s.players[p as usize].food = [2, 0, 0, 0, 0, 0];
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Slot(h, 0)]);
    step(&mut s, Step::Slot(h, 0));
    step(&mut s, Step::Card(card("Hooded Warbler")));
    pay_through(&mut s, Habitat::Forest);
    let pl = &s.players[p as usize];
    assert_eq!((pl.birds_in(Habitat::Forest), pl.slot(h, 0).eggs), (2, 0), "1 egg for the power, 1 egg cost");
}

/// §EU-7.7 Yellowhammer family: at round end, if all 4 actions were used this
/// round, play another bird (any habitat, normal cost).
#[test]
fn play_if_all_actions() {
    for name in ["Yellowhammer", "Moltoni's Warbler", "White Wagtail"] {
        let mut s = eu(40);
        let h = home(name);
        put(&mut s, 0, h, name, 0);
        set_hand(&mut s, 0, &["Trumpeter Swan"]);
        afford(&mut s, 0, "Trumpeter Swan");
        s.players[0].cubes_on = [1, 1, 1, 0];
        round_end(&mut s, 0);
        assert_ne!(teal_pick(&s), Some(Seat(0)), "{name}: wetland never used");

        let mut s = eu(40);
        put(&mut s, 0, h, name, 0);
        set_hand(&mut s, 0, &["Trumpeter Swan"]);
        afford(&mut s, 0, "Trumpeter Swan");
        s.players[0].cubes_on = [1, 2, 1, 1];
        round_end(&mut s, 0);
        step(&mut s, Step::Slot(h, 0));
        assert!(matches!(top(&s), Frame::PlayPick { src: PlaySrc::Any, .. }), "{name}");
        step(&mut s, Step::Card(card("Trumpeter Swan")));
        pay_through(&mut s, Habitat::Wetland);
        assert_eq!(s.players[0].birds_in(Habitat::Wetland), 1, "{name}");
    }
}

/// §EU-7.8 draw 1 bonus card, then the rest of the power.
#[test]
fn bonus_then() {
    // Red Knot / Black-Tailed Godwit: draw 3 cards, keep 1.
    for name in ["Red Knot", "Black-Tailed Godwit"] {
        let mut s = eu(41);
        let p = s.active.0;
        let bonus = s.players[p as usize].bonus.len();
        let hand = s.players[p as usize].hand.len();
        play(&mut s, p, name, Habitat::Wetland);
        assert!(matches!(top(&s), Frame::DrawBonus { .. }), "{name}: {:?}", top(&s));
        chance(&mut s);
        assert_eq!(s.players[p as usize].bonus.len(), bonus + 1, "{name}");
        for _ in 0..3 {
            step(&mut s, Step::Deck);
            chance(&mut s);
        }
        assert_eq!(s.drawn.len(), 3, "{name}");
        let k = steps(&s)[1];
        step(&mut s, k);
        assert_eq!(s.players[p as usize].hand.len(), hand + 1, "{name}: kept 1 of 3");
        assert!(s.drawn.is_empty());
    }
    // Corsican Nuthatch: then gain 1 die.
    let mut s = eu(41);
    let p = s.active.0;
    play(&mut s, p, "Corsican Nuthatch", Habitat::Forest);
    chance(&mut s);
    assert!(matches!(top(&s), Frame::Power(PFrame::FeederGain { .. })), "{:?}", top(&s));
    // Snowy Owl / Little Bustard: card or egg. European Turtle Dove: die, egg or card.
    for (name, opts) in [("Snowy Owl", vec![2u8, 3]), ("Little Bustard", vec![2, 3]), ("European Turtle Dove", vec![1, 2, 3])] {
        let mut s = eu(41);
        let p = s.active.0;
        put(&mut s, p, Habitat::Wetland, "Trumpeter Swan", 0);
        play(&mut s, p, name, home(name));
        chance(&mut s);
        let want: Vec<Step> = opts.iter().map(|&a| Step::Action(a)).collect();
        assert_eq!(steps(&s), want, "{name}");
        step(&mut s, Step::Action(2));
        assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { .. })), "{name}");
    }
}

/// Every European bird is named in this file (status bar), and has an encoding.
#[test]
fn every_european_bird_is_covered() {
    let src = include_str!("powers_european.rs");
    for b in BIRDS.iter().filter(|b| b.set == wingspan::data::Set::European) {
        assert!(src.contains(&format!("\"{}\"", b.name)), "{} has no power test", b.name);
        assert!(wingspan::data::powers::european_power(b.name).is_some(), "{} not encoded", b.name);
    }
}

// ---------------------------------------------------------------------------
// [DECISION] E17: power-driven eggs can be declined one at a time when an egg
// can hurt (RULES-CORE §5.3, G20200404); [DECISION] E4: the [seed] source
// ---------------------------------------------------------------------------

use wingspan::power;

/// §EU-3.7 / E17: when can an egg hurt? A no-eggs goal still to be scored, or a
/// Lesser Whitethroat family bird on the mat or in hand; never in core.
#[test]
fn egg_can_hurt_condition() {
    let mut s = eu(40);
    let me = Seat(0);
    assert!(!power::egg_can_hurt(&s, me));
    s.goals[3] = Goal::BirdsNoEggs;
    assert!(power::egg_can_hurt(&s, me), "a later round's no-eggs goal");
    s.goals = NEUTRAL_GOALS;
    s.goals[0] = Goal::BirdsNoEggs;
    s.round = 1;
    assert!(!power::egg_can_hurt(&s, me), "already scored");
    s.round = 0;
    assert!(power::egg_can_hurt(&s, me), "this round's goal");
    s.goals = NEUTRAL_GOALS;
    give(&mut s, 0, "Lesser Whitethroat");
    assert!(power::egg_can_hurt(&s, me), "a Whitethroat in hand");
    assert!(!power::egg_can_hurt(&s, Seat(1)), "only its holder");
    let mut c = to_first_turn(3, 40);
    c.goals[0] = Goal::BirdsNoEggs;
    assert!(!power::egg_can_hurt(&c, me), "core games are unchanged");
}

/// E17: core "all players lay" (Lazuli Bunting): every LayNest offers Stop
/// when a no-eggs goal remains, none without it.
#[test]
fn all_lay_declinable_under_no_eggs_goal() {
    for goal in [false, true] {
        let (mut s, p, h) = at_offer("Lazuli Bunting", 41);
        let q = seat_after(&s, p);
        put(&mut s, q, Habitat::Forest, "Hooded Warbler", 0); // bowl
        if goal {
            s.goals[3] = Goal::BirdsNoEggs;
        }
        activate(&mut s, h);
        assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { p: Seat(x), .. }) if x == p));
        assert_eq!(steps(&s).contains(&Step::Stop), goal, "owner");
        if !goal {
            continue;
        }
        step(&mut s, Step::Stop);
        assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { p: Seat(x), .. }) if x == q));
        assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 0), Step::Stop], "opponent");
        step(&mut s, Step::Stop);
        assert_eq!(s.players[q as usize].slot(Habitat::Forest, 0).eggs, 0);
        assert_eq!(s.players[p as usize].slot(h, 0).eggs, 0);
    }
}

/// E17: Bobolink family (white, no offer): pick the birds one by one, may
/// lay none.
#[test]
fn lay_each_nest_partial() {
    let mut s = eu(42);
    s.goals[2] = Goal::BirdsNoEggs;
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 0); // ground
    put(&mut s, p, Habitat::Wetland, "Killdeer", 0); // ground
    play(&mut s, p, "Bobolink", Habitat::Grassland);
    assert!(matches!(top(&s), Frame::Power(PFrame::LayPick { .. })), "{:?}", top(&s));
    let ls = steps(&s);
    assert!(ls.contains(&Step::Stop) && ls.contains(&Step::Slot(Habitat::Wetland, 0)), "{ls:?}");
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Wetland, 0), Step::Stop], "ascending order");
    step(&mut s, Step::Stop);
    let pl = &s.players[p as usize];
    assert_eq!((pl.slot(Habitat::Forest, 0).eggs, pl.slot(Habitat::Grassland, 0).eggs, pl.slot(Habitat::Wetland, 0).eggs), (0, 1, 0));
}

/// E17: Red-Legged Partridge (brown, offered): at least 1 egg, then Stop.
#[test]
fn red_legged_partridge_partial() {
    let (mut s, p, h) = at_offer("Red-Legged Partridge", 43);
    put(&mut s, p, Habitat::Forest, "Hooded Warbler", 0);
    s.goals[3] = Goal::BirdsNoEggs;
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::Power(PFrame::LayPick { .. })));
    assert!(!steps(&s).contains(&Step::Stop), "laying none repeats the offer's no");
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!(steps(&s), vec![Step::Slot(h, 0), Step::Stop]);
    step(&mut s, Step::Stop);
    assert_eq!(s.players[p as usize].slot(h, 0).eggs, 0);
}

/// E17: Thekla's Lark lays 1 or 2; Eleonora's Falcon's egg may be declined
/// after the roll (still a predator success).
#[test]
fn thekla_and_eleonora_partial() {
    let (mut s, p, h) = at_offer("Thekla's Lark", 44);
    s.goals[3] = Goal::BirdsNoEggs;
    s.players[p as usize].food[Food::Seed as usize] = 1;
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Slot(h, 0)]);
    step(&mut s, Step::Slot(h, 0));
    assert_eq!(steps(&s), vec![Step::Slot(h, 0), Step::Stop]);
    step(&mut s, Step::Stop);
    assert_eq!((s.players[p as usize].slot(h, 0).eggs, food(&s, p)[1]), (1, 0));

    let (mut s, p, h) = at_offer("Eleonora's Falcon", 44);
    s.goals[3] = Goal::BirdsNoEggs;
    set_feeder(&mut s, &[Face::Fish, Face::Fish, Face::Fish]);
    activate(&mut s, h);
    engine::apply_chance(&mut s, Outcome::Flag(true));
    assert_eq!(steps(&s), vec![Step::Slot(h, 0), Step::Stop]);
    step(&mut s, Step::Stop);
    assert_eq!(s.players[p as usize].slot(h, 0).eggs, 0);
}

/// E17: tuck then lay on this bird (Yellow-Headed Blackbird): the egg may be
/// declined, the tuck stays.
#[test]
fn tuck_then_lay_partial() {
    let (mut s, p, h) = at_offer("Yellow-Headed Blackbird", 45);
    s.goals[3] = Goal::BirdsNoEggs;
    let c = set_hand(&mut s, p, &["Mallard"])[0];
    activate(&mut s, h);
    step(&mut s, Step::Card(c));
    assert_eq!(steps(&s), vec![Step::Slot(h, 0), Step::Stop]);
    step(&mut s, Step::Stop);
    assert_eq!((s.players[p as usize].slot(h, 0).tucked, s.players[p as usize].slot(h, 0).eggs), (1, 0));
}

/// E17: round-end eggs (Dunnock): this round's no-eggs goal is still to be
/// scored, so the eggs come one by one after the first.
#[test]
fn teal_lay_partial() {
    let mut s = eu(46);
    s.goals[0] = Goal::BirdsNoEggs;
    put(&mut s, 0, Habitat::Grassland, "Dunnock", 0);
    s.players[1].cubes_on[2] = 2;
    round_end(&mut s, 0);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0)]);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0), Step::Stop]);
    step(&mut s, Step::Stop);
    assert_eq!(s.players[0].slot(Habitat::Grassland, 0).eggs, 1);
}

/// E15 + E17: Short-Toed Treecreeper may discard an egg with no forest bird
/// to play when an egg can hurt; the play then offers only Stop.
#[test]
fn treecreeper_egg_alone_under_no_eggs_goal() {
    let (mut s, p, h) = at_offer("Short-Toed Treecreeper", 47);
    clear_hand(&mut s, p);
    s.players[p as usize].mat[h as usize][0].eggs = 1;
    let mut t = s;
    assert!(!offered(&mut t, h), "pruned without the goal");
    s.goals[3] = Goal::BirdsNoEggs;
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Slot(h, 0)]);
    step(&mut s, Step::Slot(h, 0));
    assert!(matches!(top(&s), Frame::PlayPick { src: PlaySrc::Extra(Habitat::Forest), .. }));
    assert_eq!(steps(&s), vec![Step::Stop]);
    assert_eq!(s.players[p as usize].slot(h, 0).eggs, 0);
}

/// E15 (revised): while an egg can hurt, the Treecreeper's egg payment has
/// value on its own, so Stop is offered after it even with a playable bird.
#[test]
fn treecreeper_stop_after_egg_when_an_egg_can_hurt() {
    for hurt in [false, true] {
        let (mut s, p, h) = at_offer("Short-Toed Treecreeper", 39);
        set_hand(&mut s, p, &["Hooded Warbler"]);
        s.players[p as usize].mat[h as usize][0].eggs = 2;
        s.players[p as usize].food = [2, 0, 0, 0, 0, 0];
        if hurt {
            s.goals[3] = Goal::BirdsNoEggs;
        }
        activate(&mut s, h);
        step(&mut s, Step::Slot(h, 0));
        let ls = steps(&s);
        assert!(ls.contains(&Step::Card(card("Hooded Warbler"))), "hurt {hurt}");
        assert_eq!(ls.contains(&Step::Stop), hurt, "hurt {hurt}: {ls:?}");
    }
}

/// E4 (revised): a [seed] paid while both the supply and a Coal Tit cache
/// hold one may come from either whenever the source can matter: a "food in
/// supply" goal to come, or a bird that could later discard the cache
/// (Common Buzzard family on top, §EU-7.1) still in reach.
#[test]
fn seed_source_choice() {
    for (goal, buzzards_out) in [(false, true), (true, true), (false, false)] {
        let (mut s, p, h) = at_offer("Thekla's Lark", 48);
        put(&mut s, p, Habitat::Forest, "Coal Tit", 0);
        s.players[p as usize].mat[Habitat::Forest as usize][0].cached[Food::Seed as usize] = 1;
        s.players[p as usize].food = [0, 1, 0, 0, 0, 0];
        if goal {
            s.goals[3] = Goal::FoodInSupply;
        }
        if buzzards_out {
            let q = seat_after(&s, p);
            for name in ["Common Buzzard", "Red Kite", "Eurasian Hobby", "Montagu's Harrier"] {
                put(&mut s, q, Habitat::Grassland, name, 0);
            }
        }
        let choice = goal || !buzzards_out;
        activate(&mut s, h);
        assert_eq!(matches!(top(&s), Frame::Power(PFrame::SeedSource { .. })), choice, "goal {goal} out {buzzards_out}");
        if choice {
            assert_eq!(steps(&s), vec![Step::Yes, Step::No]);
            step(&mut s, Step::Yes);
        }
        let pl = &s.players[p as usize];
        let (supply, cache) = (pl.food[Food::Seed as usize], pl.slot(Habitat::Forest, 0).cached[Food::Seed as usize]);
        assert_eq!((supply, cache), if choice { (1, 0) } else { (0, 1) }, "goal {goal} out {buzzards_out}");
        assert_eq!(pl.slot(h, 0).eggs, 2);
    }
}

/// E4 (revised): a Common Buzzard family bird that cannot live in the
/// caching bird's habitat does not count; with Asia in the game (Winter
/// Feeder scores the supply) the choice is always offered.
#[test]
fn seed_source_habitat_and_asia() {
    for asia in [false, true] {
        let mut s = if asia {
            let cfg = wingspan::Config::with_sets(3, &[wingspan::data::Set::European, wingspan::data::Set::Asia]);
            let mut s = to_first_turn_cfg(cfg, 48);
            s.goals = NEUTRAL_GOALS;
            s
        } else {
            eu(48)
        };
        let p = s.active.0;
        let h = home("Thekla's Lark");
        put(&mut s, p, h, "Thekla's Lark", 0);
        put(&mut s, p, Habitat::Forest, "Coal Tit", 0);
        s.players[p as usize].mat[Habitat::Forest as usize][0].cached[Food::Seed as usize] = 1;
        s.players[p as usize].food = [0, 1, 0, 0, 0, 0];
        // Montagu's Harrier (grassland only) cannot cover a forest Coal Tit.
        let q = seat_after(&s, p);
        for name in ["Common Buzzard", "Red Kite", "Eurasian Hobby"] {
            put(&mut s, q, Habitat::Grassland, name, 0);
        }
        activate(&mut s, h);
        assert_eq!(matches!(top(&s), Frame::Power(PFrame::SeedSource { .. })), asia, "asia {asia}");
    }
}

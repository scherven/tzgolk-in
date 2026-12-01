//! Per-bird power tests for the Asia expansion (RULES-ASIA §AS-5). Every Asia
//! bird is named in some test here, and each family test runs the power
//! through a real turn (or the real round end / game end for teal and yellow
//! powers). tools/status.py counts the names for the "power test" bar.

mod common;
use common::*;
use rand::rngs::SmallRng;
use rand::SeedableRng;
use wingspan::data::{bird, Set, BIRDS, BONUS_CARDS};
use wingspan::engine::{self, Node};
use wingspan::frame::{DrawDest, Frame, Outcome, PlaySrc, Step};
use wingspan::ids::*;
use wingspan::power::{self, PFrame};
use wingspan::state::*;

fn asia(seed: u64) -> GameState {
    let mut s = to_first_turn_cfg(wingspan::Config::with_sets(3, &[Set::Asia]), seed);
    s.goals = [wingspan::data::Goal::TotalBirds; 4];
    s
}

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

/// Resolve chance and decline every optional step until `pred` holds.
fn drive_until(s: &mut GameState, pred: impl Fn(&GameState) -> bool) {
    let mut r = rng();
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
                let st = if ls.contains(&Step::Stop) {
                    Step::Stop
                } else if ls.contains(&Step::No) {
                    Step::No
                } else if ls.len() == 1 {
                    ls[0]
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

/// Resolve chance events only, until a decision.
fn chances(s: &mut GameState) {
    let mut r = rng();
    while engine::node(s) == Node::Chance {
        let o = engine::sample_chance(s, &mut r);
        engine::apply_chance(s, o);
    }
}

/// Apply this outcome at the chance node on top.
fn force(s: &mut GameState, o: Outcome) {
    assert_eq!(engine::node(s), Node::Chance, "{:?}", top(s));
    engine::apply_chance(s, o);
}

/// Draw this card at the deck draw on top.
fn draw_this(s: &mut GameState, name: &str) {
    let c = card(name);
    detach(s, c);
    s.deck.insert(c);
    force(s, Outcome::Card(c));
}

fn is_offer(s: &GameState) -> bool {
    matches!(top(s), Frame::OfferBrown { .. })
}

fn turn_over(s: &GameState) -> bool {
    matches!(top(s), Frame::ChooseAction | Frame::EndTurn | Frame::DrawDeck { dest: DrawDest::Tray(_) })
}

fn is_power(s: &GameState) -> bool {
    matches!(top(s), Frame::Power(_))
}

/// An Asia game where the active player has `name` alone in its home habitat.
fn at_offer(name: &str, seed: u64) -> (GameState, u8, Habitat) {
    let mut s = asia(seed);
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

fn seat_before(s: &GameState, p: u8) -> u8 {
    (p + s.n() - 1) % s.n()
}

fn set_hand(s: &mut GameState, p: u8, names: &[&str]) -> Vec<CardId> {
    clear_hand(s, p);
    names.iter().map(|n| give(s, p, n)).collect()
}

fn slot(s: &GameState, p: u8, h: Habitat, c: usize) -> MatSlot {
    *s.players[p as usize].slot(h, c)
}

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

fn pay_through(s: &mut GameState, h: Habitat) {
    loop {
        match top(s) {
            Frame::PlayHabitat { .. } => step(s, Step::Habitat(h)),
            Frame::PlayEggs { .. } | Frame::PlayFood { .. } => {
                let st = steps(s)[0];
                step(s, st);
            }
            Frame::PlayCards { .. } => step(s, Step::Stop),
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

/// Accept an offered WHEN PLAYED power (Q11 offer).
fn accept_white(s: &mut GameState) {
    assert!(matches!(top(s), Frame::Power(PFrame::OfferWhite { .. })), "{:?}", top(s));
    step(s, Step::Yes);
}

/// Jump to the end of the round with `first` as the round's first player.
fn round_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.first = Seat(first);
    s.active = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
}

/// Jump to the end of round 4 (the game end); returns at the first decision.
fn game_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.round = 3;
    s.first = Seat(first);
    s.active = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
    chances(s);
}

fn teal_slot(s: &mut GameState, p: u8, h: Habitat, c: u8) {
    drive_until(s, |s| matches!(top(s), Frame::TealPick { p: q, .. } if q.0 == p) || matches!(top(s), Frame::YellowPick { p: q, .. } if q.0 == p));
    step(s, Step::Slot(h, c));
}

fn cached(s: &GameState, p: u8, h: Habitat, c: usize, f: Food) -> u8 {
    slot(s, p, h, c).cached[f as usize]
}

fn hand_len(s: &GameState, p: u8) -> u32 {
    s.players[p as usize].hand.len()
}

// ---------------------------------------------------------------------------
// §AS-5.1 food
// ---------------------------------------------------------------------------

/// §AS-5.1 Azure Tit: 1 of three foods from the supply.
#[test]
fn azure_tit() {
    let (mut s, p, h) = at_offer("Azure Tit", 1);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Invertebrate), Step::Food(Food::Seed), Step::Food(Food::Fruit)]);
    let f0 = food(&s, p);
    step(&mut s, Step::Food(Food::Fruit));
    assert_eq!(food(&s, p)[Food::Fruit as usize], f0[Food::Fruit as usize] + 1);
}

/// §AS-5.1 feeder gains: Coppersmith Barbet, Great Spotted Woodpecker,
/// Common Green Magpie (may cache).
#[test]
fn feeder_gains() {
    for (name, ok, bad) in [
        ("Coppersmith Barbet", Face::Fruit, Face::Seed),
        ("Great Spotted Woodpecker", Face::Seed, Face::Fruit),
        ("Common Green Magpie", Face::Rodent, Face::Seed),
    ] {
        let (mut s, p, h) = at_offer(name, 2);
        set_feeder(&mut s, &[bad, bad, Face::Fish]);
        assert!(!offered(&mut s, h), "{name}: nothing to take");
        let (mut s, p2, h) = at_offer(name, 2);
        set_feeder(&mut s, &[ok, bad, Face::Fish]);
        activate(&mut s, h);
        let f = ok.foods().0;
        assert_eq!(steps(&s), vec![Step::Die(ok, f)], "{name}");
        step(&mut s, Step::Die(ok, f));
        if name == "Common Green Magpie" {
            assert!(matches!(top(&s), Frame::Power(PFrame::CacheChoice { .. })));
            step(&mut s, Step::Yes);
            assert_eq!(cached(&s, p2, h, 0, f), 1);
        } else {
            assert!(food(&s, p2)[f as usize] >= 1, "{name}");
        }
        let _ = p;
    }
}

/// §AS-5.1 / §AS-3.1 Desert Wheatear, White-Browed Tit-Warbler: roll any 1
/// die per bird with an egg in the habitat; gain 1 food of a type rolled.
#[test]
fn roll_and_gain_shown() {
    for (name, h) in [("Desert Wheatear", Habitat::Grassland), ("White-Browed Tit-Warbler", Habitat::Forest)] {
        let (mut s, _, _) = at_offer(name, 3);
        assert!(!offered(&mut s, h), "{name}: no bird with an egg");
        let (mut s, p, _) = at_offer(name, 3);
        s.players[p as usize].mat[h as usize][0].eggs = 1;
        put(&mut s, p, h, "Wild Turkey", 1);
        set_feeder(&mut s, &[Face::Fish, Face::Fish, Face::Fish]);
        activate(&mut s, h);
        // Two dice: from the feeder (fish) or outside (2 dice outside).
        assert!(matches!(top(&s), Frame::Power(PFrame::DicePick { k: 2, .. })), "{:?}", top(&s));
        assert_eq!(steps(&s), vec![Step::Die(Face::Fish, Food::Fish), Step::Stop]);
        step(&mut s, Step::Die(Face::Fish, Food::Fish));
        assert_eq!(s.feeder[Face::Fish as usize], 2, "the die left the feeder");
        step(&mut s, Step::Stop);
        // Rolled: seed and fruit showed.
        force(&mut s, Outcome::Count(1 << Food::Seed as u8 | 1 << Food::Fruit as u8));
        assert_eq!(steps(&s), vec![Step::Food(Food::Seed), Step::Food(Food::Fruit)]);
        let f0 = food(&s, p)[Food::Seed as usize];
        step(&mut s, Step::Food(Food::Seed));
        assert_eq!(food(&s, p)[Food::Seed as usize], f0 + 1, "{name}: only 1 food");
    }
}

/// §AS-5.1 Olive-Backed Sunbird: each player may roll any 1 die and gain it.
#[test]
fn olive_backed_sunbird() {
    let (mut s, p, h) = at_offer("Olive-Backed Sunbird", 4);
    activate(&mut s, h);
    // Owner first: decline is offered.
    assert!(matches!(top(&s), Frame::Power(PFrame::DicePick { p: q, decline: true, .. }) if q.0 == p));
    assert!(steps(&s).contains(&Step::No));
    let before = food(&s, p);
    let feeder = s.feeder_count();
    let face = FACES.into_iter().find(|f| s.feeder[*f as usize] > 0).unwrap();
    step(&mut s, Step::Die(face, face.foods().0));
    if s.feeder_count() > 0 {
        assert_eq!(s.feeder_count(), feeder - 1);
    }
    force(&mut s, Outcome::Count(1 << Food::Fish as u8));
    assert_eq!(food(&s, p)[Food::Fish as usize], before[Food::Fish as usize] + 1);
    // The next player declines.
    let q = seat_after(&s, p);
    assert!(matches!(top(&s), Frame::Power(PFrame::DicePick { p: x, .. }) if x.0 == q));
    let fq = food(&s, q);
    step(&mut s, Step::No);
    assert_eq!(food(&s, q), fq);
}

/// §AS-5.1 Graceful Prinia: discard 1 egg (any bird) for 1 [invertebrate].
#[test]
fn graceful_prinia() {
    let (mut s, p, h) = at_offer("Graceful Prinia", 5);
    assert!(!offered(&mut s, h), "no egg");
    let (mut s, p2, h) = at_offer("Graceful Prinia", 5);
    put(&mut s, p2, Habitat::Forest, "Wild Turkey", 2);
    activate(&mut s, h);
    let inv = food(&s, p2)[0];
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!((slot(&s, p2, Habitat::Forest, 0).eggs, food(&s, p2)[0]), (1, inv + 1));
    let _ = p;
}

/// §AS-5.1 Scaly-Breasted Munia: a [seed], or a tuck from the deck.
#[test]
fn scaly_breasted_munia() {
    let (mut s, p, h) = at_offer("Scaly-Breasted Munia", 6);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Seed), Step::Deck]);
    step(&mut s, Step::Deck);
    chances(&mut s);
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
}

/// §AS-3.10 Verditer Flycatcher: a [fruit] if an [invertebrate] came from the
/// feeder this turn, before or after; once per turn.
#[test]
fn verditer_flycatcher() {
    // Before: the gain-food action takes an [invertebrate].
    let (mut s, p, _) = at_offer("Verditer Flycatcher", 7);
    set_feeder(&mut s, &[Face::Invertebrate, Face::Seed]);
    step(&mut s, FOOD);
    step(&mut s, Step::Die(Face::Invertebrate, Food::Invertebrate));
    drive_until(&mut s, is_offer);
    let fr = food(&s, p)[Food::Fruit as usize];
    step(&mut s, Step::Yes);
    assert_eq!(food(&s, p)[Food::Fruit as usize], fr + 1);

    // After: Verditer (column 1) waits; Great Crested Flycatcher (column 0)
    // then takes an [invertebrate].
    let mut s = asia(7);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Great Crested Flycatcher", 0);
    put(&mut s, p, Habitat::Forest, "Verditer Flycatcher", 0);
    set_feeder(&mut s, &[Face::Invertebrate, Face::Fish]);
    step(&mut s, FOOD);
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    drive_until(&mut s, is_offer);
    let fr = food(&s, p)[Food::Fruit as usize];
    step(&mut s, Step::Yes); // Verditer: nothing yet
    assert_eq!(food(&s, p)[Food::Fruit as usize], fr);
    assert_eq!(s.verditer, 1);
    drive_until(&mut s, is_offer);
    step(&mut s, Step::Yes); // Flycatcher
    // The feeder is uniform (1 die): a reset is offered too.
    step(&mut s, Step::Die(Face::Invertebrate, Food::Invertebrate));
    assert_eq!(food(&s, p)[Food::Fruit as usize], fr + 1, "the waiting power paid out");
    assert_eq!(s.verditer, 2);
}

/// §AS-5.1 White-Crested Laughingthrush: tuck 1, then a die from the feeder.
#[test]
fn white_crested_laughingthrush() {
    let (mut s, p, h) = at_offer("White-Crested Laughingthrush", 8);
    set_hand(&mut s, p, &["Mallard"]);
    set_feeder(&mut s, &[Face::Fruit, Face::Fish]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert_eq!(steps(&s), vec![Step::Die(Face::Fruit, Food::Fruit)]);
}

/// §AS-5.1 Himalayan Monal: all players gain 1 [seed]; you lay 1 egg.
#[test]
fn himalayan_monal() {
    let (mut s, p, h) = at_offer("Himalayan Monal", 9);
    let seeds: Vec<u8> = (0..3).map(|q| food(&s, q)[1]).collect();
    activate(&mut s, h);
    for q in 0..3u8 {
        assert_eq!(food(&s, q)[1], seeds[q as usize] + 1);
    }
    step(&mut s, Step::Slot(h, 0));
    assert_eq!(slot(&s, p, h, 0).eggs, 1);
}

/// §AS-5.1 Eurasian Hoopoe: steal 1 [invertebrate] from each neighbour (an
/// offer, A24); each may gain 1 [wild].
#[test]
fn eurasian_hoopoe() {
    let mut s = asia(10);
    let p = s.active.0;
    let (l, r) = (seat_after(&s, p), seat_before(&s, p));
    for q in 0..3 {
        s.players[q].food = [0; N_FOOD];
    }
    s.players[l as usize].food[0] = 1;
    s.players[r as usize].food[0] = 2;
    play(&mut s, p, "Eurasian Hoopoe", Habitat::Grassland);
    assert!(matches!(top(&s), Frame::Power(PFrame::OfferWhite { .. })), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    assert_eq!((food(&s, p)[0], food(&s, l)[0], food(&s, r)[0]), (2, 0, 1));
    // The left neighbour gains its [wild] first.
    assert!(matches!(top(&s), Frame::Power(PFrame::GainChoice { p: q, .. }) if q.0 == l));
    step(&mut s, Step::Food(Food::Fish));
    step(&mut s, Step::Food(Food::Rodent));
    assert_eq!((food(&s, l)[2], food(&s, r)[4]), (1, 1));
}

/// §AS-5.1 Eurasian Treecreeper, Oriental Magpie-Robin (round end): per 3
/// eggs in the habitat 1 [invertebrate]/[seed], up to 2 cached here.
#[test]
fn round_end_food_per_3_eggs() {
    for (name, h) in [("Eurasian Treecreeper", Habitat::Forest), ("Oriental Magpie-Robin", Habitat::Grassland)] {
        let mut s = asia(11);
        put(&mut s, 0, h, name, 0);
        put(&mut s, 0, h, "Wild Turkey", 4);
        s.players[0].mat[h as usize][0].eggs = 3; // 7 eggs: 2 foods
        s.players[0].food = [0; N_FOOD];
        round_end(&mut s, 0);
        teal_slot(&mut s, 0, h, 0);
        assert!(matches!(top(&s), Frame::Power(PFrame::CacheGain { left: 2, .. })), "{:?}", top(&s));
        step(&mut s, Step::Food(Food::Seed)); // cached
        step(&mut s, Step::Stop);
        step(&mut s, Step::Food(Food::Invertebrate)); // to the supply
        assert_eq!(cached(&s, 0, h, 0, Food::Seed), 1, "{name}");
        assert_eq!(food(&s, 0)[0], 1, "{name}");
    }
}

/// §AS-2.3 Gray Wagtail (round end): all 4 actions used: 2 [wild].
#[test]
fn gray_wagtail() {
    let mut s = asia(12);
    put(&mut s, 0, Habitat::Forest, "Gray Wagtail", 0);
    s.players[0].cubes_on = [1, 1, 1, 0];
    round_end(&mut s, 0);
    assert!(!matches!(top(&s), Frame::TealPick { p: Seat(0), .. }), "one action unused");
    let mut s = asia(12);
    put(&mut s, 0, Habitat::Forest, "Gray Wagtail", 0);
    s.players[0].cubes_on = [1, 2, 1, 1];
    s.players[0].food = [0; N_FOOD];
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    step(&mut s, Step::Food(Food::Fish));
    step(&mut s, Step::Food(Food::Fruit));
    assert_eq!(food(&s, 0), [0, 0, 1, 1, 0, 0]);
}

// ---------------------------------------------------------------------------
// §AS-5.2 caching
// ---------------------------------------------------------------------------

/// §AS-5.2 Willow Tit: cache a feeder die here (not gained).
#[test]
fn willow_tit() {
    let (mut s, p, h) = at_offer("Willow Tit", 13);
    set_feeder(&mut s, &[Face::Seed, Face::Fish]);
    activate(&mut s, h);
    let f0 = food(&s, p);
    step(&mut s, Step::Die(Face::Seed, Food::Seed));
    assert_eq!((cached(&s, p, h, 0, Food::Seed), food(&s, p)), (1, f0));
}

/// §AS-5.2 Brown Shrike: all players may cache 1 [invertebrate] on a
/// [grassland] bird.
#[test]
fn brown_shrike() {
    let (mut s, p, h) = at_offer("Brown Shrike", 14);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Grassland, "Wild Turkey", 0);
    s.players[p as usize].food[0] = 1;
    s.players[q as usize].food[0] = 1;
    activate(&mut s, h);
    step(&mut s, Step::Yes);
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 1);
    assert!(matches!(top(&s), Frame::Power(PFrame::CacheOpt { p: x, .. }) if x.0 == q));
    step(&mut s, Step::No);
    assert_eq!(cached(&s, q, Habitat::Grassland, 0, Food::Invertebrate), 0);
}

/// §AS-5.2 Large-Billed Crow: cache 1 food from the supply; then may tuck.
#[test]
fn large_billed_crow() {
    let (mut s, p, h) = at_offer("Large-Billed Crow", 15);
    set_hand(&mut s, p, &["Mallard"]);
    s.players[p as usize].food = [0, 0, 0, 1, 0, 0];
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Fruit)]);
    step(&mut s, Step::Food(Food::Fruit));
    assert_eq!(cached(&s, p, h, 0, Food::Fruit), 1);
    assert_eq!(steps(&s), vec![Step::Card(card("Mallard")), Step::Stop]);
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
}

/// §AS-5.2 Rook: cache from the supply or tuck from hand; then tuck from the deck.
#[test]
fn rook() {
    let (mut s, p, h) = at_offer("Rook", 16);
    set_hand(&mut s, p, &["Mallard"]);
    s.players[p as usize].food = [0, 1, 0, 0, 0, 0];
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Seed), Step::Card(card("Mallard"))]);
    step(&mut s, Step::Food(Food::Seed));
    chances(&mut s);
    assert_eq!((cached(&s, p, h, 0, Food::Seed), slot(&s, p, h, 0).tucked), (1, 1));
}

/// §AS-5.2 House Crow (this row), Sri Lanka Blue-Magpie (other birds), round
/// end: cache 1 food from the supply on each, as many as you like.
#[test]
fn round_end_cache_each() {
    let mut s = asia(17);
    put(&mut s, 0, Habitat::Grassland, "House Crow", 0);
    put(&mut s, 0, Habitat::Grassland, "Wild Turkey", 0);
    put(&mut s, 0, Habitat::Forest, "Sri Lanka Blue-Magpie", 0);
    s.players[0].food = [1, 1, 0, 0, 0, 0];
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Grassland, 0);
    step(&mut s, Step::Food(Food::Invertebrate));
    step(&mut s, Step::Stop);
    let row: u8 = (0..2).map(|c| cached(&s, 0, Habitat::Grassland, c, Food::Invertebrate)).sum();
    assert_eq!(row, 1);
    drive_until(&mut s, |s| matches!(top(s), Frame::TealPick { .. }));
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    // Two other birds; one [seed] left.
    assert_eq!(steps(&s), vec![Step::Food(Food::Seed)]);
    step(&mut s, Step::Food(Food::Seed));
    assert_eq!(cached(&s, 0, Habitat::Forest, 0, Food::Seed), 0, "not on itself");
    assert_eq!(s.players[0].food, [0; N_FOOD]);
}

// ---------------------------------------------------------------------------
// §AS-5.3 eggs
// ---------------------------------------------------------------------------

/// §AS-5.3 Common Tailorbird (game end): a contiguous same-nest group.
#[test]
fn common_tailorbird() {
    let mut s = asia(18);
    put(&mut s, 0, Habitat::Forest, "Common Tailorbird", 0); // star
    put(&mut s, 0, Habitat::Forest, "Blue-Gray Gnatcatcher", 0); // bowl
    put(&mut s, 0, Habitat::Grassland, "Wild Turkey", 0); // ground, below the Tailorbird
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0); // ground, below the Turkey
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    // Bowl group: Tailorbird + Gnatcatcher; ground group: Tailorbird +
    // Turkey + Mallard. Neither contains the other.
    assert_eq!(steps(&s), vec![Step::Action(1), Step::Action(3)]);
    step(&mut s, Step::Action(3));
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    let eggs: Vec<u8> = [(Habitat::Forest, 0), (Habitat::Forest, 1), (Habitat::Grassland, 0), (Habitat::Wetland, 0)]
        .iter()
        .map(|&(h, c)| slot(&s, 0, h, c).eggs)
        .collect();
    assert_eq!(eggs, vec![1, 0, 1, 1]);
}

/// §AS-3.5 Asian Koel and Violet Cuckoo: another player's lay-eggs action;
/// lay on another bird, going over its limit.
#[test]
fn over_limit_pinks() {
    let mut s = asia(19);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Asian Koel", 0);
    put(&mut s, q, Habitat::Forest, "Violet Cuckoo", 0);
    put(&mut s, q, Habitat::Grassland, "Asian Emerald Dove", 2); // platform, full, 44 cm
    put(&mut s, q, Habitat::Grassland, "Blue-Gray Gnatcatcher", 3); // bowl, full, 15 cm
    step(&mut s, EGGS);
    drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::OfferPink { .. })));
    step(&mut s, Step::Yes); // Koel
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0)], "platform only, not itself");
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(slot(&s, q, Habitat::Grassland, 0).eggs, 3, "over the limit of 2");
    drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::OfferPink { .. })));
    step(&mut s, Step::Yes); // Cuckoo
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 1)], "under 30 cm with a nest");
    step(&mut s, Step::Slot(Habitat::Grassland, 1));
    assert_eq!(slot(&s, q, Habitat::Grassland, 1).eggs, 4);
}

/// §AS-5.3 Bearded Reedling, Black Stork, Fire-Fronted Serin (round end).
#[test]
fn round_end_eggs() {
    let mut s = asia(20);
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 1);
    put(&mut s, 0, Habitat::Forest, "Fire-Fronted Serin", 0);
    put(&mut s, 0, Habitat::Grassland, "Trumpeter Swan", 0);
    put(&mut s, 0, Habitat::Grassland, "Mallard", 0);
    put(&mut s, 0, Habitat::Wetland, "Black Stork", 0);
    put(&mut s, 0, Habitat::Wetland, "Bearded Reedling", 0);
    s.players[0].mat[1][1].eggs = 1; // the bird above the Reedling (column 1)
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 1); // Serin: 1 bird to its left
    assert_eq!(slot(&s, 0, Habitat::Forest, 1).eggs, 1);
    teal_slot(&mut s, 0, Habitat::Wetland, 1); // Reedling: Serin + Mallard have eggs
    assert_eq!(slot(&s, 0, Habitat::Wetland, 1).eggs, 2);
    teal_slot(&mut s, 0, Habitat::Wetland, 0); // Stork: the Reedling to its right
    assert_eq!(slot(&s, 0, Habitat::Wetland, 1).eggs, 3);
}

/// §AS-5.3 Green Pheasant, Rock Pigeon, Golden Pheasant: all players lay.
#[test]
fn all_players_lay() {
    for (name, all, extra) in [("Green Pheasant", 1u8, 0u8), ("Rock Pigeon", 1, 1), ("Golden Pheasant", 2, 2)] {
        let mut s = asia(21);
        let p = s.active.0;
        let h = home(name);
        for (q, n) in ["Mallard", "Wood Duck", "Canvasback"].iter().enumerate() {
            put(&mut s, q as u8, Habitat::Wetland, n, 0); // room for 4
        }
        if name == "Golden Pheasant" {
            play(&mut s, p, name, h);
            // Opponents' eggs: offered (Q11, [DECISION] A23).
            accept_white(&mut s);
        } else {
            put(&mut s, p, h, name, 0);
            activate(&mut s, h);
        }
        for q in s.seats_from(Seat(p)).collect::<Vec<_>>() {
            let n = all + if q.0 == p { extra } else { 0 };
            for _ in 0..n {
                assert!(matches!(top(&s), Frame::LayEggs { p: x, stop: false, .. } if x == q), "{name}: {:?}", top(&s));
                step(&mut s, Step::Slot(Habitat::Wetland, 0));
            }
            assert_eq!(slot(&s, q.0, Habitat::Wetland, 0).eggs, n, "{name}");
        }
    }
}

/// §AS-5.3 Zebra Dove: all players may discard 1 [seed] to lay 1 egg.
#[test]
fn zebra_dove() {
    let (mut s, p, h) = at_offer("Zebra Dove", 22);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Wild Turkey", 0);
    s.players[p as usize].food[1] = 1;
    s.players[q as usize].food[1] = 1;
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Slot(h, 0));
    assert_eq!(slot(&s, p, h, 0).eggs, 1);
    assert!(matches!(top(&s), Frame::Power(PFrame::DiscardForEgg { p: x, .. }) if x.0 == q));
    step(&mut s, Step::Stop);
    assert_eq!(food(&s, q)[1], 1);
}

/// §AS-5.3 Red Junglefowl (< 6 eggs), Red-Vented Bulbul ([fruit] in supply),
/// Crested Lark (discard [seed]), Little Ringed Plover (discard a card).
#[test]
fn conditional_eggs() {
    let (mut s, p, h) = at_offer("Red Junglefowl", 23);
    put(&mut s, p, Habitat::Wetland, "Mallard", 4);
    put(&mut s, p, Habitat::Wetland, "Wood Duck", 2);
    assert!(!offered(&mut s, h), "6 eggs");
    let (mut s, p, h) = at_offer("Red Junglefowl", 23);
    activate(&mut s, h);
    assert_eq!(slot(&s, p, h, 0).eggs, 1);

    let (mut s, p, h) = at_offer("Red-Vented Bulbul", 23);
    s.players[p as usize].food[Food::Fruit as usize] = 0;
    assert!(!offered(&mut s, h));
    let (mut s, p, h) = at_offer("Red-Vented Bulbul", 23);
    s.players[p as usize].food[Food::Fruit as usize] = 1;
    activate(&mut s, h);
    assert_eq!((slot(&s, p, h, 0).eggs, food(&s, p)[3]), (1, 1), "the fruit stays");

    let (mut s, p, h) = at_offer("Crested Lark", 23);
    s.players[p as usize].food = [0, 1, 0, 0, 0, 0];
    activate(&mut s, h);
    assert_eq!((slot(&s, p, h, 0).eggs, food(&s, p)[1]), (1, 0));

    let (mut s, p, h) = at_offer("Little Ringed Plover", 23);
    set_hand(&mut s, p, &["Mallard"]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!((slot(&s, p, h, 0).eggs, hand_len(&s, p)), (1, 0));
    assert!(s.discard.contains(card("Mallard")));
}

/// §AS-5.3 Black Drongo ([grassland] bird), Red-Wattled Lapwing (predator):
/// discard tray cards, refill, egg if one qualified.
#[test]
fn tray_discard_eggs() {
    for (name, hit, miss) in [("Black Drongo", "Wild Turkey", "Mallard"), ("Red-Wattled Lapwing", "Golden Eagle", "Mallard")] {
        let (mut s, p, h) = at_offer(name, 24);
        for (k, n) in [(0, hit), (1, miss), (2, "Wood Duck")] {
            let c = card(n);
            detach(&mut s, c);
            s.tray[k] = c.0;
        }
        activate(&mut s, h);
        assert!(!steps(&s).contains(&Step::Stop), "at least one");
        let (a, b) = if card(miss).0 < card(hit).0 { (miss, hit) } else { (hit, miss) };
        step(&mut s, Step::Card(card(a)));
        step(&mut s, Step::Card(card(b)));
        step(&mut s, Step::Stop);
        chances(&mut s);
        assert_eq!(slot(&s, p, h, 0).eggs, 1, "{name}");
        assert!(s.discard.contains(card(hit)));
        assert_eq!(s.tray_cards().count(), 3, "{name}: refilled");
    }
}

/// §AS-5.3 Satyr Tragopan (2 eggs), Red Avadavat (2 cards): give a hand card.
#[test]
fn give_a_card() {
    for name in ["Satyr Tragopan", "Red Avadavat"] {
        let (mut s, p, h) = at_offer(name, 25);
        let q = seat_after(&s, p);
        set_hand(&mut s, p, &["Mallard"]);
        activate(&mut s, h);
        step(&mut s, Step::Seat(Seat(q)));
        step(&mut s, Step::Card(card("Mallard")));
        assert!(s.players[q as usize].hand.contains(card("Mallard")), "{name}");
        assert!(s.players[p as usize].seen.contains(card("Mallard")), "the giver knows it");
        if name == "Satyr Tragopan" {
            assert_eq!(slot(&s, p, h, 0).eggs, 2);
        } else {
            assert!(matches!(top(&s), Frame::DrawCards { left: 2, .. }));
        }
    }
}

/// §AS-5.3 Common Iora: 1 egg on another bird in this column.
#[test]
fn common_iora() {
    let (mut s, p, h) = at_offer("Common Iora", 26);
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 0);
    put(&mut s, p, Habitat::Wetland, "Mallard", 0);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0), Step::Slot(Habitat::Wetland, 0)]);
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    assert_eq!(slot(&s, p, Habitat::Wetland, 0).eggs, 1);
}

/// §AS-5.3 Desert Finch (per other [grassland] bird), Asian Emerald Dove (2
/// on each other bird in the column), WHEN PLAYED.
#[test]
fn when_played_eggs() {
    let mut s = asia(27);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 1);
    put(&mut s, p, Habitat::Grassland, "Mallard", 0);
    play(&mut s, p, "Desert Finch", Habitat::Grassland);
    assert_eq!(slot(&s, p, Habitat::Grassland, 2).eggs, 2);

    let mut s = asia(27);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Mallard", 0); // column 0, room 4
    put(&mut s, p, Habitat::Wetland, "Wood Duck", 0); // column 0
    play(&mut s, p, "Asian Emerald Dove", Habitat::Forest);
    assert_eq!((slot(&s, p, Habitat::Grassland, 0).eggs, slot(&s, p, Habitat::Wetland, 0).eggs), (2, 2));
}

// ---------------------------------------------------------------------------
// §AS-5.4 cards and flocking
// ---------------------------------------------------------------------------

/// §AS-5.4 Brambling (tuck 0-2), Twite (tuck exactly 2), Common Teal (per 3
/// [wetland] eggs, then tuck up to 2), round end.
#[test]
fn round_end_draw_and_tuck() {
    let mut s = asia(28);
    put(&mut s, 0, Habitat::Forest, "Brambling", 0);
    put(&mut s, 0, Habitat::Grassland, "Twite", 0);
    put(&mut s, 0, Habitat::Wetland, "Common Teal", 0);
    put(&mut s, 0, Habitat::Wetland, "Mallard", 3);
    clear_hand(&mut s, 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    chances(&mut s);
    assert_eq!(hand_len(&s, 0), 2);
    assert!(steps(&s).contains(&Step::Stop), "Brambling may tuck none");
    step(&mut s, Step::Stop);
    teal_slot(&mut s, 0, Habitat::Grassland, 0);
    chances(&mut s);
    assert_eq!(hand_len(&s, 0), 4);
    assert!(!steps(&s).contains(&Step::Stop), "Twite must tuck 2");
    let c = steps(&s)[0];
    step(&mut s, c);
    assert!(!steps(&s).contains(&Step::Stop));
    let c = steps(&s)[0];
    step(&mut s, c);
    assert_eq!(slot(&s, 0, Habitat::Grassland, 0).tucked, 2);
    teal_slot(&mut s, 0, Habitat::Wetland, 0);
    chances(&mut s);
    assert_eq!(hand_len(&s, 0), 3, "3 eggs: 1 card");
    step(&mut s, Step::Stop);
}

/// §AS-5.4 Mandarin Duck (keep, tuck, give), Ruddy Shelduck (keep, tuck).
#[test]
fn draw5_deal() {
    for name in ["Mandarin Duck", "Ruddy Shelduck"] {
        let mut s = asia(29);
        put(&mut s, 0, Habitat::Wetland, name, 0);
        clear_hand(&mut s, 0);
        round_end(&mut s, 0);
        teal_slot(&mut s, 0, Habitat::Wetland, 0);
        chances(&mut s);
        assert_eq!(s.drawn.len(), 5, "{name}");
        let drawn = s.drawn;
        let c = steps(&s)[0];
        step(&mut s, c); // keep
        let c = steps(&s)[0];
        step(&mut s, c); // tuck
        assert_eq!(slot(&s, 0, Habitat::Wetland, 0).tucked, 1);
        if name == "Mandarin Duck" {
            step(&mut s, Step::Seat(Seat(1)));
            let c = steps(&s)[0];
            step(&mut s, c);
            assert_eq!(drawn.intersect(&s.discard).len(), 2);
            assert!(s.players[1].hand.contains(c.card()));
        } else {
            assert_eq!(drawn.intersect(&s.discard).len(), 3);
        }
        assert!(s.drawn.is_empty());
        assert_eq!(hand_len(&s, 0), 1, "{name}");
    }
}

trait StepCard {
    fn card(self) -> CardId;
}
impl StepCard for Step {
    fn card(self) -> CardId {
        match self {
            Step::Card(c) => c,
            s => panic!("{s:?}"),
        }
    }
}

/// §AS-5.4 Common Sandpiper ([wetland] birds with an egg), Little Grebe
/// (column birds with an egg): draw that many, keep 1.
#[test]
fn draw_per_egg_keep_one() {
    let (mut s, p, h) = at_offer("Common Sandpiper", 30);
    put(&mut s, p, Habitat::Wetland, "Mallard", 1);
    put(&mut s, p, Habitat::Wetland, "Wood Duck", 1);
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::DrawCards { left: 2, .. }), "{:?}", top(&s));

    let (mut s, p, h) = at_offer("Little Grebe", 30);
    s.players[p as usize].mat[h as usize][0].eggs = 1;
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 1);
    put(&mut s, p, Habitat::Grassland, "Mallard", 0);
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::DrawCards { left: 2, .. }), "{:?}", top(&s));
    step(&mut s, Step::Deck);
    chances(&mut s);
    step(&mut s, Step::Deck);
    chances(&mut s);
    let h0 = hand_len(&s, p);
    let c = steps(&s)[0];
    step(&mut s, c);
    assert_eq!(hand_len(&s, p), h0 + 1);
    assert!(s.drawn.is_empty());
}

/// §AS-5.4 Little Egret ([wetland]), Plumbeous Redstart ([invertebrate] or
/// [seed]): the others keep their card only if it passes; it is shown.
#[test]
fn others_keep_if() {
    for (name, ok, bad) in [("Little Egret", "Mallard", "Wild Turkey"), ("Plumbeous Redstart", "Wild Turkey", "Osprey")] {
        let (mut s, p, h) = at_offer(name, 31);
        let (a, b) = (seat_after(&s, p), seat_before(&s, p));
        clear_hand(&mut s, a);
        clear_hand(&mut s, b);
        activate(&mut s, h);
        draw_this(&mut s, "Wood Duck"); // own draw
        draw_this(&mut s, ok);
        draw_this(&mut s, bad);
        assert!(s.players[a as usize].hand_public.contains(card(ok)), "{name}: kept and shown");
        assert!(s.players[b as usize].hand.is_empty(), "{name}");
        assert!(s.discard.contains(card(bad)), "{name}");
    }
}

/// §AS-5.4 Yellow Bittern: the middle tray card only.
#[test]
fn yellow_bittern() {
    let (mut s, p, h) = at_offer("Yellow Bittern", 32);
    let mid = s.tray[1];
    s.tray[1] = NO_BIRD;
    s.discard.insert(CardId(mid));
    // Draw cards: take nothing, so the middle slot stays empty.
    assert!(!offered(&mut s, h));
    let (mut s, p2, h) = at_offer("Yellow Bittern", 32);
    let mid = CardId(s.tray[1]);
    activate(&mut s, h);
    assert!(s.players[p2 as usize].hand.contains(mid));
    let _ = p;
}

/// §AS-5.4 Sarus Crane: each player may discard 1 egg to draw from the deck.
#[test]
fn sarus_crane() {
    let (mut s, p, h) = at_offer("Sarus Crane", 33);
    s.players[p as usize].mat[h as usize][0].eggs = 1;
    activate(&mut s, h);
    let h0 = hand_len(&s, p);
    step(&mut s, Step::Slot(h, 0));
    chances(&mut s);
    assert_eq!(hand_len(&s, p), h0 + 1);
    assert_eq!(slot(&s, p, h, 0).eggs, 0);
}

/// §AS-5.4 Green Bee-Eater: tuck a tray bird with [invertebrate] in its cost.
#[test]
fn green_bee_eater() {
    let (mut s, p, h) = at_offer("Green Bee-Eater", 34);
    for (k, n) in [(0, "Mallard"), (1, "Blue-Gray Gnatcatcher"), (2, "Wild Turkey")] {
        let c = card(n);
        detach(&mut s, c);
        s.tray[k] = c.0;
    }
    activate(&mut s, h);
    let inv: Vec<Step> = ["Mallard", "Blue-Gray Gnatcatcher", "Wild Turkey"]
        .iter()
        .filter(|n| bird(card(n)).cost.food[0] > 0)
        .map(|n| Step::Card(card(n)))
        .collect();
    let mut ls = steps(&s);
    ls.sort();
    let mut want = inv.clone();
    want.sort();
    assert_eq!(ls, want);
    step(&mut s, inv[0]);
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
}

/// §AS-3.10 Grandala: tuck from the deck if an egg went on it this turn.
#[test]
fn grandala() {
    let (mut s, p, h) = at_offer("Grandala", 35);
    step(&mut s, EGGS);
    // Lay one egg on the Grandala, then stop.
    step(&mut s, Step::Slot(h, 0));
    step(&mut s, Step::Stop);
    drive_until(&mut s, |s| is_offer(s) || turn_over(s));
    assert!(is_offer(&s));
    step(&mut s, Step::Yes);
    chances(&mut s);
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    // No egg this turn: not offered.
    let (mut s, _, h) = at_offer("Grandala", 35);
    assert!(!offered(&mut s, h));
}

/// §AS-5.4 Eurasian Coot, Baya Weaver (egg), Rosy Starling ([invertebrate]):
/// tuck up to 3 from hand.
#[test]
fn tuck_up_to_three() {
    for name in ["Eurasian Coot", "Baya Weaver", "Rosy Starling"] {
        let (mut s, p, h) = at_offer(name, 36);
        let cs = set_hand(&mut s, p, &["Mallard", "Wild Turkey"]);
        let mut cs = cs;
        cs.sort();
        let inv = food(&s, p)[0];
        activate(&mut s, h);
        assert!(!steps(&s).contains(&Step::Stop), "{name}: the offer was the decline");
        step(&mut s, Step::Card(cs[0]));
        step(&mut s, Step::Stop);
        assert_eq!(slot(&s, p, h, 0).tucked, 1, "{name}");
        match name {
            "Baya Weaver" => assert_eq!(slot(&s, p, h, 0).eggs, 1),
            "Rosy Starling" => assert_eq!(food(&s, p)[0], inv + 1),
            _ => {}
        }
    }
}

/// §AS-5.4 Ibisbill, Indian Peafowl: all players draw from the deck.
#[test]
fn all_players_draw() {
    let mut s = asia(37);
    let p = s.active.0;
    let hands: Vec<u32> = (0..3).map(|q| hand_len(&s, q)).collect();
    let inv: Vec<u8> = (0..3).map(|q| food(&s, q)[0]).collect();
    play(&mut s, p, "Ibisbill", Habitat::Wetland);
    accept_white(&mut s);
    chances(&mut s);
    for q in 0..3u8 {
        let extra = if q == p { 1 } else { 0 };
        assert_eq!(hand_len(&s, q), hands[q as usize] + 1 + extra);
        assert_eq!(food(&s, q)[0], inv[q as usize] + 1);
    }
    let mut s = asia(37);
    let p = s.active.0;
    let hands: Vec<u32> = (0..3).map(|q| hand_len(&s, q)).collect();
    play(&mut s, p, "Indian Peafowl", Habitat::Forest);
    accept_white(&mut s);
    chances(&mut s);
    assert!(matches!(top(&s), Frame::DrawCards { left: 1, .. }), "the extra card: tray or deck");
    for q in 0..3u8 {
        if q != p {
            assert_eq!(hand_len(&s, q), hands[q as usize] + 2);
        }
    }
}

/// §AS-5.4 Smew: draw 4, tuck 2, keep 2.
#[test]
fn smew() {
    let mut s = asia(38);
    let p = s.active.0;
    play(&mut s, p, "Smew", Habitat::Wetland);
    let h0 = hand_len(&s, p);
    for _ in 0..4 {
        step(&mut s, Step::Deck);
        chances(&mut s);
    }
    assert_eq!(s.drawn.len(), 4);
    let c = steps(&s)[0];
    step(&mut s, c);
    let c = steps(&s)[0];
    step(&mut s, c);
    assert_eq!(slot(&s, p, Habitat::Wetland, 0).tucked, 2);
    assert_eq!(hand_len(&s, p), h0 + 2);
    assert!(s.drawn.is_empty());
}

/// §AS-5.4 Great Hornbill: all players may tuck under and/or cache [fruit]
/// on a [forest] bird.
#[test]
fn great_hornbill() {
    let (mut s, p, h) = at_offer("Great Hornbill", 39);
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 0);
    set_hand(&mut s, p, &["Mallard"]);
    s.players[p as usize].food[Food::Fruit as usize] = 1;
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Slot(h, 0), Step::Slot(h, 1), Step::Stop]);
    step(&mut s, Step::Slot(h, 1));
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(slot(&s, p, h, 1).tucked, 1);
    step(&mut s, Step::Yes);
    assert_eq!(cached(&s, p, h, 0, Food::Fruit), 1);
}

/// §AS-3.6 Blue Rock-Thrush (left), Spotted Dove (right): move the card to a
/// neighbour's mat, then draw 3.
#[test]
fn move_to_neighbour() {
    for (name, left) in [("Blue Rock-Thrush", true), ("Spotted Dove", false)] {
        let (mut s, p, h) = at_offer(name, 40);
        let q = if left { seat_after(&s, p) } else { seat_before(&s, p) };
        s.players[p as usize].mat[h as usize][0].eggs = 1;
        s.players[p as usize].mat[h as usize][0].tucked = 1;
        let tc = s.deck.iter().next().unwrap();
        s.deck.remove(tc);
        s.tucked.insert(tc);
        activate(&mut s, h);
        step(&mut s, Step::Habitat(Habitat::Wetland));
        assert_eq!(s.players[p as usize].birds_in(h), 0, "{name}");
        let moved = slot(&s, q, Habitat::Wetland, s.players[q as usize].birds_in(Habitat::Wetland) - 1);
        assert_eq!((moved.bird, moved.eggs, moved.tucked), (card(name).0, 0, 0), "{name}: only the card");
        assert_eq!(s.tucked_lost, 1);
        assert!(matches!(top(&s), Frame::DrawCards { left: 3, .. }));
    }
}

// ---------------------------------------------------------------------------
// §AS-5.5 hunting and fishing
// ---------------------------------------------------------------------------

/// §AS-3.2 Brahminy Kite, Forest Owlet, Purple Heron, White-Throated
/// Kingfisher: push your luck.
#[test]
fn push_your_luck() {
    for (name, dice, hit) in [
        ("Brahminy Kite", 3u8, Food::Rodent),
        ("Forest Owlet", 2, Food::Invertebrate),
        ("Purple Heron", 2, Food::Fish),
        ("White-Throated Kingfisher", 1, Food::Fish),
    ] {
        let (mut s, p, h) = at_offer(name, 41);
        set_feeder(&mut s, &[Face::Seed, Face::Seed]); // 3 dice outside
        activate(&mut s, h);
        assert!(matches!(top(&s), Frame::Power(PFrame::DicePick { k, .. }) if k == dice), "{name}");
        step(&mut s, Step::Stop); // all from outside
        force(&mut s, Outcome::Count(1 << hit as u8));
        assert_eq!(cached(&s, p, h, 0, hit), 1, "{name}");
        step(&mut s, Step::Yes);
        force(&mut s, Outcome::Count(1 << hit as u8));
        assert_eq!(cached(&s, p, h, 0, hit), 2);
        step(&mut s, Step::Yes);
        force(&mut s, Outcome::Count(0));
        assert_eq!(slot(&s, p, h, 0).cached_total(), 0, "{name}: a miss returns it all");
    }
}

/// §AS-5.5 Eurasian Kestrel, Rhinoceros Auklet, Sri Lanka Frogmouth: roll
/// any dice, cache 1; Auklet / Frogmouth then card-for-food for all.
#[test]
fn roll_any_cache() {
    for (name, dice, f) in [
        ("Eurasian Kestrel", 3u8, Food::Rodent),
        ("Rhinoceros Auklet", 2, Food::Fish),
        ("Sri Lanka Frogmouth", 1, Food::Invertebrate),
    ] {
        let (mut s, p, h) = at_offer(name, 42);
        set_hand(&mut s, p, &["Mallard"]);
        set_feeder(&mut s, &[Face::Seed]);
        activate(&mut s, h);
        assert!(matches!(top(&s), Frame::Power(PFrame::DicePick { k, .. }) if k == dice), "{name}");
        drive_until(&mut s, |s| engine::node(s) == Node::Chance && matches!(top(s), Frame::RollDice { .. }));
        force(&mut s, Outcome::Count(1 << f as u8));
        assert_eq!(cached(&s, p, h, 0, f), 1, "{name}");
        if name != "Eurasian Kestrel" {
            assert!(matches!(top(&s), Frame::Power(PFrame::CardForFood { p: q, .. }) if q.0 == p), "{name}");
            let f0 = food(&s, p)[f as usize];
            step(&mut s, Step::Card(card("Mallard")));
            assert_eq!(food(&s, p)[f as usize], f0 + 1);
        }
    }
}

/// §AS-5.5 Great Cormorant: may move a cached [fish] to the supply, then roll.
#[test]
fn great_cormorant() {
    let (mut s, p, h) = at_offer("Great Cormorant", 43);
    s.players[p as usize].mat[h as usize][0].cached[Food::Fish as usize] = 1;
    activate(&mut s, h);
    let f0 = food(&s, p)[2];
    step(&mut s, Step::Yes);
    assert_eq!((food(&s, p)[2], cached(&s, p, h, 0, Food::Fish)), (f0 + 1, 0));
    assert!(matches!(top(&s), Frame::Power(PFrame::DicePick { k: 2, .. })));
}

/// §AS-5.5 Stork-Billed Kingfisher: 1 die rolled once per [wetland] bird.
#[test]
fn stork_billed_kingfisher() {
    let (mut s, p, h) = at_offer("Stork-Billed Kingfisher", 44);
    put(&mut s, p, h, "Trumpeter Swan", 0);
    set_feeder(&mut s, &[Face::Seed]);
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::Power(PFrame::DicePick { k: 1, n: 2, .. })), "{:?}", top(&s));
    drive_until(&mut s, |s| matches!(top(s), Frame::RollDice { .. }));
    force(&mut s, Outcome::Count(1 << Food::Fish as u8));
    step(&mut s, Step::Yes);
    assert_eq!(cached(&s, p, h, 0, Food::Fish), 1);
}

/// §AS-3.3 Eurasian Eagle-Owl, Eurasian Marsh-Harrier: draw while under 110 cm.
#[test]
fn wingspan_push_your_luck() {
    for name in ["Eurasian Eagle-Owl", "Eurasian Marsh-Harrier"] {
        let (mut s, p, h) = at_offer(name, 45);
        activate(&mut s, h);
        draw_this(&mut s, "Blue-Gray Gnatcatcher"); // 15 cm
        assert!(s.held_public.contains(card("Blue-Gray Gnatcatcher")), "revealed");
        step(&mut s, Step::Yes);
        draw_this(&mut s, "Mallard"); // 89 cm: 104 total
        step(&mut s, Step::No);
        assert_eq!(slot(&s, p, h, 0).tucked, 2, "{name}");
        let (mut s, p, h) = at_offer(name, 45);
        activate(&mut s, h);
        draw_this(&mut s, "Mallard");
        step(&mut s, Step::Yes);
        draw_this(&mut s, "Wood Duck"); // 76 cm: over
        assert_eq!(slot(&s, p, h, 0).tucked, 0, "{name}: failed");
        assert!(s.discard.contains(card("Wood Duck")) && s.discard.contains(card("Mallard")));
    }
}

/// §AS-5.5 Oriental Bay-Owl (round end): the brown powers of your other predators.
#[test]
fn oriental_bay_owl() {
    let mut s = asia(46);
    put(&mut s, 0, Habitat::Forest, "Oriental Bay-Owl", 0);
    put(&mut s, 0, Habitat::Forest, "Eurasian Kestrel", 0);
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 1), Step::Stop]);
    step(&mut s, Step::Slot(Habitat::Forest, 1));
    assert!(matches!(top(&s), Frame::Power(PFrame::DicePick { k: 3, .. })));
}

/// §AS-5.5 Philippine Eagle (round end): 3+ [rodent] in up to 3 rolls draws 2
/// bonus cards (keep 1); the feeder is reset.
#[test]
fn philippine_eagle() {
    let mut s = asia(47);
    put(&mut s, 0, Habitat::Forest, "Philippine Eagle", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    force(&mut s, Outcome::Count(1));
    assert!(matches!(top(&s), Frame::RollDice { n: 4, k: 1, .. }), "reroll the 4 others: {:?}", top(&s));
    force(&mut s, Outcome::Count(2));
    let b0 = s.players[0].bonus.len();
    assert!(matches!(top(&s), Frame::DrawBonus { .. }));
    chances(&mut s);
    let b = steps(&s)[0];
    step(&mut s, b);
    assert_eq!(s.players[0].bonus.len(), b0 + 1);
}

// ---------------------------------------------------------------------------
// §AS-5.6 bonus cards
// ---------------------------------------------------------------------------

/// §AS-5.6 White-Headed Duck: draw 3 bonus cards, keep 1.
#[test]
fn white_headed_duck() {
    let mut s = asia(48);
    let p = s.active.0;
    let b0 = s.players[p as usize].bonus.len();
    play(&mut s, p, "White-Headed Duck", Habitat::Wetland);
    chances(&mut s);
    assert_eq!(steps(&s).len(), 3);
    let b = steps(&s)[0];
    step(&mut s, b);
    assert_eq!(s.players[p as usize].bonus.len(), b0 + 1);
}

/// §AS-5.6 Crested Ibis, Spoon-Billed Sandpiper: you draw 2 keep 1; others
/// may pay 2 resources to do the same.
#[test]
fn bonus_for_resources() {
    for name in ["Crested Ibis", "Spoon-Billed Sandpiper"] {
        let mut s = asia(49);
        let p = s.active.0;
        let q = seat_after(&s, p);
        s.players[q as usize].food = [1, 0, 0, 0, 0, 0];
        put(&mut s, q, Habitat::Forest, "Wild Turkey", 1);
        clear_hand(&mut s, q);
        play(&mut s, p, name, Habitat::Wetland);
        accept_white(&mut s);
        chances(&mut s);
        let b = steps(&s)[0];
        step(&mut s, b);
        assert!(matches!(top(&s), Frame::Power(PFrame::ResourcePay { p: x, left: 2, .. }) if x.0 == q), "{name}");
        assert_eq!(steps(&s), vec![Step::Food(Food::Invertebrate), Step::Stop], "{name}: food, then the egg");
        step(&mut s, Step::Food(Food::Invertebrate));
        assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 0)]);
        step(&mut s, Step::Slot(Habitat::Forest, 0));
        chances(&mut s);
        let bq = s.players[q as usize].bonus.len();
        let b = steps(&s)[0];
        step(&mut s, b);
        assert_eq!(s.players[q as usize].bonus.len(), bq + 1, "{name}");
        // The third player declines.
        assert!(matches!(top(&s), Frame::Power(PFrame::ResourcePay { .. })));
        step(&mut s, Step::Stop);
    }
}

/// §AS-3.7 Great Indian Bustard (cache [seed], keep it), Red-Crowned Crane
/// (cache, discard it, draw a new one).
#[test]
fn score_a_bonus_card_now() {
    for (name, swap) in [("Great Indian Bustard", false), ("Red-Crowned Crane", true)] {
        let mut s = asia(50);
        let p = s.active.0;
        let h = home(name);
        let vl = wingspan::ids::BonusId(wingspan::data::BONUS_CARDS.iter().position(|b| b.name == "Visionary Leader").unwrap() as u8);
        for b in s.players[p as usize].bonus.iter().collect::<Vec<_>>() {
            s.players[p as usize].bonus.remove(b);
            s.bonus_deck.insert(b);
        }
        s.bonus_deck.remove(vl);
        s.bonus_discard.remove(vl);
        for q in 0..3 {
            s.players[q].bonus.remove(vl);
        }
        s.players[p as usize].bonus.insert(vl);
        set_hand(&mut s, p, &["Mallard", "Wood Duck", "Wild Turkey", "Killdeer", "Osprey", "Bald Eagle"]);
        play(&mut s, p, name, h); // 5 cards left in hand: 4 points
        // The Crane discards the card, so it may decline ([DECISION] A9).
        let want = if swap { vec![Step::Bonus(vl), Step::Stop] } else { vec![Step::Bonus(vl)] };
        assert_eq!(steps(&s), want);
        step(&mut s, Step::Bonus(vl));
        let f = if swap { Food::Rodent } else { Food::Seed };
        assert_eq!(cached(&s, p, h, 0, f), 4, "{name}");
        if swap {
            assert!(s.bonus_discard.contains(vl));
        } else {
            assert!(s.players[p as usize].bonus.contains(vl) && s.bonus_public.contains(vl));
        }
    }
}

/// §AS-3.8 Greater Adjutant (left), Indian Vulture (right), game end.
#[test]
fn copy_a_bonus_card() {
    for (name, left) in [("Greater Adjutant", true), ("Indian Vulture", false)] {
        let mut s = asia(51);
        let h = home(name);
        put(&mut s, 0, h, name, 0);
        let q = if left { 1 } else { 2 };
        let b = s.players[q].bonus.iter().next().unwrap();
        game_end(&mut s, 0);
        teal_slot(&mut s, 0, h, 0);
        assert!(s.bonus_public.contains(b), "{name}: shown");
        assert!(steps(&s).contains(&Step::Bonus(b)));
        step(&mut s, Step::Bonus(b));
        assert_eq!(s.players[0].copied[0], b.0, "{name}");
    }
}

// ---------------------------------------------------------------------------
// §AS-5.7 other
// ---------------------------------------------------------------------------

/// §AS-3.9 Rose-Ringed Parakeet: copy a neighbour's WHEN PLAYED power.
#[test]
fn rose_ringed_parakeet() {
    let mut s = asia(52);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Grassland, "American Goldfinch", 0); // gain 3 [seed]
    put(&mut s, q, Habitat::Grassland, "Small Minivet", 0);
    play(&mut s, p, "Rose-Ringed Parakeet", Habitat::Forest);
    assert!(matches!(top(&s), Frame::Power(PFrame::CopyWhiteSeat { .. })), "{:?}", top(&s));
    assert!(steps(&s).contains(&Step::Stop));
    step(&mut s, Step::Seat(Seat(q)));
    let seed = food(&s, p)[1];
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(food(&s, p)[1], seed + 3);
}

/// §AS-5.7 Common Myna: copy a brown power in the left player's [grassland].
#[test]
fn common_myna() {
    let (mut s, p, h) = at_offer("Common Myna", 53);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Grassland, "Red Junglefowl", 0);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0)]);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(slot(&s, p, h, 0).eggs, 1, "the egg goes on the Myna");
}

/// §AS-2.3 Black-Naped Oriole (round end): [wild], an egg, a card.
#[test]
fn black_naped_oriole() {
    let mut s = asia(54);
    put(&mut s, 0, Habitat::Forest, "Black-Naped Oriole", 0);
    s.players[0].cubes_on = [1, 1, 1, 1];
    let h0 = hand_len(&s, 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    step(&mut s, Step::Food(Food::Fish));
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    chances(&mut s);
    assert_eq!((slot(&s, 0, Habitat::Forest, 0).eggs, hand_len(&s, 0)), (1, h0 + 1));
}

/// §AS-5.7 Small Minivet ([invertebrate] or an egg), Trumpeter Finch ([seed]
/// or an egg): play another bird, ignoring one of them.
#[test]
fn play_ignoring() {
    for (name, h, f, other) in [
        ("Small Minivet", Habitat::Forest, Food::Invertebrate, "Blue-Gray Gnatcatcher"),
        ("Trumpeter Finch", Habitat::Grassland, Food::Seed, "Dickcissel"),
    ] {
        assert!(bird(card(other)).cost.food[f as usize] > 0, "{other}");
        let mut s = asia(55);
        let p = s.active.0;
        put(&mut s, p, h, "Wild Turkey", 2);
        s.players[p as usize].food = [0; N_FOOD];
        play(&mut s, p, name, h); // column 1: 1 egg
        give(&mut s, p, other);
        // Pay the other bird's food except the named one: only "ignore the
        // food" works, so no question is asked.
        afford(&mut s, p, other);
        s.players[p as usize].food[f as usize] -= 1;
        s.players[p as usize].mat[h as usize][0].eggs = 2;
        assert!(matches!(top(&s), Frame::PlayPick { src: PlaySrc::Ignore(..), .. }), "{:?}", top(&s));
        step(&mut s, Step::Card(card(other)));
        // Column 2 costs 1 egg: both discounts possible once food is there.
        assert!(matches!(top(&s), Frame::PlayEggs { src: PlaySrc::ExtraFood(..), .. }), "{name}: {:?}", top(&s));
        pay_through(&mut s, h);
        assert_eq!(s.players[p as usize].birds_in(h), 3, "{name}");
        assert_eq!(slot(&s, p, h, 0).eggs, 1, "{name}: the egg cost was paid");
    }
}

/// Every Asia bird has an encoding (DESIGN.md §4).
#[test]
fn every_asia_bird_is_encoded() {
    let n = BIRDS.iter().filter(|b| b.set == Set::Asia).count();
    assert_eq!(n, 90);
    for (i, b) in BIRDS.iter().enumerate() {
        if b.set == Set::Asia {
            assert!(wingspan::data::powers::asia_power(b.name).is_some(), "{} has no encoding", b.name);
            let _ = power::power_of(CardId(i as u16));
        }
    }
    let _ = is_power;
}

// ---------------------------------------------------------------------------
// Review fixes (Asia review)
// ---------------------------------------------------------------------------

/// A European + Asia game (for the E17 / E4 interactions), neutral goals.
fn eu_asia(seed: u64) -> GameState {
    let mut s = to_first_turn_cfg(wingspan::Config::with_sets(3, &[Set::European, Set::Asia]), seed);
    s.goals = [wingspan::data::Goal::TotalBirds; 4];
    s
}

/// §AS-5.4 Great Hornbill with an empty hand: the "and/or cache 1 [fruit]"
/// part is still offered.
#[test]
fn great_hornbill_empty_hand_still_caches() {
    let (mut s, p, h) = at_offer("Great Hornbill", 39);
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 0);
    clear_hand(&mut s, p);
    s.players[p as usize].food[Food::Fruit as usize] = 1;
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::Power(PFrame::CacheOpt { p: x, .. }) if x.0 == p), "{:?}", top(&s));
    assert_eq!(steps(&s), vec![Step::Yes, Step::No]);
    step(&mut s, Step::Yes);
    assert_eq!(cached(&s, p, h, 0, Food::Fruit), 1);
}

/// [DECISION] A23 (revised): Golden Pheasant, Ibisbill, Indian Peafowl,
/// Crested Ibis, Spoon-Billed Sandpiper change what others get, so they are
/// offered (Q11); declining does nothing.
#[test]
fn white_all_player_powers_are_offered() {
    for name in ["Golden Pheasant", "Ibisbill", "Indian Peafowl", "Crested Ibis", "Spoon-Billed Sandpiper"] {
        let h = home(name);
        let mut s = asia(37);
        let p = s.active.0;
        for (q, n) in ["Mallard", "Wood Duck", "Canvasback"].iter().enumerate() {
            put(&mut s, q as u8, Habitat::Wetland, n, 2);
        }
        play(&mut s, p, name, h);
        assert!(matches!(top(&s), Frame::Power(PFrame::OfferWhite { .. })), "{name}: {:?}", top(&s));
        let hands: Vec<u32> = (0..3).map(|q| hand_len(&s, q)).collect();
        let foods: Vec<[u8; N_FOOD]> = (0..3).map(|q| food(&s, q)).collect();
        let bonus: Vec<u32> = (0..3).map(|q| s.players[q].bonus.len()).collect();
        let eggs: Vec<u32> = (0..3).map(|q| s.players[q].total_eggs()).collect();
        step(&mut s, Step::No);
        drive_until(&mut s, turn_over);
        for q in 0..3u8 {
            assert_eq!(hand_len(&s, q), hands[q as usize], "{name}");
            assert_eq!(food(&s, q), foods[q as usize], "{name}");
            assert_eq!(s.players[q as usize].bonus.len(), bonus[q as usize], "{name}");
            assert_eq!(s.players[q as usize].total_eggs(), eggs[q as usize], "{name}");
        }
    }
}

/// [DECISION] A9 (revised): Red-Crowned Crane may decline (it discards the
/// scored card); declining keeps the card and caches nothing.
#[test]
fn red_crowned_crane_may_decline() {
    let mut s = asia(50);
    let p = s.active.0;
    let h = home("Red-Crowned Crane");
    let b0: Vec<_> = s.players[p as usize].bonus.iter().collect();
    assert!(!b0.is_empty());
    play(&mut s, p, "Red-Crowned Crane", h);
    assert!(steps(&s).contains(&Step::Stop));
    step(&mut s, Step::Stop);
    assert_eq!(s.players[p as usize].bonus.iter().collect::<Vec<_>>(), b0);
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 0);
}

/// E17 for Himalayan Monal: everyone's [seed] stays, but the owner may skip
/// its egg while an egg can hurt.
#[test]
fn himalayan_monal_egg_declinable_when_it_can_hurt() {
    for hurt in [false, true] {
        let mut s = eu_asia(9);
        if hurt {
            s.goals[3] = wingspan::data::Goal::BirdsNoEggs;
        }
        let p = s.active.0;
        let h = home("Himalayan Monal");
        put(&mut s, p, h, "Himalayan Monal", 0);
        let seeds: Vec<u8> = (0..3).map(|q| food(&s, q)[1]).collect();
        activate(&mut s, h);
        assert_eq!(steps(&s).contains(&Step::Stop), hurt, "hurt {hurt}: {:?}", steps(&s));
        if hurt {
            step(&mut s, Step::Stop);
            assert_eq!(slot(&s, p, h, 0).eggs, 0);
        }
        for q in 0..3u8 {
            assert_eq!(food(&s, q)[1], seeds[q as usize] + 1);
        }
    }
}

/// [DECISION] A13 (revised): Crested Lark's [seed] comes from the supply,
/// never from a Coal Tit cache (N:Crested Lark).
#[test]
fn crested_lark_seed_from_supply_only() {
    for supply in [0u8, 1] {
        let mut s = eu_asia(23);
        let p = s.active.0;
        let h = home("Crested Lark");
        put(&mut s, p, h, "Crested Lark", 0);
        put(&mut s, p, Habitat::Forest, "Coal Tit", 0);
        s.players[p as usize].mat[Habitat::Forest as usize][0].cached[Food::Seed as usize] = 1;
        s.players[p as usize].food = [0, supply, 0, 0, 0, 0];
        let mut t = s;
        if supply == 0 {
            assert!(!offered(&mut t, h), "a cached seed cannot pay");
            continue;
        }
        activate(&mut s, h);
        assert!(!matches!(top(&s), Frame::Power(PFrame::SeedSource { .. })));
        assert_eq!(food(&s, p)[1], 0);
        assert_eq!(s.players[p as usize].slot(Habitat::Forest, 0).cached[Food::Seed as usize], 1);
        assert_eq!(slot(&s, p, h, 0).eggs, 1);
    }
}

/// [DECISION] A10 (revised): food cached "on a bird" of the engine's choice
/// avoids Spotted Dove / Blue Rock-Thrush, which lose it if they move.
#[test]
fn cache_target_avoids_birds_that_may_move() {
    let mut s = asia(17);
    put(&mut s, 0, Habitat::Grassland, "Spotted Dove", 0);
    put(&mut s, 0, Habitat::Grassland, "House Crow", 0);
    s.players[0].food = [1, 0, 0, 0, 0, 0];
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Grassland, 1);
    step(&mut s, Step::Food(Food::Invertebrate));
    assert_eq!(cached(&s, 0, Habitat::Grassland, 0, Food::Invertebrate), 0, "not on the Dove");
    assert_eq!(cached(&s, 0, Habitat::Grassland, 1, Food::Invertebrate), 1);
}

/// The encoder counts an opponent's copied Visionary Leader with their true
/// (public) hand size, not the observer's view of the visible cards.
#[test]
fn encoder_copied_hand_bonus_uses_hand_size() {
    let mut s = asia(12);
    let q = 1u8;
    set_hand(&mut s, q, &["Mallard", "Wood Duck", "Wild Turkey", "Killdeer", "Osprey", "Bald Eagle"]);
    let vl = BONUS_CARDS.iter().position(|b| b.name == "Visionary Leader").unwrap() as u8;
    let without = wingspan::encode::encode(&s, Seat(0)).dense;
    s.players[q as usize].copied[0] = vl;
    let with = wingspan::encode::encode(&s, Seat(0)).dense;
    // 6 cards in hand: Visionary Leader scores 4 (5-7 cards).
    let diff: Vec<(u8, u8)> = without.iter().zip(with.iter()).filter(|(a, b)| a != b).map(|(&a, &b)| (a, b)).collect();
    assert!(diff.iter().any(|&(a, b)| a == 0 && b == 4), "{diff:?}");
    assert_eq!(wingspan::score::copied_bonus_points(&s.players[q as usize]), 4);
}

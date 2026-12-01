//! Per-bird power tests (RULES-CORE §5). Every core bird is named in some test
//! here; tools/status.py counts the names for the "power test" bar.
//! Each family test runs the scenario for every bird in the family.

mod common;
use common::*;
use rand::rngs::SmallRng;
use rand::SeedableRng;
use wingspan::data::{bird, Nest, BIRDS};
use wingspan::engine::{self, Node};
use wingspan::frame::{DrawDest, Frame, Outcome, Step};
use wingspan::ids::*;
use wingspan::power::PFrame;
use wingspan::state::*;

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

/// Resolve chance and decline every optional step until `pred` holds at the top.
fn drive_until(s: &mut GameState, pred: impl Fn(&GameState) -> bool) {
    let mut rng = SmallRng::seed_from_u64(99);
    for _ in 0..200 {
        if pred(s) {
            return;
        }
        match engine::node(s) {
            Node::Chance => {
                let o = engine::sample_chance(s, &mut rng);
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

/// The active player's turn has ended (next ChooseAction, or the tray refill).
fn turn_over(s: &GameState) -> bool {
    matches!(top(s), Frame::ChooseAction | Frame::EndTurn | Frame::DrawDeck { dest: DrawDest::Tray(_) })
}

fn is_offer(s: &GameState) -> bool {
    matches!(top(s), Frame::OfferBrown { .. })
}

/// A fresh game where `p` (the active player) has `name` alone in its home
/// habitat; returns the state at the brown-power offer for that bird.
fn at_offer(name: &str, seed: u64) -> (GameState, u8, Habitat) {
    let mut s = to_first_turn(3, seed);
    let p = s.active.0;
    let h = home(name);
    put(&mut s, p, h, name, 0);
    (s, p, h)
}

fn activate(s: &mut GameState, h: Habitat) {
    step(s, action_for(h));
    drive_until(s, is_offer);
    step(s, Step::Yes);
}

fn offered(s: &mut GameState, h: Habitat) -> bool {
    step(s, action_for(h));
    let mut rng = SmallRng::seed_from_u64(1);
    loop {
        if is_offer(s) {
            return true;
        }
        if matches!(top(s), Frame::EndTurn) || matches!(engine::node(s), Node::Chance) && matches!(top(s), Frame::DrawDeck { dest: DrawDest::Tray(_) }) {
            return false;
        }
        match engine::node(s) {
            Node::Chance => {
                let o = engine::sample_chance(s, &mut rng);
                engine::apply_chance(s, o)
            }
            Node::Decision(_) => {
                let ls = steps(s);
                if !ls.contains(&Step::Stop) {
                    return false; // the turn moved on to someone else's decision
                }
                step(s, Step::Stop);
            }
            Node::Terminal => return false,
        }
        if matches!(top(s), Frame::ChooseAction) || matches!(top(s), Frame::TurnStart) {
            return false;
        }
    }
}

fn food(s: &GameState, p: u8) -> [u8; N_FOOD] {
    s.players[p as usize].food
}

// ---------------------------------------------------------------------------
// Brown: food
// ---------------------------------------------------------------------------

/// §5.1 / §5.5 brown powers are offered when their row is activated.
/// §5.18 feeder gains: only dice giving a food in the mask; the dual face counts
/// as invertebrate or seed. Redstart takes any die.
#[test]
fn gain_from_feeder() {
    let cases: [(&str, &[Food]); 6] = [
        ("American Redstart", &[Food::Invertebrate, Food::Seed, Food::Fish, Food::Fruit, Food::Rodent]),
        ("Great Crested Flycatcher", &[Food::Invertebrate]),
        ("Indigo Bunting", &[Food::Invertebrate, Food::Fruit]),
        ("Western Tanager", &[Food::Invertebrate, Food::Fruit]),
        ("Rose-Breasted Grosbeak", &[Food::Seed, Food::Fruit]),
        ("Acorn Woodpecker", &[Food::Seed]),
    ];
    for (name, foods) in cases {
        let (mut s, p, h) = at_offer(name, 1);
        set_feeder(&mut s, &[Face::InvertebrateSeed, Face::Fish, Face::Fruit, Face::Rodent, Face::Seed]);
        // Use the habitat action, but take no dice from it.
        activate(&mut s, h);
        let ls = steps(&s);
        for fd in CORE_FOODS {
            let offered = ls.iter().any(|st| matches!(st, Step::Die(_, f) if *f == fd));
            assert_eq!(offered, foods.contains(&fd), "{name}: {fd:?}");
        }
        assert!(!ls.contains(&Step::Stop), "{name}: a matching die must be taken once activated");
        let _ = p;
    }
}

/// §5.18 "if available": with no matching die and a mixed feeder, nothing happens.
#[test]
fn gain_from_feeder_if_available() {
    let (mut s, _, h) = at_offer("Great Crested Flycatcher", 2);
    set_feeder(&mut s, &[Face::Fish, Face::Fruit]);
    step(&mut s, action_for(h));
    drive_until(&mut s, |s| is_offer(s) || turn_over(s));
    assert!(!is_offer(&s), "unusable: no invertebrate and the feeder is not uniform");
}

/// §5.14 "you may cache it": the gained seed goes to the supply or onto the bird.
#[test]
fn gain_seed_may_cache() {
    for name in ["Acorn Woodpecker", "Blue Jay", "Clark's Nutcracker", "Red-Bellied Woodpecker", "Red-Headed Woodpecker", "Steller's Jay"] {
        for cache in [true, false] {
            let (mut s, p, h) = at_offer(name, 3);
            set_feeder(&mut s, &[Face::Seed, Face::Seed, Face::Fish]);
            activate(&mut s, h);
            step(&mut s, Step::Die(Face::Seed, Food::Seed));
            assert!(matches!(top(&s), Frame::Power(PFrame::CacheChoice { .. })), "{name}");
            step(&mut s, if cache { Step::Yes } else { Step::No });
            let sl = s.players[p as usize].slot(h, 0);
            assert_eq!(sl.cached[Food::Seed as usize], cache as u8, "{name}");
            assert_eq!(food(&s, p)[Food::Seed as usize], !cache as u8, "{name}");
        }
    }
}

/// Gain 1 named food from the supply.
#[test]
fn gain_from_supply() {
    let cases = [
        ("Blue-Gray Gnatcatcher", Food::Invertebrate),
        ("Painted Whitestart", Food::Invertebrate),
        ("Yellow-Bellied Sapsucker", Food::Invertebrate),
        ("Spotted Towhee", Food::Seed),
        ("Northern Cardinal", Food::Fruit),
    ];
    for (name, fd) in cases {
        let (mut s, p, h) = at_offer(name, 4);
        let before = food(&s, p);
        activate(&mut s, h);
        assert_eq!(food(&s, p)[fd as usize], before[fd as usize] + 1, "{name}");
    }
}

/// All players gain 1 named food from the supply.
#[test]
fn all_players_gain_from_supply() {
    let cases = [
        ("Osprey", Food::Fish),
        ("Baltimore Oriole", Food::Fruit),
        ("Black-Chinned Hummingbird", Food::Fruit),
        ("Eastern Phoebe", Food::Invertebrate),
        ("Scissor-Tailed Flycatcher", Food::Invertebrate),
        ("Red Crossbill", Food::Seed),
    ];
    for (name, fd) in cases {
        let (mut s, _, h) = at_offer(name, 5);
        let before: Vec<u8> = (0..3).map(|q| food(&s, q)[fd as usize]).collect();
        activate(&mut s, h);
        drive_until(&mut s, |s| matches!(top(s), Frame::EndTurn) || !matches!(engine::node(s), Node::Decision(_)) || true);
        for q in 0..3u8 {
            assert!(food(&s, q)[fd as usize] >= before[q as usize] + 1, "{name} seat {q}");
        }
    }
}

/// Cache 1 seed from the supply on this bird.
#[test]
fn cache_from_supply() {
    for name in ["Carolina Chickadee", "Juniper Titmouse", "Mountain Chickadee", "Red-Breasted Nuthatch", "White-Breasted Nuthatch"] {
        let (mut s, p, h) = at_offer(name, 6);
        activate(&mut s, h);
        assert_eq!(s.players[p as usize].slot(h, 0).cached[Food::Seed as usize], 1, "{name}");
    }
}

/// §5.4 a power's cost must be payable; §5.17 egg thieves: the egg comes from one of your *other* birds; gain n wild.
#[test]
fn egg_for_wild() {
    for (name, n) in [("American Crow", 1u8), ("Black-Crowned Night-Heron", 1), ("Fish Crow", 1), ("Chihuahuan Raven", 2), ("Common Raven", 2)] {
        // Without an egg on another bird the power is not offered.
        let (mut s, p, h) = at_offer(name, 7);
        s.players[p as usize].mat[h as usize][0].eggs = 1; // egg on itself only
        assert!(!offered(&mut s, h), "{name}: needs an egg on another bird");

        let (mut s, p, h) = at_offer(name, 7);
        let other = if h == Habitat::Forest { Habitat::Wetland } else { Habitat::Forest };
        put(&mut s, p, other, "Wild Turkey", 2);
        s.players[p as usize].mat[h as usize][0].eggs = 1;
        activate(&mut s, h);
        let ls = steps(&s);
        assert!(!ls.contains(&Step::Slot(h, 0)), "{name}: not this bird");
        step(&mut s, Step::Slot(other, 0));
        let before = s.players[p as usize].total_food();
        for _ in 0..n {
            let f = steps(&s)[0];
            step(&mut s, f);
        }
        assert_eq!(s.players[p as usize].total_food(), before + n as u32, "{name}");
        assert_eq!(s.players[p as usize].slot(other, 0).eggs, 1);
    }
}

/// Green Heron: trade 1 food for 1 of a different type.
/// §5.20 Green Heron.
#[test]
fn trade() {
    let (mut s, p, h) = at_offer("Green Heron", 8);
    s.players[p as usize].food = [0, 0, 1, 0, 0, 0];
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Fish));
    assert!(!steps(&s).contains(&Step::Food(Food::Fish)), "a different type");
    step(&mut s, Step::Food(Food::Rodent));
    assert_eq!(food(&s, p), [0, 0, 0, 0, 1, 0]);
}

// ---------------------------------------------------------------------------
// Brown: eggs
// ---------------------------------------------------------------------------

#[test]
fn lay_on_this_and_any() {
    for name in ["California Quail", "Mourning Dove", "Northern Bobwhite", "Scaled Quail"] {
        let (mut s, p, h) = at_offer(name, 9);
        activate(&mut s, h);
        drive_until(&mut s, |s| !matches!(engine::node(s), Node::Decision(_)) || !matches!(top(s), Frame::Power(_)));
        assert!(s.players[p as usize].slot(h, 0).eggs >= 1, "{name}");
    }
    for name in ["Baird's Sparrow", "Cassin's Sparrow", "Chipping Sparrow", "Grasshopper Sparrow"] {
        let (mut s, p, h) = at_offer(name, 9);
        put(&mut s, p, Habitat::Wetland, "Osprey", 0);
        activate(&mut s, h);
        assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { .. })), "{name}");
        step(&mut s, Step::Slot(Habitat::Wetland, 0));
        assert_eq!(s.players[p as usize].slot(Habitat::Wetland, 0).eggs, 1, "{name}");
    }
}

/// §5.8 all players lay 1 on a matching nest; the owner may add 1 on a different bird.
#[test]
fn all_players_lay() {
    for (name, nest) in [("Lazuli Bunting", Nest::Bowl), ("Pileated Woodpecker", Nest::Cavity), ("Western Meadowlark", Nest::Ground)] {
        let (mut s, p, h) = at_offer(name, 10);
        let matching: Vec<&str> = BIRDS[..180]
            .iter()
            .filter(|b| b.nest == nest && b.name != name && b.egg_limit >= 2 && b.lives_in(Habitat::Wetland))
            .map(|b| b.name)
            .take(3)
            .collect();
        put(&mut s, p, Habitat::Wetland, matching[0], 0);
        let q = (p + 1) % 3;
        put(&mut s, q, Habitat::Wetland, matching[1], 0);
        activate(&mut s, h);
        // Owner first: lays on a matching bird, then may add one on a different one.
        let own_first = steps(&s);
        let target = *own_first.iter().find(|st| **st == Step::Slot(Habitat::Wetland, 0)).expect("owner's matching bird");
        step(&mut s, target);
        if let Frame::Power(PFrame::LayNest { p: who, .. }) = top(&s) {
            if who.0 == p {
                assert!(!steps(&s).contains(&Step::Slot(Habitat::Wetland, 0)), "{name}: second egg on a different bird");
                if let Some(&st) = steps(&s).first() {
                    step(&mut s, st);
                }
            }
        }
        // Then the opponent with a matching bird.
        assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { p: Seat(x), .. }) if x == q), "{name}: {:?}", top(&s));
        step(&mut s, Step::Slot(Habitat::Wetland, 0));
        assert_eq!(s.players[q as usize].slot(Habitat::Wetland, 0).eggs, 1, "{name}");
    }
}

// ---------------------------------------------------------------------------
// Brown: cards
// ---------------------------------------------------------------------------

/// §5.16 a power draw may take the tray or the deck.
#[test]
fn draw_cards_powers() {
    let (mut s, p, h) = at_offer("Mallard", 11);
    let before = s.players[p as usize].hand.len();
    activate(&mut s, h);
    assert!(!steps(&s).contains(&Step::Stop), "power draws are made in full");
    step(&mut s, Step::Deck);
    drive_until(&mut s, |s| engine::node(s) != Node::Chance);
    assert_eq!(s.players[p as usize].hand.len(), before + 1);
}

/// §4.7 Black Tern family: if you drew, discard 1 at the end of your turn.
#[test]
fn draw_then_discard_at_end_of_turn() {
    for (name, n) in [
        ("Black Tern", 1),
        ("Clark's Grebe", 1),
        ("Forster's Tern", 1),
        ("Common Yellowthroat", 2),
        ("Pied-Billed Grebe", 2),
        ("Red-Breasted Merganser", 2),
        ("Ruddy Duck", 2),
        ("Wood Duck", 2),
    ] {
        let (mut s, p, h) = at_offer(name, 12);
        let before = s.players[p as usize].hand.len();
        activate(&mut s, h);
        for _ in 0..n {
            let t = s.tray_cards().next().unwrap();
            step(&mut s, Step::Card(t));
        }
        assert_eq!(s.eot_discards, 1, "{name}");
        drive_until(&mut s, |s| matches!(top(s), Frame::EndTurnDiscard { .. }));
        let c = steps(&s)[0];
        step(&mut s, c);
        assert_eq!(s.players[p as usize].hand.len(), before + n - 1, "{name}");
    }
}

/// Discard 1 egg (any of your birds, this one included) to draw 2.
#[test]
fn egg_for_two_cards() {
    for name in ["Franklin's Gull", "Killdeer"] {
        let (mut s, p, h) = at_offer(name, 13);
        s.players[p as usize].mat[h as usize][0].eggs = 1;
        let before = s.players[p as usize].hand.len();
        activate(&mut s, h);
        step(&mut s, Step::Slot(h, 0));
        for _ in 0..2 {
            let t = s.tray_cards().next().unwrap();
            step(&mut s, Step::Card(t));
        }
        assert_eq!(s.players[p as usize].hand.len(), before + 2, "{name}");
        assert_eq!(s.players[p as usize].slot(h, 0).eggs, 0);
    }
}

/// All players draw 1 from the deck (deck only), starting with the active player.
#[test]
fn all_players_draw_from_deck() {
    for name in ["Canvasback", "Northern Shoveler", "Purple Gallinule", "Spotted Sandpiper", "Wilson's Snipe"] {
        let (mut s, p, h) = at_offer(name, 14);
        let before: Vec<u32> = (0..3).map(|q| s.players[q].hand.len()).collect();
        activate(&mut s, h);
        assert!(matches!(top(&s), Frame::DrawDeck { dest: DrawDest::Hand(Seat(x)) } if x == p), "{name}: active first");
        drive_until(&mut s, |s| engine::node(s) != Node::Chance);
        for q in 0..3 {
            assert_eq!(s.players[q].hand.len(), before[q] + 1, "{name} seat {q}");
        }
    }
}

/// §5.7 player(s) with the fewest wetland birds draw 1 (ties all draw).
#[test]
fn fewest_draw() {
    for name in ["American Bittern", "Common Loon"] {
        let (mut s, p, h) = at_offer(name, 15);
        // Owner has 1 wetland bird; seats p+1 and p+2 have 0: both draw, owner doesn't.
        activate(&mut s, h);
        let mut drawers = vec![];
        while let Frame::DrawCards { p: Seat(q), .. } = top(&s) {
            drawers.push(q);
            step(&mut s, Step::Deck);
            drive_until(&mut s, |s| engine::node(s) != Node::Chance);
        }
        assert_eq!(drawers, vec![(p + 1) % 3, (p + 2) % 3], "{name}");
    }
}

// ---------------------------------------------------------------------------
// Brown: flocking
// ---------------------------------------------------------------------------

#[test]
fn discard_food_tuck_two_from_deck() {
    for (name, fd) in [
        ("American White Pelican", Food::Fish),
        ("Double-Crested Cormorant", Food::Fish),
        ("Black-Bellied Whistling-Duck", Food::Seed),
        ("Canada Goose", Food::Seed),
        ("Sandhill Crane", Food::Seed),
    ] {
        let (mut s, p, h) = at_offer(name, 16);
        assert!(!offered(&mut s, h), "{name}: needs the food");
        let (mut s, p2, h) = at_offer(name, 16);
        let _ = p;
        s.players[p2 as usize].food[fd as usize] = 1;
        activate(&mut s, h);
        drive_until(&mut s, |s| engine::node(s) != Node::Chance);
        assert_eq!(s.players[p2 as usize].slot(h, 0).tucked, 2, "{name}");
        assert_eq!(s.players[p2 as usize].food[fd as usize], 0);
    }
}

/// §5.15 tuck from hand, then the benefit; unusable with no card to tuck.
#[test]
fn tuck_then_benefit() {
    let draw = ["American Coot", "American Robin", "Barn Swallow", "House Finch", "Purple Martin", "Ring-Billed Gull", "Tree Swallow", "Violet-Green Swallow", "Yellow-Rumped Warbler"];
    for name in draw {
        let (mut s, p, h) = at_offer(name, 17);
        let before = s.players[p as usize].hand.len();
        activate(&mut s, h);
        let c = steps(&s)[0];
        step(&mut s, c);
        let t = s.tray_cards().next().unwrap();
        step(&mut s, Step::Card(t));
        assert_eq!(s.players[p as usize].hand.len(), before, "{name}: -1 tucked +1 drawn");
        assert_eq!(s.players[p as usize].slot(h, 0).tucked, 1, "{name}");
    }
    for (name, fd) in [("Cedar Waxwing", Food::Fruit), ("Vaux's Swift", Food::Invertebrate), ("Dark-Eyed Junco", Food::Seed), ("Pine Siskin", Food::Seed)] {
        let (mut s, p, h) = at_offer(name, 17);
        activate(&mut s, h);
        let c = steps(&s)[0];
        step(&mut s, c);
        assert_eq!(food(&s, p)[fd as usize], 1, "{name}");
    }
    let (mut s, p, h) = at_offer("Pygmy Nuthatch", 17);
    activate(&mut s, h);
    let c = steps(&s)[0];
    step(&mut s, c);
    assert_eq!(steps(&s), vec![Step::Food(Food::Invertebrate), Step::Food(Food::Seed)]);
    step(&mut s, Step::Food(Food::Seed));
    assert_eq!(food(&s, p)[Food::Seed as usize], 1);

    let (mut s, p, h) = at_offer("White-Throated Swift", 17);
    put(&mut s, p, Habitat::Wetland, "Osprey", 0);
    activate(&mut s, h);
    let c = steps(&s)[0];
    step(&mut s, c);
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    assert_eq!(s.players[p as usize].slot(Habitat::Wetland, 0).eggs, 1);

    for name in ["Brewer's Blackbird", "Bushtit", "Common Grackle", "Dickcissel", "Red-Winged Blackbird", "Yellow-Headed Blackbird"] {
        let (mut s, p, h) = at_offer(name, 17);
        activate(&mut s, h);
        let c = steps(&s)[0];
        step(&mut s, c);
        let sl = s.players[p as usize].slot(h, 0);
        assert_eq!((sl.tucked, sl.eggs), (1, 1), "{name}");
    }
    // With an empty hand, tuck powers are not usable.
    let (mut s, p, h) = at_offer("American Robin", 17);
    clear_hand(&mut s, p);
    assert!(!offered(&mut s, h));
}

// ---------------------------------------------------------------------------
// Brown: predators (§5.12, §5.13)
// ---------------------------------------------------------------------------

#[test]
fn hunting() {
    for (name, below) in [
        ("Golden Eagle", 100u16),
        ("Great Horned Owl", 100),
        ("Peregrine Falcon", 100),
        ("Greater Roadrunner", 50),
        ("Barred Owl", 75),
        ("Cooper's Hawk", 75),
        ("Northern Harrier", 75),
        ("Red-Shouldered Hawk", 75),
        ("Red-Tailed Hawk", 75),
        ("Swainson's Hawk", 75),
    ] {
        let (mut s, p, h) = at_offer(name, 18);
        activate(&mut s, h);
        assert!(matches!(top(&s), Frame::DrawDeck { dest: DrawDest::Hunt { .. } }), "{name}");
        let small = s.deck.iter().find(|&c| bird(c).wingspan < below).unwrap();
        engine::apply_chance(&mut s, Outcome::Card(small));
        assert_eq!(s.players[p as usize].slot(h, 0).tucked, 1, "{name}");
        assert!(s.tucked_public.contains(small), "Q8: hunted card revealed");

        let (mut s, p, h) = at_offer(name, 18);
        activate(&mut s, h);
        // Smallest wingspan not below the threshold (exactly equal if one exists).
        let big = s.deck.iter().filter(|&c| bird(c).wingspan >= below).min_by_key(|&c| bird(c).wingspan).unwrap();
        engine::apply_chance(&mut s, Outcome::Card(big));
        assert_eq!(s.players[p as usize].slot(h, 0).tucked, 0, "{name}: equal is not less");
        assert!(s.discard.contains(big));
    }
}

#[test]
fn rolling_outside() {
    let fish = ["Anhinga", "Black Skimmer", "Common Merganser", "Snowy Egret", "White-Faced Ibis", "Willet"];
    let rodent = ["American Kestrel", "Barn Owl", "Broad-Winged Hawk", "Burrowing Owl", "Eastern Screech-Owl", "Ferruginous Hawk", "Mississippi Kite"];
    for (names, fd) in [(&fish[..], Food::Fish), (&rodent[..], Food::Rodent)] {
        for &name in names {
            // All dice in the feeder: nothing to roll, power not offered.
            let (mut s, _, h) = at_offer(name, 19);
            set_feeder(&mut s, &[Face::Seed, Face::Fish, Face::Fruit, Face::Rodent, Face::Invertebrate]);
            if h == Habitat::Forest {
                // The gain-food action itself takes dice; skip that case here.
            } else {
                assert!(!offered(&mut s, h), "{name}: no dice outside");
            }
            let (mut s, p, h) = at_offer(name, 19);
            set_feeder(&mut s, &[Face::Seed, Face::Fish]);
            activate(&mut s, h);
            assert!(matches!(top(&s), Frame::RollOutside { .. }), "{name}");
            let outs = engine::chance_outcomes(&s);
            let hit = outs.iter().find(|(o, _)| *o == Outcome::Flag(true)).unwrap().1;
            assert!((hit - (1.0 - (5.0f64 / 6.0).powi(3))).abs() < 1e-12, "{name}: 3 dice outside");
            engine::apply_chance(&mut s, Outcome::Flag(true));
            assert_eq!(s.players[p as usize].slot(h, 0).cached[fd as usize], 1, "{name}");
            assert_eq!(s.feeder_count(), 2, "§6.4 rolled dice stay outside the feeder");
        }
    }
}

// ---------------------------------------------------------------------------
// Brown: other
// ---------------------------------------------------------------------------

/// §5.10 movers; §5.5 right to left (the rightmost bird is offered first).
#[test]
fn movers() {
    for name in ["Bewick's Wren", "Blue Grosbeak", "Chimney Swift", "Common Nighthawk", "Lincoln's Sparrow", "Song Sparrow", "White-Crowned Sparrow", "Yellow-Breasted Chat"] {
        let (mut s, p, h) = at_offer(name, 20);
        s.players[p as usize].mat[h as usize][0].eggs = 1;
        activate(&mut s, h);
        let to = HABITATS.into_iter().find(|&o| o != h).unwrap();
        step(&mut s, Step::Habitat(to));
        let pl = &s.players[p as usize];
        assert_eq!((pl.birds_in(h), pl.birds_in(to)), (0, 1), "{name}");
        assert_eq!(pl.slot(to, 0).eggs, 1, "{name}: eggs travel");
        // Not rightmost: not offered.
        let mut s = to_first_turn(3, 20);
        let p = s.active.0;
        put(&mut s, p, h, name, 0);
        put(&mut s, p, h, "Mourning Dove", 0);
        step(&mut s, action_for(h));
        drive_until(&mut s, |s| matches!(top(s), Frame::OfferBrown { col: 1, .. }));
        step(&mut s, Step::No);
        assert!(!matches!(top(&s), Frame::OfferBrown { col: 0, .. }), "{name}");
    }
}

/// §5.2 a power is offered yes/no; §5.11 repeat: the target re-runs its own power on itself; never a repeater (Q6).
#[test]
fn repeaters() {
    for name in ["Gray Catbird", "Northern Mockingbird"] {
        let mut s = to_first_turn(3, 21);
        let p = s.active.0;
        put(&mut s, p, Habitat::Grassland, "Mourning Dove", 0);
        put(&mut s, p, Habitat::Grassland, if name == "Gray Catbird" { "Northern Mockingbird" } else { "Gray Catbird" }, 0);
        put(&mut s, p, Habitat::Grassland, name, 0);
        s.players[p as usize].food = [0; 6];
        step(&mut s, EGGS);
        drive_until(&mut s, |s| matches!(top(s), Frame::OfferBrown { col: 2, .. }));
        step(&mut s, Step::Yes);
        assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0)], "{name}: only the dove, not the other repeater");
        step(&mut s, Step::Slot(Habitat::Grassland, 0));
        assert_eq!(s.players[p as usize].slot(Habitat::Grassland, 0).eggs, 1, "{name}: egg on the dove");
    }
    // Hooded Merganser repeats only a predator.
    let mut s = to_first_turn(3, 22);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Mallard", 0);
    put(&mut s, p, Habitat::Wetland, "Willet", 0);
    put(&mut s, p, Habitat::Wetland, "Hooded Merganser", 0);
    set_feeder(&mut s, &[Face::Seed]);
    step(&mut s, DRAW);
    drive_until(&mut s, |s| matches!(top(s), Frame::OfferBrown { col: 2, .. }));
    step(&mut s, Step::Yes);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Wetland, 1)]);
}

#[test]
fn fewest_forest_gain_from_feeder() {
    let (mut s, p, h) = at_offer("Hermit Thrush", 23);
    // Owner has 1 forest bird, the others 0: both others gain, owner chooses who starts.
    set_feeder(&mut s, &[Face::Seed, Face::Fish, Face::Rodent, Face::Fruit, Face::Invertebrate]);
    activate(&mut s, h);
    let q1 = (p + 1) % 3;
    let q2 = (p + 2) % 3;
    assert_eq!(steps(&s), vec![Step::Seat(Seat(q1.min(q2))), Step::Seat(Seat(q1.max(q2)))]);
    step(&mut s, Step::Seat(Seat(q2)));
    assert!(matches!(top(&s), Frame::Power(PFrame::FeederGain { p: Seat(x), .. }) if x == q2));
    assert!(steps(&s).contains(&Step::Stop), "Q12: tied players may decline");
}

#[test]
fn hummingbirds_each_player_gains() {
    for name in ["Anna's Hummingbird", "Ruby-Throated Hummingbird"] {
        let (mut s, p, h) = at_offer(name, 24);
        set_feeder(&mut s, &[Face::Seed, Face::Fish, Face::Rodent, Face::Fruit, Face::Invertebrate]);
        activate(&mut s, h);
        assert_eq!(steps(&s).len(), 3, "{name}: owner picks any of 3 seats");
        step(&mut s, Step::Seat(Seat((p + 1) % 3)));
        for k in 1..=3u8 {
            let want = (p + k) % 3;
            assert!(matches!(top(&s), Frame::Power(PFrame::FeederGain { p: Seat(x), .. }) if x == want), "{name}");
            // Q11: every recipient may decline (ruling 20200420).
            assert!(steps(&s).contains(&Step::Stop), "{name}: seat {want} may decline");
            let d = if k == 2 { Step::Stop } else { steps(&s)[0] };
            step(&mut s, d);
        }
        assert_eq!(s.feeder_count(), 3, "{name}: two dice taken, one declined");
    }
}

// ---------------------------------------------------------------------------
// White (§5.19)
// ---------------------------------------------------------------------------

/// Play `name` from hand into `h` at column 0, paying with whatever is legal.
fn play(s: &mut GameState, p: u8, name: &str, h: Habitat) {
    let c = give(s, p, name);
    // Exactly the printed cost, so the payment is forced and food counts are exact.
    let cost = bird(c).cost;
    let mut f = [0u8; 6];
    if cost.either {
        f[cost.food.iter().position(|&k| k > 0).unwrap()] = 1;
    } else {
        for i in 0..6 {
            f[i] = cost.food[i];
        }
        f[Food::Seed as usize] += cost.wild;
    }
    s.players[p as usize].food = f;
    step(s, Step::Card(c));
    step(s, Step::Habitat(h));
    while matches!(top(s), Frame::PlayFood { .. } | Frame::PlayEggs { .. }) {
        let f = steps(s)[0];
        step(s, f);
    }
}

#[test]
fn white_gain_supply_and_draw() {
    for (name, fd) in [("American Goldfinch", Food::Seed), ("Brown Pelican", Food::Fish)] {
        let mut s = to_first_turn(3, 25);
        let p = s.active.0;
        play(&mut s, p, name, home(name));
        assert_eq!(food(&s, p), { let mut f = [0; 6]; f[fd as usize] = 3; f }, "{name}: cost paid, then +3");
    }
    for name in ["Black-Necked Stilt", "Carolina Wren"] {
        let mut s = to_first_turn(3, 25);
        let p = s.active.0;
        play(&mut s, p, name, home(name));
        assert!(matches!(top(&s), Frame::DrawCards { left: 2, stop: false, .. }), "{name}");
    }
}

#[test]
fn gain_all_from_feeder() {
    for (name, fd) in [("Bald Eagle", Food::Fish), ("Northern Flicker", Food::Invertebrate)] {
        let mut s = to_first_turn(3, 26);
        let p = s.active.0;
        set_feeder(&mut s, &[Face::Fish, Face::Fish, Face::Invertebrate, Face::InvertebrateSeed, Face::Seed]);
        play(&mut s, p, name, home(name));
        // Feeder not uniform: no reset choice, the power takes every matching die.
        assert_eq!(food(&s, p)[fd as usize], 2, "{name}");
        assert_eq!(s.feeder_count(), 3, "{name}: exactly the 2 matching dice (dual counts for invertebrate)");
        assert_eq!(s.feeder[Face::Seed as usize], 1, "{name}: other faces untouched");
    }
}

#[test]
fn lay_each_nest() {
    for (name, nest) in [("Say's Phoebe", Nest::Bowl), ("Ash-Throated Flycatcher", Nest::Cavity), ("Bobolink", Nest::Ground), ("Inca Dove", Nest::Platform)] {
        let mut s = to_first_turn(3, 27);
        let p = s.active.0;
        let other = BIRDS[..180].iter().find(|b| b.nest == nest && b.name != name && b.lives_in(Habitat::Wetland)).unwrap().name;
        put(&mut s, p, Habitat::Wetland, other, 0);
        play(&mut s, p, name, home(name));
        let pl = &s.players[p as usize];
        assert_eq!(pl.slot(Habitat::Wetland, 0).eggs, 1, "{name}");
        assert_eq!(pl.slot(home(name), pl.birds_in(home(name)) - 1).eggs, 1, "{name}: includes itself");
    }
}

#[test]
fn bonus_draw_two_keep_one() {
    for name in [
        "Atlantic Puffin", "Bell's Vireo", "California Condor", "Cassin's Finch", "Cerulean Warbler",
        "Chestnut-Collared Longspur", "Greater Prairie-Chicken", "King Rail", "Painted Bunting",
        "Red-Cockaded Woodpecker", "Roseate Spoonbill", "Spotted Owl", "Sprague's Pipit", "Whooping Crane", "Wood Stork",
    ] {
        let mut s = to_first_turn(3, 28);
        let p = s.active.0;
        let before = s.players[p as usize].bonus.len();
        play(&mut s, p, name, home(name));
        drive_until(&mut s, |s| engine::node(s) != Node::Chance);
        assert!(matches!(top(&s), Frame::Power(PFrame::BonusKeep { .. })), "{name}");
        let b = steps(&s)[0];
        step(&mut s, b);
        assert_eq!(s.players[p as usize].bonus.len(), before + 1, "{name}");
        assert!(s.bonus_limbo.is_empty());
        assert!(s.bonus_discard.len() >= 1, "§8.4 the other card is discarded");
    }
}

#[test]
fn brant_takes_the_tray() {
    let mut s = to_first_turn(3, 29);
    let p = s.active.0;
    let tray: Vec<CardId> = s.tray_cards().collect();
    play(&mut s, p, "Brant", Habitat::Wetland);
    for c in tray {
        assert!(s.players[p as usize].hand_public.contains(c));
    }
    assert_eq!(s.tray_cards().count(), 0, "never refilled from the deck mid-turn");
}

#[test]
fn oystercatcher_draft() {
    let mut s = to_first_turn(3, 30);
    let p = s.active.0;
    play(&mut s, p, "American Oystercatcher", Habitat::Wetland);
    // Q11: optional, because it hands every opponent a card.
    assert!(matches!(top(&s), Frame::Power(PFrame::OfferWhite { .. })));
    step(&mut s, Step::Yes);
    for _ in 0..4 {
        assert!(matches!(top(&s), Frame::Power(PFrame::PoolDraw { .. })));
        assert!(!steps(&s).contains(&Step::Stop), "all N+1 must be drawn");
        step(&mut s, Step::Deck);
        drive_until(&mut s, |s| engine::node(s) != Node::Chance);
    }
    assert_eq!(s.limbo.len(), 4);
    let hands: Vec<u32> = (0..3).map(|q| s.players[q].hand.len()).collect();
    // Owner, then clockwise, then the owner's extra card.
    for k in [0u8, 1, 2, 0] {
        let picker = (p + k) % 3;
        assert_eq!(engine::node(&s), Node::Decision(Seat(picker)));
        let c = steps(&s)[0];
        step(&mut s, c);
    }
    assert!(s.limbo.is_empty());
    assert_eq!(s.players[p as usize].hand.len(), hands[p as usize] + 2);
}

#[test]
fn play_an_additional_bird() {
    let forest = ["Downy Woodpecker", "Red-Eyed Vireo", "Ruby-Crowned Kinglet", "Tufted Titmouse"];
    let grass = ["Eastern Bluebird", "Mountain Bluebird", "Savannah Sparrow"];
    let wet = ["Great Blue Heron", "Great Egret"];
    for (names, h) in [(&forest[..], Habitat::Forest), (&grass[..], Habitat::Grassland), (&wet[..], Habitat::Wetland), (&["House Wren"][..], Habitat::Forest)] {
        for &name in names {
            let mut s = to_first_turn(3, 31);
            let p = s.active.0;
            clear_hand(&mut s, p);
            // A cheap bird that lives in h; column 1 then costs 1 egg.
            let extra = BIRDS[..180].iter().find(|b| b.lives_in(h) && b.cost.is_free()).map(|b| b.name).unwrap_or("Turkey Vulture");
            let extra = give(&mut s, p, extra);
            put(&mut s, p, Habitat::Wetland.min(h), "Wild Turkey", 2);
            let _ = extra;
            play(&mut s, p, name, h);
            assert!(matches!(top(&s), Frame::PlayPick { src: wingspan::frame::PlaySrc::Extra(x), .. } if x == h), "{name}: {:?}", top(&s));
            assert!(steps(&s).contains(&Step::Stop), "optional");
        }
    }
}

// ---------------------------------------------------------------------------
// Pink (§5.6)
// ---------------------------------------------------------------------------

fn opponent(s: &GameState) -> u8 {
    s.active.next(s.n()).0
}

#[test]
fn pink_lay_on_lay_action() {
    for (name, nest, another) in [
        ("Bronzed Cowbird", Nest::Bowl, false),
        ("Brown-Headed Cowbird", Nest::Bowl, false),
        ("Yellow-Billed Cuckoo", Nest::Bowl, false),
        ("Barrow's Goldeneye", Nest::Cavity, true),
        ("American Avocet", Nest::Ground, true),
    ] {
        let mut s = to_first_turn(3, 32);
        let q = opponent(&s);
        put(&mut s, q, home(name), name, 0);
        let target = BIRDS[..180].iter().find(|b| b.nest == nest && b.name != name && b.lives_in(Habitat::Wetland)).unwrap().name;
        let tcol = put(&mut s, q, Habitat::Wetland, target, 0) as u8;
        step(&mut s, EGGS);
        drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::OfferPink { .. })));
        step(&mut s, Step::Yes);
        let ls = steps(&s);
        assert!(ls.contains(&Step::Slot(Habitat::Wetland, tcol)), "{name}");
        let self_ok = bird(card(name)).nest.matches(nest) && !another;
        assert_eq!(ls.contains(&Step::Slot(home(name), 0)), self_ok, "{name}: another={another}");
    }
}

#[test]
fn pink_shrike_only_on_rodent_from_the_action() {
    let mut s = to_first_turn(3, 33);
    let q = opponent(&s);
    put(&mut s, q, Habitat::Grassland, "Loggerhead Shrike", 0);
    set_feeder(&mut s, &[Face::Rodent, Face::Seed]);
    step(&mut s, FOOD);
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    drive_until(&mut s, |s| !matches!(top(s), Frame::TakeDice { .. } | Frame::FoodBonus { .. }) && engine::node(s) != Node::Chance);
    assert_eq!(s.players[q as usize].slot(Habitat::Grassland, 0).cached[Food::Rodent as usize], 1);
    // Without a rodent: nothing.
    let mut s = to_first_turn(3, 33);
    let q = opponent(&s);
    put(&mut s, q, Habitat::Grassland, "Loggerhead Shrike", 0);
    set_feeder(&mut s, &[Face::Seed, Face::Fish]);
    step(&mut s, FOOD);
    step(&mut s, Step::Die(Face::Seed, Food::Seed));
    drive_until(&mut s, turn_over);
    assert_eq!(s.players[q as usize].slot(Habitat::Grassland, 0).cached_total(), 0);
}

#[test]
fn pink_on_play() {
    for (name, h, fd) in [("Eastern Kingbird", Habitat::Forest, Some(Food::Invertebrate)), ("Belted Kingfisher", Habitat::Wetland, Some(Food::Fish)), ("Horned Lark", Habitat::Grassland, None)] {
        let mut s = to_first_turn(3, 34);
        let q = opponent(&s);
        put(&mut s, q, home(name), name, 0);
        let before = food(&s, q);
        let p = s.active.0;
        let other = BIRDS[..180].iter().find(|b| b.lives_in(h) && b.n_habitats() == 1 && b.color == wingspan::data::PowerColor::NoPower).map(|b| b.name).unwrap_or("Wild Turkey");
        play(&mut s, p, other, h);
        match fd {
            Some(fd) => {
                drive_until(&mut s, turn_over);
                assert_eq!(food(&s, q)[fd as usize], before[fd as usize] + 1, "{name}");
            }
            None => {
                assert!(matches!(top(&s), Frame::Power(PFrame::OfferPink { .. })), "{name}");
                step(&mut s, Step::Yes);
                let c = steps(&s)[0];
                step(&mut s, c);
                assert_eq!(s.players[q as usize].slot(home(name), 0).tucked, 1);
            }
        }
    }
}

#[test]
fn pink_predator_success() {
    for name in ["Black Vulture", "Black-Billed Magpie", "Turkey Vulture"] {
        let mut s = to_first_turn(3, 35);
        let q = opponent(&s);
        put(&mut s, q, home(name), name, 0);
        let p = s.active.0;
        put(&mut s, p, Habitat::Wetland, "Willet", 0);
        set_feeder(&mut s, &[Face::Seed, Face::Fish]);
        step(&mut s, DRAW);
        drive_until(&mut s, is_offer);
        step(&mut s, Step::Yes);
        engine::apply_chance(&mut s, Outcome::Flag(true));
        assert!(matches!(top(&s), Frame::Power(PFrame::OfferPink { q: Seat(x), .. }) if x == q), "{name}");
        step(&mut s, Step::Yes);
        assert!(matches!(top(&s), Frame::Power(PFrame::FeederGain { p: Seat(x), .. }) if x == q));
    }
}

/// The six birds with no power never offer anything.
#[test]
fn no_power_birds() {
    for name in ["American Woodcock", "Blue-Winged Warbler", "Hooded Warbler", "Prothonotary Warbler", "Trumpeter Swan", "Wild Turkey"] {
        let (mut s, _, h) = at_offer(name, 36);
        assert!(!offered(&mut s, h), "{name}");
    }
}

/// Audit bug 1: a forced draw with nothing anywhere to draw fizzles instead of
/// leaving a decision with no legal steps.
#[test]
fn forced_draw_with_no_cards_fizzles() {
    let (mut s, p, h) = at_offer("American Bittern", 40);
    // Empty the deck, discard pile and tray (cards go out of play as tucks).
    let all: Vec<CardId> = s.deck.union(&s.discard).iter().chain(s.tray_cards()).collect();
    for c in all {
        detach(&mut s, c);
        s.tucked.insert(c);
        s.players[p as usize].mat[h as usize][0].tucked += 1;
    }
    activate(&mut s, h);
    wingspan::invariants::validate(&s).unwrap();
    assert!(!matches!(top(&s), Frame::DrawCards { .. }), "{:?}", top(&s));
}

/// Q11: declining Oystercatcher does nothing.
#[test]
fn oystercatcher_may_be_declined() {
    let mut s = to_first_turn(3, 41);
    let p = s.active.0;
    let hands: Vec<u32> = (0..3).map(|q| s.players[q].hand.len()).collect();
    play(&mut s, p, "American Oystercatcher", Habitat::Wetland);
    step(&mut s, Step::No);
    assert!(s.limbo.is_empty());
    assert_eq!(s.players[(p as usize + 1) % 3].hand.len(), hands[(p as usize + 1) % 3]);
}

/// Q14: a recipient who resets must then take a die if one qualifies.
#[test]
fn reset_then_must_take() {
    let (mut s, p, h) = at_offer("Anna's Hummingbird", 42);
    set_feeder(&mut s, &[Face::Fish, Face::Fish]);
    activate(&mut s, h);
    step(&mut s, Step::Seat(Seat(p)));
    assert!(steps(&s).contains(&Step::Stop) && steps(&s).contains(&Step::Reset));
    step(&mut s, Step::Reset);
    engine::apply_chance(&mut s, Outcome::Dice([1, 1, 1, 1, 1, 0, 0, 0]));
    assert!(!steps(&s).contains(&Step::Stop), "no decline after a reset");
}

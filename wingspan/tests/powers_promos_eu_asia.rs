//! Per-bird power tests for the promo packs (RULES-PROMOS §PR-6), part
//! promoEurope (Birds of Continental Europe) and promoAsia (Additional Asian
//! Avians): all 50 birds. Each family test runs the power through a real
//! turn: brown powers by activating their row, white ones by playing the
//! bird, teal ones at the round end, yellow ones at the game end, pink ones
//! on another player's turn. tools/status.py counts the names for the
//! "power test" bar.

mod common;
mod promo_helpers;
use promo_helpers::*;
use wingspan::power::GainMode;

// ---------------------------------------------------------------------------
// Local helpers
// ---------------------------------------------------------------------------

/// Take the action of row `h` (declining the action's own gains) and stop
/// at the brown power offered there, without accepting it.
fn to_offer(s: &mut GameState, h: Habitat) {
    step(s, action_for(h));
    drive_until(s, is_offer);
}

fn zero_food(s: &mut GameState, p: u8) {
    s.players[p as usize].food = [0; N_FOOD];
}

fn set_food(s: &mut GameState, p: u8, f: Food, n: u8) {
    s.players[p as usize].food[f as usize] = n;
}

fn fd(s: &GameState, p: u8, f: Food) -> u8 {
    s.players[p as usize].food[f as usize]
}

fn eggs(s: &GameState, p: u8, h: Habitat, c: usize) -> u8 {
    slot(s, p, h, c).eggs
}

fn tucked(s: &GameState, p: u8, h: Habitat, c: usize) -> u8 {
    slot(s, p, h, c).tucked
}

fn hand_len(s: &GameState, p: u8) -> u32 {
    s.players[p as usize].hand.len()
}

fn has_card(s: &GameState, p: u8, name: &str) -> bool {
    s.players[p as usize].hand.contains(card(name))
}

/// Put `name` on top of the discard pile (§PR-2.4).
fn discard_top_is(s: &mut GameState, name: &str) {
    let c = card(name);
    detach(s, c);
    s.discard_push(c);
}

/// The pending bonus-card draw draws `name`.
fn bonus_this(s: &mut GameState, name: &str) -> BonusId {
    let b = bonus_id(name);
    bonus_detach(s, b);
    s.bonus_deck.insert(b);
    force(s, Outcome::Bonus(b));
    b
}

/// Give `p` exactly the bonus cards `names`.
fn set_bonus(s: &mut GameState, p: u8, names: &[&str]) -> Vec<BonusId> {
    for b in s.players[p as usize].bonus.iter().collect::<Vec<_>>() {
        s.players[p as usize].bonus.remove(b);
        s.bonus_deck.insert(b);
    }
    names
        .iter()
        .map(|n| {
            let b = bonus_id(n);
            bonus_detach(s, b);
            s.players[p as usize].bonus.insert(b);
            b
        })
        .collect()
}

/// The pending feeder roll shows exactly `faces`.
fn roll(s: &mut GameState, faces: &[Face]) {
    let mut d = [0u8; N_FACES];
    for &f in faces {
        d[f as usize] += 1;
    }
    force(s, Outcome::Dice(d));
}

/// Set the tray (None: an empty space).
fn set_tray(s: &mut GameState, names: [Option<&str>; 3]) {
    for n in names.iter().flatten() {
        detach(s, card(n));
    }
    for (k, n) in names.iter().enumerate() {
        s.tray[k] = n.map_or(NO_BIRD, |n| card(n).0);
    }
}

fn is_pink_offer(s: &GameState, q: u8) -> bool {
    matches!(top(s), Frame::Power(PFrame::OfferPink { q: Seat(x), .. }) if x == q)
}

/// A `DrawCards` decision of `q`: draw from the deck, drawing `name`.
fn draw_deck_this(s: &mut GameState, q: u8, name: &str) {
    assert!(matches!(top(s), Frame::DrawCards { p: Seat(x), .. } if x == q), "{:?}", top(s));
    step(s, Step::Deck);
    draw_this(s, name);
}

// ===========================================================================
// Brown powers — promoEurope
// ===========================================================================

/// §PR-2.4: the known top card of the discard pile decides Common Crane's
/// gain: [seed] in its cost gives 1 [seed], otherwise nothing.
#[test]
fn top_discard_seed_common_crane() {
    for (top_card, gain) in [("Mourning Dove", 1u8), ("Blue-Gray Gnatcatcher", 0)] {
        let (mut s, p, h) = at_offer("Common Crane", 2);
        zero_food(&mut s, p);
        discard_top_is(&mut s, top_card);
        assert_eq!(wingspan::power::discard_top(&s), Some(card(top_card)));
        activate(&mut s, h);
        assert_eq!(fd(&s, p, Food::Seed), gain, "{top_card}");
        assert!(s.discard.contains(card(top_card)), "the card stays in the pile");
    }
}

/// Common Eider moves 1 egg from itself to an adjacent bird, then draws 1.
#[test]
fn egg_to_adjacent_draw_common_eider() {
    let (mut s, p, h) = at_offer("Common Eider", 3);
    s.players[p as usize].mat[h as usize][0].eggs = 1;
    put(&mut s, p, h, "Trumpeter Swan", 0); // no power: only the Eider is offered
    to_offer(&mut s, h);
    let hand = hand_len(&s, p);
    step(&mut s, Step::Yes);
    assert!(matches!(top_x(&s), Some(XFrame::EiderPick { .. })), "{:?}", top(&s));
    let ls = steps(&s);
    assert!(ls.contains(&Step::Slot(h, 1)));
    step(&mut s, Step::Slot(h, 1));
    draw_deck_this(&mut s, p, "Killdeer");
    assert_eq!(eggs(&s, p, h, 0), 0);
    assert_eq!(eggs(&s, p, h, 1), 1);
    assert_eq!(hand_len(&s, p), hand + 1);
    assert!(has_card(&s, p, "Killdeer"));
}

/// Common Tern ([fish]) and Red-Footed Falcon ([rodent]): gain 1 from the
/// supply only if another player has that food in their supply.
#[test]
fn other_has_food_tern_falcon() {
    for (name, f) in [("Common Tern", Food::Fish), ("Red-Footed Falcon", Food::Rodent)] {
        // Nobody else has it: the power does nothing, so it is not offered.
        let (mut s, p, h) = at_offer(name, 4);
        for q in 0..3 {
            set_food(&mut s, q, f, 0);
        }
        assert!(!offered(&mut s, h), "{name}");

        let (mut s, p2, h) = at_offer(name, 4);
        assert_eq!(p, p2);
        for q in 0..3 {
            set_food(&mut s, q, f, 0);
        }
        let q = seat_before(&s, p);
        set_food(&mut s, q, f, 1);
        activate(&mut s, h);
        assert_eq!(fd(&s, p, f), 1, "{name}");
        assert_eq!(fd(&s, q, f), 1, "{name}: the other player keeps theirs");
    }
}

/// Common Wood Pigeon: 2 dice showing the same face: gain 1 of them.
#[test]
fn pair_gain_common_wood_pigeon() {
    let (mut s, p, h) = at_offer("Common Wood Pigeon", 5);
    zero_food(&mut s, p);
    set_feeder(&mut s, &[Face::Seed, Face::Fish, Face::Fish, Face::Fruit, Face::Rodent]);
    activate(&mut s, h);
    assert!(matches!(top_x(&s), Some(XFrame::PairPick { .. })), "{:?}", top(&s));
    let ls = steps(&s);
    assert_eq!(ls, vec![Step::Die(Face::Fish, Food::Fish)], "only the paired face");
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    assert_eq!(fd(&s, p, Food::Fish), 1);
    assert_eq!(s.feeder[Face::Fish as usize], 1);

    // No pair (and not all the same): not offered.
    let (mut s, _, h) = at_offer("Common Wood Pigeon", 5);
    set_feeder(&mut s, &[Face::Seed, Face::Fish, Face::Invertebrate, Face::Fruit, Face::Rodent]);
    assert!(!offered(&mut s, h));
}

/// Eurasian Wryneck: more food than each neighbour: gain 1 die.
#[test]
fn more_than_neighbors_eurasian_wryneck() {
    let (mut s, p, h) = at_offer("Eurasian Wryneck", 6);
    let (l, r) = (seat_after(&s, p), seat_before(&s, p));
    for q in 0..3 {
        zero_food(&mut s, q);
    }
    set_food(&mut s, p, Food::Seed, 3);
    set_food(&mut s, l, Food::Fish, 2);
    set_food(&mut s, r, Food::Fruit, 2);
    set_feeder(&mut s, &[Face::Rodent, Face::Rodent, Face::Rodent, Face::Rodent, Face::Fish]);
    activate(&mut s, h);
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert_eq!(fd(&s, p, Food::Rodent), 1);

    // A tie with one neighbour: not offered.
    let (mut s, p, h) = at_offer("Eurasian Wryneck", 6);
    for q in 0..3 {
        zero_food(&mut s, q);
    }
    set_food(&mut s, p, Food::Seed, 2);
    let l = seat_after(&s, p);
    set_food(&mut s, l, Food::Fish, 2);
    assert!(!offered(&mut s, h));
}

/// §PR-2.4: European Herring Gull tucks 1 hand card, then takes the top card
/// of the discard pile.
#[test]
fn tuck_take_discard_top_european_herring_gull() {
    let (mut s, p, h) = at_offer("European Herring Gull", 7);
    set_hand(&mut s, p, &["Killdeer"]);
    discard_top_is(&mut s, "Mourning Dove");
    to_offer(&mut s, h);
    step(&mut s, Step::Yes);
    assert!(matches!(top(&s), Frame::Power(PFrame::TuckHand { .. })), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Killdeer")));
    drive_until(&mut s, |s| has_card(s, p, "Mourning Dove") || turn_over(s));
    assert_eq!(tucked(&s, p, h, 0), 1);
    assert!(has_card(&s, p, "Mourning Dove"));
    assert!(!s.discard.contains(card("Mourning Dove")));
    assert!(!has_card(&s, p, "Killdeer"));
}

/// European Serin discards all its owner's food (any types, at least 1) to
/// tuck 3 from the deck (ruling: all food, not one type).
#[test]
fn discard_all_tuck3_european_serin() {
    let (mut s, p, h) = at_offer("European Serin", 8);
    zero_food(&mut s, p);
    set_food(&mut s, p, Food::Seed, 2);
    set_food(&mut s, p, Food::Fish, 1);
    activate(&mut s, h);
    chances(&mut s);
    assert_eq!(s.players[p as usize].total_food(), 0);
    assert_eq!(tucked(&s, p, h, 0), 3);

    // No food at all: not offered.
    let (mut s, p, h) = at_offer("European Serin", 8);
    zero_food(&mut s, p);
    assert!(!offered(&mut s, h));
}

/// Italian Sparrow lays 1 egg on itself only while it holds 2–3 eggs.
#[test]
fn lay_if_2_3_italian_sparrow() {
    for (start, ok) in [(1u8, false), (2, true), (3, true)] {
        let (mut s, p, h) = at_offer("Italian Sparrow", 9);
        s.players[p as usize].mat[h as usize][0].eggs = start;
        if ok {
            to_offer(&mut s, h);
            let before = eggs(&s, p, h, 0);
            step(&mut s, Step::Yes);
            assert_eq!(eggs(&s, p, h, 0), before + 1, "start {start}");
        } else {
            assert!(!offered(&mut s, h), "start {start}");
        }
    }
}

/// §PR-2.3: Spotless Starling reveals a deck card and discards it; a brown
/// power on it may be copied.
#[test]
fn reveal_copy_spotless_starling() {
    let (mut s, p, h) = at_offer("Spotless Starling", 10);
    zero_food(&mut s, p);
    activate(&mut s, h);
    draw_this(&mut s, "Blue-Gray Gnatcatcher"); // gains 1 [inv] from the supply
    assert!(s.discard.contains(card("Blue-Gray Gnatcatcher")));
    assert!(matches!(top_x(&s), Some(XFrame::MayCopy { .. })), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    assert_eq!(fd(&s, p, Food::Invertebrate), 1);

    // A white bird: discarded, nothing to copy.
    let (mut s, _, h) = at_offer("Spotless Starling", 10);
    activate(&mut s, h);
    draw_this(&mut s, "American Goldfinch");
    assert!(s.discard.contains(card("American Goldfinch")));
    assert!(top_x(&s).is_none(), "{:?}", top(&s));
}

/// Tree Pipit gains 1 [inv]; each other player may discard 1 egg to gain 1.
#[test]
fn gain_others_egg_tree_pipit() {
    let (mut s, p, h) = at_offer("Tree Pipit", 11);
    let (q1, q2) = (seat_after(&s, p), seat_before(&s, p));
    for q in 0..3 {
        zero_food(&mut s, q);
    }
    put(&mut s, q1, Habitat::Grassland, "Killdeer", 1);
    put(&mut s, q2, Habitat::Grassland, "Mourning Dove", 1);
    activate(&mut s, h);
    assert_eq!(fd(&s, p, Food::Invertebrate), 1);
    assert!(matches!(top_x(&s), Some(XFrame::EggForOpt { p: Seat(x), .. }) if x == q1), "{:?}", top(&s));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(fd(&s, q1, Food::Invertebrate), 1);
    assert_eq!(eggs(&s, q1, Habitat::Grassland, 0), 0);
    assert!(matches!(top_x(&s), Some(XFrame::EggForOpt { p: Seat(x), .. }) if x == q2), "{:?}", top(&s));
    step(&mut s, Step::Stop);
    assert_eq!(fd(&s, q2, Food::Invertebrate), 0);
    assert_eq!(eggs(&s, q2, Habitat::Grassland, 0), 1);
}

// ===========================================================================
// Brown powers — promoAsia
// ===========================================================================

/// Blood Pheasant gains 1 food of a type no die shows.
#[test]
fn gain_not_shown_blood_pheasant() {
    let (mut s, p, h) = at_offer("Blood Pheasant", 12);
    zero_food(&mut s, p);
    set_feeder(&mut s, &[Face::Invertebrate, Face::InvertebrateSeed, Face::Seed, Face::Fish, Face::Fish]);
    activate(&mut s, h);
    let ls = steps(&s);
    assert!(ls.contains(&Step::Food(Food::Fruit)) && ls.contains(&Step::Food(Food::Rodent)), "{ls:?}");
    for f in [Food::Invertebrate, Food::Seed, Food::Fish] {
        assert!(!ls.contains(&Step::Food(f)), "{f:?} is shown");
    }
    step(&mut s, Step::Food(Food::Rodent));
    assert_eq!(fd(&s, p, Food::Rodent), 1);
}

/// Brahminy Starling discards up to 3 food, tucks 1 from the deck per food,
/// and with at least 1 discarded gains 1 die.
#[test]
fn discard_tuck_die_brahminy_starling() {
    let (mut s, p, h) = at_offer("Brahminy Starling", 13);
    zero_food(&mut s, p);
    set_food(&mut s, p, Food::Seed, 2);
    set_food(&mut s, p, Food::Fish, 1);
    set_feeder(&mut s, &[Face::Fruit, Face::Fruit, Face::Fruit, Face::Fruit, Face::Fruit]);
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Stop);
    chances(&mut s);
    assert_eq!(tucked(&s, p, h, 0), 2);
    step(&mut s, Step::Die(Face::Fruit, Food::Fruit));
    assert_eq!(fd(&s, p, Food::Seed), 0);
    assert_eq!(fd(&s, p, Food::Fish), 1);
    assert_eq!(fd(&s, p, Food::Fruit), 1);
}

/// Crimson-Bellied Tragopan gives 1 food to another player to lay 2 eggs on itself.
#[test]
fn give_food_lay2_crimson_bellied_tragopan() {
    let (mut s, p, h) = at_offer("Crimson-Bellied Tragopan", 14);
    let q = seat_after(&s, p);
    zero_food(&mut s, p);
    zero_food(&mut s, q);
    set_food(&mut s, p, Food::Fish, 1);
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Fish));
    assert!(steps(&s).contains(&Step::Seat(Seat(q))));
    step(&mut s, Step::Seat(Seat(q)));
    assert_eq!(fd(&s, p, Food::Fish), 0);
    assert_eq!(fd(&s, q, Food::Fish), 1);
    assert_eq!(eggs(&s, p, h, 0), 2);
}

/// §PR-2.2: Demoiselle Crane draws 2, keeps 1 and puts the other on top of
/// the deck, where its owner knows it.
#[test]
fn draw2_keep1_top_demoiselle_crane() {
    let (mut s, p, h) = at_offer("Demoiselle Crane", 15);
    to_offer(&mut s, h);
    let hand = hand_len(&s, p);
    step(&mut s, Step::Yes);
    draw_this(&mut s, "Killdeer");
    draw_this(&mut s, "Mallard");
    assert!(matches!(top_x(&s), Some(XFrame::LookKeep { .. })), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Killdeer")));
    assert!(matches!(top_x(&s), Some(XFrame::TopOrder { .. })), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(hand_len(&s, p), hand + 1);
    assert!(has_card(&s, p, "Killdeer"));
    assert_eq!(s.deck_top[0], card("Mallard").0);
    assert!(s.deck.contains(card("Mallard")));
    assert!(s.players[p as usize].seen.contains(card("Mallard")));
}

/// Great Argus caches 1 [inv]/[seed]/[fruit] from its owner's supply to lay
/// 1 egg on a forest bird.
#[test]
fn cache_for_forest_lay_great_argus() {
    let (mut s, p, h) = at_offer("Great Argus", 16);
    put(&mut s, p, Habitat::Forest, "Hooded Warbler", 0); // no power
    put(&mut s, p, Habitat::Grassland, "Killdeer", 0);
    zero_food(&mut s, p);
    set_food(&mut s, p, Food::Fruit, 1);
    set_food(&mut s, p, Food::Fish, 1);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Fruit)], "[fish] cannot be cached");
    step(&mut s, Step::Food(Food::Fruit));
    assert_eq!(cached(&s, p, h, 0, Food::Fruit), 1);
    let ls = steps(&s);
    assert!(ls.contains(&Step::Slot(Habitat::Forest, 1)) && !ls.contains(&Step::Slot(Habitat::Grassland, 0)), "{ls:?}");
    step(&mut s, Step::Slot(Habitat::Forest, 1));
    assert_eq!(eggs(&s, p, Habitat::Forest, 1), 1);
    assert_eq!(fd(&s, p, Food::Fruit), 0);
}

/// Great Eared Nightjar draws until a non-forest bird, caching 1 [inv] per
/// forest bird (any bird with the forest icon, ruling); all are discarded.
#[test]
fn draw_until_non_forest_great_eared_nightjar() {
    let (mut s, p, h) = at_offer("Great Eared Nightjar", 17);
    activate(&mut s, h);
    draw_this(&mut s, "Blue-Gray Gnatcatcher"); // forest only
    draw_this(&mut s, "American Crow"); // forest, grassland and wetland
    draw_this(&mut s, "Mallard"); // wetland: stop
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 2);
    for n in ["Blue-Gray Gnatcatcher", "American Crow", "Mallard"] {
        assert!(s.discard.contains(card(n)), "{n}");
    }
    assert!(!matches!(engine::node(&s), Node::Chance), "no further draw");
}

/// Greater Racket-Tailed Drongo tucks a hand bird with a brown power and may
/// copy that power.
#[test]
fn tuck_copy_greater_racket_tailed_drongo() {
    let (mut s, p, h) = at_offer("Greater Racket-Tailed Drongo", 18);
    zero_food(&mut s, p);
    set_hand(&mut s, p, &["Blue-Gray Gnatcatcher", "American Goldfinch"]);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Card(card("Blue-Gray Gnatcatcher"))], "only brown birds");
    step(&mut s, Step::Card(card("Blue-Gray Gnatcatcher")));
    assert_eq!(tucked(&s, p, h, 0), 1);
    assert!(matches!(top_x(&s), Some(XFrame::MayCopy { .. })), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    assert_eq!(fd(&s, p, Food::Invertebrate), 1);
}

/// Greater Spotted Eagle may refill the tray first, then tucks tray cards
/// whose wingspans total less than 45 cm.
#[test]
fn tray_tuck_total_greater_spotted_eagle() {
    let (mut s, p, h) = at_offer("Greater Spotted Eagle", 19);
    // 15 cm, 89 cm, empty.
    set_tray(&mut s, [Some("Blue-Gray Gnatcatcher"), Some("Mallard"), None]);
    activate(&mut s, h);
    assert!(matches!(top_x(&s), Some(XFrame::RefillAsk { .. })), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    draw_this(&mut s, "Ruby-Throated Hummingbird"); // 10 cm
    let small = [card("Blue-Gray Gnatcatcher"), card("Ruby-Throated Hummingbird")];
    let (a, b) = if small[0].0 < small[1].0 { (small[0], small[1]) } else { (small[1], small[0]) };
    let ls = steps(&s);
    assert!(ls.contains(&Step::Card(a)) && !ls.contains(&Step::Card(card("Mallard"))), "{ls:?}");
    step(&mut s, Step::Card(a));
    step(&mut s, Step::Card(b));
    // 25 cm used: Mallard does not fit, so the power ends.
    assert!(!matches!(top_x(&s), Some(XFrame::TrayTotalPick { .. })), "{:?}", top(&s));
    assert_eq!(tucked(&s, p, h, 0), 2);
    assert!(!s.tray.contains(&a.0) && !s.tray.contains(&b.0));
}

/// Luzon Bleeding-Heart draws up to 3; under 6 points in all they are
/// tucked, otherwise discarded.
#[test]
fn points_luck_luzon_bleeding_heart() {
    let (mut s, p, h) = at_offer("Luzon Bleeding-Heart", 20);
    activate(&mut s, h);
    draw_this(&mut s, "Mallard"); // 0 points
    assert!(matches!(top_x(&s), Some(XFrame::LuckAsk { .. })), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    draw_this(&mut s, "Killdeer"); // 1 point
    step(&mut s, Step::No);
    assert_eq!(tucked(&s, p, h, 0), 2);

    let (mut s, p, h) = at_offer("Luzon Bleeding-Heart", 20);
    activate(&mut s, h);
    draw_this(&mut s, "Mallard");
    step(&mut s, Step::Yes);
    draw_this(&mut s, "Killdeer");
    step(&mut s, Step::Yes);
    draw_this(&mut s, "Trumpeter Swan"); // 9 points: the third draw ends it
    assert_eq!(tucked(&s, p, h, 0), 0);
    for n in ["Mallard", "Killdeer", "Trumpeter Swan"] {
        assert!(s.discard.contains(card(n)), "{n}");
    }
}

/// Purple Sunbird resets the feeder; then each player, from its owner,
/// gains 1 die.
#[test]
fn reset_each_gain_purple_sunbird() {
    let (mut s, p, h) = at_offer("Purple Sunbird", 21);
    let (q1, q2) = (seat_after(&s, p), seat_before(&s, p));
    for q in 0..3 {
        zero_food(&mut s, q);
    }
    activate(&mut s, h);
    roll(&mut s, &[Face::Invertebrate, Face::Seed, Face::Fish, Face::Fruit, Face::Rodent]);
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    step(&mut s, Step::Die(Face::Seed, Food::Seed));
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert_eq!(fd(&s, p, Food::Fish), 1);
    assert_eq!(fd(&s, q1, Food::Seed), 1);
    assert_eq!(fd(&s, q2, Food::Rodent), 1);
    assert_eq!(s.feeder_count(), 2);
}

/// Taiwan Blue-Magpie discards 1 food, egg or card to gain 2 dice, caching 1.
#[test]
fn resource_for_2_dice_taiwan_blue_magpie() {
    let (mut s, p, h) = at_offer("Taiwan Blue-Magpie", 22);
    zero_food(&mut s, p);
    set_hand(&mut s, p, &["Killdeer"]);
    set_feeder(&mut s, &[Face::Seed, Face::Seed, Face::Fish, Face::Fish, Face::Fish]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Killdeer")));
    assert!(s.discard.contains(card("Killdeer")));
    // The first die: kept in the supply (caching it is optional) ...
    step(&mut s, Step::Die(Face::Seed, Food::Seed));
    assert!(matches!(top(&s), Frame::Power(PFrame::CacheChoice { .. })), "{:?}", top(&s));
    step(&mut s, Step::No);
    // ... so the second one must be cached here.
    assert!(matches!(top(&s), Frame::Power(PFrame::FeederGain { mode: GainMode::Cache, .. })), "{:?}", top(&s));
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    assert_eq!(fd(&s, p, Food::Seed), 1);
    assert_eq!(fd(&s, p, Food::Fish), 0);
    assert_eq!(cached(&s, p, h, 0, Food::Fish), 1);
    assert_eq!(slot(&s, p, h, 0).cached_total(), 1);

    // Paying with an egg instead.
    let (mut s, p, h) = at_offer("Taiwan Blue-Magpie", 22);
    zero_food(&mut s, p);
    s.players[p as usize].mat[h as usize][0].eggs = 1;
    set_feeder(&mut s, &[Face::Seed, Face::Seed, Face::Fish, Face::Fish, Face::Fish]);
    activate(&mut s, h);
    assert!(steps(&s).contains(&Step::Slot(h, 0)));
    step(&mut s, Step::Slot(h, 0));
    assert_eq!(eggs(&s, p, h, 0), 0);
    step(&mut s, Step::Die(Face::Seed, Food::Seed));
    step(&mut s, Step::Yes); // cache the first
    assert!(matches!(top(&s), Frame::Power(PFrame::FeederGain { mode: GainMode::Normal, .. })), "{:?}", top(&s));
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    assert_eq!(cached(&s, p, h, 0, Food::Seed), 1);
    assert_eq!(fd(&s, p, Food::Fish), 1);
}

/// Whiskered Treeswift caches 1 [inv] from its owner's supply to draw 1.
#[test]
fn cache_inv_draw_whiskered_treeswift() {
    let (mut s, p, h) = at_offer("Whiskered Treeswift", 23);
    zero_food(&mut s, p);
    set_food(&mut s, p, Food::Invertebrate, 1);
    to_offer(&mut s, h);
    let hand = hand_len(&s, p);
    step(&mut s, Step::Yes);
    step(&mut s, Step::Food(Food::Invertebrate));
    draw_deck_this(&mut s, p, "Killdeer");
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 1);
    assert_eq!(fd(&s, p, Food::Invertebrate), 0);
    assert_eq!(hand_len(&s, p), hand + 1);
}

// ===========================================================================
// White powers
// ===========================================================================

/// §PR-2.7: Alpine Swift played with the action cube moves the cube to its
/// habitat and takes that habitat's action, brown powers included.
#[test]
fn alpine_swift_takes_the_row_action() {
    let mut s = promo(24);
    let p = s.active.0;
    zero_food(&mut s, p);
    put(&mut s, p, Habitat::Forest, "Blue-Gray Gnatcatcher", 1);
    set_feeder(&mut s, &[Face::Fruit, Face::Fruit, Face::Fruit, Face::Fruit, Face::Fruit]);
    let cubes = s.players[p as usize].cubes_on;
    play(&mut s, p, "Alpine Swift", Habitat::Forest);
    let after = s.players[p as usize].cubes_on;
    assert_eq!(after[0], cubes[0], "the play cube moved away");
    assert_eq!(after[1 + Habitat::Forest as usize], cubes[1 + Habitat::Forest as usize] + 1);
    // The gain-food action: take a die, then the forest's brown power.
    let food_before = fd(&s, p, Food::Fruit);
    drive_until(&mut s, |s| steps(s).contains(&Step::Die(Face::Fruit, Food::Fruit)) || is_offer(s));
    if !is_offer(&s) {
        step(&mut s, Step::Die(Face::Fruit, Food::Fruit));
        assert_eq!(fd(&s, p, Food::Fruit), food_before + 1);
    }
    drive_until(&mut s, |s| is_offer(s));
    assert!(matches!(top(&s), Frame::OfferBrown { h: Habitat::Forest, col: 0, .. }), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    assert_eq!(fd(&s, p, Food::Invertebrate), 1);
}

/// Eurasian Siskin: each other player may give 1 food to lay 2 eggs on
/// their birds; fewer than 3 food received: tuck 2 from the deck.
#[test]
fn siskin_gifts_eurasian_siskin() {
    let mut s = promo(25);
    let p = s.active.0;
    let (q1, q2) = (seat_after(&s, p), seat_before(&s, p));
    zero_food(&mut s, p);
    zero_food(&mut s, q1);
    set_food(&mut s, q1, Food::Fish, 1);
    set_food(&mut s, q2, Food::Seed, 1);
    put(&mut s, q1, Habitat::Wetland, "Mallard", 0);
    play(&mut s, p, "Eurasian Siskin", Habitat::Forest);
    accept_white(&mut s); // offered: it involves the others ([DECISION] P46)
    let after_pay = fd(&s, p, Food::Fish);
    assert!(matches!(top_x(&s), Some(XFrame::SiskinGive { .. })), "{:?}", top(&s));
    step(&mut s, Step::Food(Food::Fish));
    assert_eq!(fd(&s, q1, Food::Fish), 0);
    assert_eq!(fd(&s, p, Food::Fish), after_pay + 1);
    // q1 lays 2 eggs on their birds.
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    assert_eq!(eggs(&s, q1, Habitat::Wetland, 0), 2);
    // q2 declines.
    assert!(matches!(top_x(&s), Some(XFrame::SiskinGive { .. })), "{:?}", top(&s));
    step(&mut s, Step::Stop);
    assert_eq!(fd(&s, q2, Food::Seed), 1);
    chances(&mut s);
    assert_eq!(tucked(&s, p, Habitat::Forest, 0), 2, "1 food received: tuck 2");
}

/// Marsh Tit (player to the right) and Western House Martin (player to the
/// left): 1 food from the supply per food type in that player's supply.
#[test]
fn neighbor_types_marsh_tit_house_martin() {
    for (name, left) in [("Marsh Tit", false), ("Western House Martin", true)] {
        let mut s = promo(26);
        let p = s.active.0;
        let (l, r) = (seat_after(&s, p), seat_before(&s, p));
        for q in 0..3 {
            zero_food(&mut s, q);
        }
        let (src, other) = if left { (l, r) } else { (r, l) };
        set_food(&mut s, src, Food::Seed, 2);
        set_food(&mut s, src, Food::Fish, 1);
        set_food(&mut s, other, Food::Fruit, 3);
        play(&mut s, p, name, Habitat::Forest);
        let f = food(&s, p);
        assert_eq!(f[Food::Seed as usize], 1, "{name}");
        assert_eq!(f[Food::Fish as usize], 1, "{name}");
        assert_eq!(f[Food::Fruit as usize], 0, "{name}: not the other neighbour");
        assert_eq!(fd(&s, src, Food::Seed), 2, "{name}: from the general supply");
    }
}

/// Mediterranean Shearwater may discard 1 bonus card to draw 4 and keep 1,
/// then draws 1 card.
#[test]
fn bonus_swap4_mediterranean_shearwater() {
    let mut s = promo(27);
    let p = s.active.0;
    let old = set_bonus(&mut s, p, &["Anatomist"])[0];
    play(&mut s, p, "Mediterranean Shearwater", Habitat::Wetland);
    let hand = hand_len(&s, p);
    assert!(matches!(top_x(&s), Some(XFrame::ShearSwap { .. })), "{:?}", top(&s));
    step(&mut s, Step::Bonus(old));
    let drawn = [
        bonus_this(&mut s, "Bird Counter"),
        bonus_this(&mut s, "Cartographer"),
        bonus_this(&mut s, "Ecologist"),
        bonus_this(&mut s, "Falconer"),
    ];
    step(&mut s, Step::Bonus(drawn[2]));
    draw_deck_this(&mut s, p, "Killdeer");
    let bonus = s.players[p as usize].bonus;
    assert_eq!(bonus.len(), 1);
    assert!(bonus.contains(drawn[2]));
    assert!(s.bonus_discard.contains(old));
    for b in [drawn[0], drawn[1], drawn[3]] {
        assert!(s.bonus_discard.contains(b));
    }
    assert_eq!(hand_len(&s, p), hand + 1);
}

/// Bali Starling draws 1 bonus card, then may discard the last drawn to draw
/// again (up to 3 times).
#[test]
fn bonus_redraw_bali_starling() {
    let mut s = promo(28);
    let p = s.active.0;
    set_bonus(&mut s, p, &[]);
    play(&mut s, p, "Bali Starling", Habitat::Forest);
    let a = bonus_this(&mut s, "Anatomist");
    assert!(matches!(top_x(&s), Some(XFrame::BaliMore { left: 3, .. })), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    let b = bonus_this(&mut s, "Historian");
    step(&mut s, Step::Yes);
    let c = bonus_this(&mut s, "Forester");
    step(&mut s, Step::No);
    let bonus = s.players[p as usize].bonus;
    assert_eq!(bonus.len(), 1);
    assert!(bonus.contains(c));
    assert!(s.bonus_discard.contains(a) && s.bonus_discard.contains(b));
}

/// Bengal Florican draws 3 bonus cards, scores 1 now (1 [seed] cached per
/// point) and discards all 3.
#[test]
fn bonus_score_seed_bengal_florican() {
    let mut s = promo(29);
    let p = s.active.0;
    set_bonus(&mut s, p, &[]);
    // Visionary Leader: 5-7 cards in hand score 4.
    set_hand(&mut s, p, &["Mallard", "Killdeer", "Mourning Dove", "Barn Swallow", "Canada Goose"]);
    play(&mut s, p, "Bengal Florican", Habitat::Grassland);
    let vl = bonus_this(&mut s, "Visionary Leader");
    let o1 = bonus_this(&mut s, "Anatomist");
    let o2 = bonus_this(&mut s, "Historian");
    assert!(matches!(top_x(&s), Some(XFrame::BonusScorePick { .. })), "{:?}", top(&s));
    step(&mut s, Step::Bonus(vl));
    assert_eq!(cached(&s, p, Habitat::Grassland, 0, Food::Seed), 4);
    assert!(s.players[p as usize].bonus.is_empty());
    for b in [vl, o1, o2] {
        assert!(s.bonus_discard.contains(b));
    }
}

/// §PR-3.3: Daurian Jackdaw caches this round's goal tile (1 point); the
/// round scores no goal and the next rounds have 1 more turn.
#[test]
fn goal_tile_daurian_jackdaw() {
    let mut s = promo(30);
    let p = s.active.0;
    assert_eq!(s.round, 0);
    assert_eq!(engine::turns_in_round(&s, 1), 7);
    let cached_before = wingspan::score::breakdown(&s, Seat(p)).cached;
    play(&mut s, p, "Daurian Jackdaw", Habitat::Forest);
    assert!(slot(&s, p, Habitat::Forest, 0).goal_tile);
    assert_eq!(s.goals[0], wingspan::data::Goal::NoGoal);
    assert_eq!(wingspan::score::breakdown(&s, Seat(p)).cached, cached_before + 1);
    assert_eq!(engine::turns_in_round(&s, 1), 8);
    assert_eq!(engine::turns_in_round(&s, 2), 7);
    // The round ends: nobody scores a goal; round 2 has 8 turns.
    round_end(&mut s, p);
    drive_until(&mut s, |s| s.round == 1 && matches!(top(s), Frame::ChooseAction));
    for q in 0..3 {
        assert_eq!(s.players[q].goal_points[0], 0, "seat {q}");
    }
    assert_eq!(s.players[p as usize].cubes, 8);
}

/// Giant Fish Owl draws 1 bonus card, then may discard 1 to cache 3 [fish].
#[test]
fn bonus_for_fish_giant_fish_owl() {
    let mut s = promo(31);
    let p = s.active.0;
    let old = set_bonus(&mut s, p, &["Anatomist"])[0];
    play(&mut s, p, "Giant Fish Owl", Habitat::Forest);
    let new = bonus_this(&mut s, "Historian");
    assert!(matches!(top_x(&s), Some(XFrame::FishOwlPay { .. })), "{:?}", top(&s));
    step(&mut s, Step::Bonus(old));
    assert_eq!(cached(&s, p, Habitat::Forest, 0, Food::Fish), 3);
    let bonus = s.players[p as usize].bonus;
    assert!(bonus.contains(new) && !bonus.contains(old));
    assert!(s.bonus_discard.contains(old));
}

/// Indian Paradise Flycatcher (offered): every player gains 1 food, lays 1
/// egg and draws 1 card; its owner does all 3 a second time.
#[test]
fn all_gain_lay_draw_indian_paradise_flycatcher() {
    let mut s = promo(32);
    let p = s.active.0;
    let (q1, q2) = (seat_after(&s, p), seat_before(&s, p));
    put(&mut s, q1, Habitat::Wetland, "Mallard", 0);
    put(&mut s, q2, Habitat::Grassland, "Killdeer", 0);
    for q in 0..3 {
        zero_food(&mut s, q);
    }
    let hands: Vec<u32> = (0..3).map(|q| hand_len(&s, q)).collect();
    // The cost is paid first: give exactly the cost.
    play(&mut s, p, "Indian Paradise Flycatcher", Habitat::Forest);
    accept_white(&mut s);
    let mut r = rng();
    let mut n = 0;
    while !turn_over(&s) && n < 100 {
        n += 1;
        match engine::node(&s) {
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut r);
                engine::apply_chance(&mut s, o);
            }
            _ => {
                let ls = steps(&s);
                let st = ls.iter().copied().find(|st| matches!(st, Step::Food(_) | Step::Slot(..))).unwrap_or(ls[0]);
                step(&mut s, st);
            }
        }
    }
    let total = |q: u8| s.players[q as usize].total_food();
    assert_eq!(total(p), 2);
    assert_eq!(total(q1), 1);
    assert_eq!(total(q2), 1);
    assert_eq!(eggs(&s, p, Habitat::Forest, 0), 2);
    assert_eq!(eggs(&s, q1, Habitat::Wetland, 0), 1);
    assert_eq!(eggs(&s, q2, Habitat::Grassland, 0), 1);
    assert_eq!(hand_len(&s, q1), hands[q1 as usize] + 1);
    assert_eq!(hand_len(&s, q2), hands[q2 as usize] + 1);
    // The owner's hand: -1 (the bird) +2.
    assert_eq!(hand_len(&s, p), hands[p as usize] + 2);
}

/// Steppe Eagle draws 3 from the shuffled bonus discard pile and keeps 1
/// (kept openly); the other 2 go back to the discard pile.
#[test]
fn bonus_from_discard_steppe_eagle() {
    let mut s = promo(33);
    let p = s.active.0;
    set_bonus(&mut s, p, &[]);
    let pile: Vec<BonusId> = ["Anatomist", "Historian", "Forester", "Falconer"].iter().map(|n| bonus_id(n)).collect();
    for &b in &pile {
        bonus_detach(&mut s, b);
        s.bonus_discard.insert(b);
    }
    play(&mut s, p, "Steppe Eagle", Habitat::Grassland);
    for &b in &pile[..3] {
        assert!(matches!(top(&s), Frame::BonusDiscardDraw { .. }), "{:?}", top(&s));
        force(&mut s, Outcome::Bonus(b));
    }
    assert!(matches!(top_x(&s), Some(XFrame::KeepPublic { .. })), "{:?}", top(&s));
    step(&mut s, Step::Bonus(pile[1]));
    let bonus = s.players[p as usize].bonus;
    assert_eq!(bonus.len(), 1);
    assert!(bonus.contains(pile[1]));
    assert!(s.bonus_public.contains(pile[1]));
    for b in [pile[0], pile[2], pile[3]] {
        assert!(s.bonus_discard.contains(b));
    }
}

// ===========================================================================
// Teal powers (round end)
// ===========================================================================

/// Common Pheasant: a bird with 2+ eggs in each habitat: lay 3 eggs here.
#[test]
fn round_end_lay3_common_pheasant() {
    let mut s = promo(34);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Common Pheasant", 0);
    put(&mut s, p, Habitat::Forest, "Blue-Gray Gnatcatcher", 2);
    put(&mut s, p, Habitat::Grassland, "Killdeer", 2);
    put(&mut s, p, Habitat::Wetland, "Mallard", 2);
    round_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Forest, 0);
    assert_eq!(eggs(&s, p, Habitat::Forest, 0), 3);
}

/// Common Snipe: 1 card per action type used this round; keep 1 or tuck 1;
/// discard the rest.
#[test]
fn round_end_action_types_common_snipe() {
    let mut s = promo(35);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Common Snipe", 0);
    // Played a bird, gained food and drew cards this round: 3 types.
    s.players[p as usize].cubes_on = [1, 2, 0, 1];
    round_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Wetland, 0);
    draw_this(&mut s, "Killdeer");
    draw_this(&mut s, "Mallard");
    draw_this(&mut s, "Mourning Dove");
    assert!(matches!(top_x(&s), Some(XFrame::LookKeep { .. })), "{:?}", top(&s));
    step(&mut s, Step::No); // tuck
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(tucked(&s, p, Habitat::Wetland, 0), 1);
    assert!(s.discard.contains(card("Killdeer")) && s.discard.contains(card("Mourning Dove")));
    assert!(!has_card(&s, p, "Mallard"));
}

/// Eurasian Curlew: in the same habitat as a predator: lay 2 eggs here.
#[test]
fn round_end_predator_row_eurasian_curlew() {
    let mut s = promo(36);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Eurasian Curlew", 0);
    put(&mut s, p, Habitat::Grassland, "American Kestrel", 0);
    round_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Grassland, 0);
    assert_eq!(eggs(&s, p, Habitat::Grassland, 0), 2);
}

/// Chinese Copper Pheasant: in each filled column, lay 1 egg on a bird of it.
#[test]
fn round_end_column_lay_chinese_copper_pheasant() {
    let mut s = promo(37);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Chinese Copper Pheasant", 0);
    put(&mut s, p, Habitat::Forest, "Blue-Gray Gnatcatcher", 0);
    put(&mut s, p, Habitat::Forest, "American Redstart", 0);
    put(&mut s, p, Habitat::Grassland, "Killdeer", 0);
    put(&mut s, p, Habitat::Grassland, "Baird's Sparrow", 0);
    put(&mut s, p, Habitat::Wetland, "Mallard", 0);
    put(&mut s, p, Habitat::Wetland, "Wilson's Snipe", 0);
    round_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Forest, 0);
    // Column 0 first: only its birds.
    let ls = steps(&s);
    assert_eq!(ls.len(), 3, "{ls:?}");
    assert!(!ls.contains(&Step::Slot(Habitat::Forest, 2)), "column 2 is not filled");
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    step(&mut s, Step::Slot(Habitat::Grassland, 1));
    assert_eq!(eggs(&s, p, Habitat::Wetland, 0), 1);
    assert_eq!(eggs(&s, p, Habitat::Grassland, 1), 1);
    assert_eq!(s.players[p as usize].total_eggs(), 2);
}

/// Pacific Sea-Eagle: tuck 1 hand card; 1 [fish] cached per [fish] in its cost.
#[test]
fn round_end_tuck_count_fish_pacific_sea_eagle() {
    let mut s = promo(38);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Pacific Sea-Eagle", 0);
    set_hand(&mut s, p, &["Bald Eagle", "Mallard"]);
    round_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Forest, 0);
    assert!(matches!(top_x(&s), Some(XFrame::TuckCount { .. })), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Bald Eagle"))); // 2 [fish] + 1 [rodent]
    assert_eq!(tucked(&s, p, Habitat::Forest, 0), 1);
    assert_eq!(cached(&s, p, Habitat::Forest, 0, Food::Fish), 2);
    assert!(!has_card(&s, p, "Bald Eagle"));
}

// ===========================================================================
// Yellow powers (game end)
// ===========================================================================

/// Common Murre: tuck 1 from the deck per other bird in its row and column.
#[test]
fn game_end_row_column_tuck_common_murre() {
    let mut s = promo(39);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Common Murre", 0);
    put(&mut s, p, Habitat::Wetland, "Mallard", 0);
    put(&mut s, p, Habitat::Forest, "Blue-Gray Gnatcatcher", 0);
    put(&mut s, p, Habitat::Grassland, "Killdeer", 0);
    put(&mut s, p, Habitat::Grassland, "Baird's Sparrow", 0); // neither row nor column
    game_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Wetland, 0);
    chances(&mut s);
    assert_eq!(tucked(&s, p, Habitat::Wetland, 0), 3);
}

/// Crested Tit: exactly 5 food types in supply: cache 4 food here
/// ([DECISION] P7: an unconstrained [wild] cache is [rodent]).
#[test]
fn game_end_five_types_crested_tit() {
    let mut s = promo(40);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Crested Tit", 0);
    zero_food(&mut s, p);
    for f in [Food::Invertebrate, Food::Seed, Food::Fish, Food::Fruit, Food::Rodent] {
        set_food(&mut s, p, f, 1);
    }
    game_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Forest, 0);
    assert_eq!(slot(&s, p, Habitat::Forest, 0).cached_total(), 4);
    assert_eq!(cached(&s, p, Habitat::Forest, 0, Food::Rodent), 4);
}

/// Iberian Magpie: lay 2 eggs on each adjacent bird with a platform nest.
#[test]
fn game_end_adjacent_platform_iberian_magpie() {
    let mut s = promo(41);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Mourning Dove", 0); // platform, left
    put(&mut s, p, Habitat::Forest, "Iberian Magpie", 0);
    put(&mut s, p, Habitat::Forest, "Blue-Gray Gnatcatcher", 0); // bowl, right
    put(&mut s, p, Habitat::Grassland, "Killdeer", 0);
    put(&mut s, p, Habitat::Grassland, "Inca Dove", 0); // platform, below
    put(&mut s, p, Habitat::Grassland, "Chihuahuan Raven", 0); // platform, not adjacent
    game_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Forest, 1);
    assert_eq!(eggs(&s, p, Habitat::Forest, 0), 2);
    assert_eq!(eggs(&s, p, Habitat::Grassland, 1), 2);
    assert_eq!(eggs(&s, p, Habitat::Forest, 2), 0);
    assert_eq!(eggs(&s, p, Habitat::Grassland, 2), 0);
    assert_eq!(eggs(&s, p, Habitat::Forest, 1), 0);
}

/// Nicobar Pigeon: tuck up to 5 hand cards here.
#[test]
fn game_end_tuck_up_to_5_nicobar_pigeon() {
    let mut s = promo(42);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Nicobar Pigeon", 0);
    set_hand(&mut s, p, &["Mallard", "Killdeer", "Mourning Dove", "Barn Swallow", "Canada Goose", "Bald Eagle"]);
    game_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Forest, 0);
    for _ in 0..5 {
        let st = steps(&s).into_iter().find(|st| matches!(st, Step::Card(_))).expect("a card to tuck");
        step(&mut s, st);
    }
    assert!(
        engine::node(&s) == Node::Terminal || !steps(&s).iter().any(|st| matches!(st, Step::Card(_))),
        "at most 5"
    );
    assert_eq!(tucked(&s, p, Habitat::Forest, 0), 5);
    assert_eq!(hand_len(&s, p), 1);
}

/// Pinktail: tuck 1 from the deck per bird with a flocking power, itself included.
#[test]
fn game_end_flocking_tuck_pinktail() {
    let mut s = promo(43);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Pinktail", 0);
    put(&mut s, p, Habitat::Forest, "Pine Siskin", 0); // flocking
    put(&mut s, p, Habitat::Wetland, "Ring-Billed Gull", 0); // flocking
    put(&mut s, p, Habitat::Wetland, "Mallard", 0);
    game_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Grassland, 0);
    chances(&mut s);
    assert_eq!(tucked(&s, p, Habitat::Grassland, 0), 3);
}

/// Sulu Hornbill: choose another player; draw 1 bonus card per bird of theirs
/// with a bonus-card power; keep 1. (The engine takes the best player.)
#[test]
fn game_end_bonus_per_bonus_birds_sulu_hornbill() {
    let mut s = promo(44);
    let p = s.active.0;
    let (q1, q2) = (seat_after(&s, p), seat_before(&s, p));
    put(&mut s, p, Habitat::Forest, "Sulu Hornbill", 0);
    put(&mut s, q1, Habitat::Wetland, "Atlantic Puffin", 0);
    put(&mut s, q1, Habitat::Forest, "Bell's Vireo", 0);
    put(&mut s, q2, Habitat::Forest, "Cassin's Finch", 0);
    set_bonus(&mut s, p, &[]);
    game_end(&mut s, p);
    teal_slot(&mut s, p, Habitat::Forest, 0);
    let a = bonus_this(&mut s, "Anatomist");
    let b = bonus_this(&mut s, "Historian");
    assert!(!matches!(engine::node(&s), Node::Chance), "2 bonus cards drawn");
    step(&mut s, Step::Bonus(b));
    let bonus = s.players[p as usize].bonus;
    assert_eq!(bonus.len(), 1);
    assert!(bonus.contains(b));
    assert!(s.bonus_discard.contains(a));
}

// ===========================================================================
// Pink powers (§PR-4.1)
// ===========================================================================

/// Black-Necked Grebe: another player plays a bird costing 3 food: draw 1.
#[test]
fn pink_cost3_black_necked_grebe() {
    let mut s = promo(45);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Wetland, "Black-Necked Grebe", 0);
    let hand = hand_len(&s, q);
    play(&mut s, p, "Northern Bobwhite", Habitat::Grassland); // 3 [seed]
    drive_until(&mut s, |s| matches!(top(s), Frame::DrawCards { p: Seat(x), .. } if x == q) || turn_over(s));
    draw_deck_this(&mut s, q, "Killdeer");
    assert_eq!(hand_len(&s, q), hand + 1);

    // A 1-food bird: nothing.
    let mut s = promo(45);
    let p = s.active.0;
    put(&mut s, q, Habitat::Wetland, "Black-Necked Grebe", 0);
    let hand = hand_len(&s, q);
    play(&mut s, p, "Mourning Dove", Habitat::Grassland);
    drive_until(&mut s, |s| matches!(top(s), Frame::DrawCards { p: Seat(x), .. } if x == q) || turn_over(s));
    assert!(turn_over(&s), "{:?}", top(&s));
    assert_eq!(hand_len(&s, q), hand);
}

/// Eurasian Wren: another player plays a bird with a WHEN PLAYED power: gain 1 die.
#[test]
fn pink_white_played_eurasian_wren() {
    let mut s = promo(46);
    let p = s.active.0;
    let q = seat_before(&s, p);
    put(&mut s, q, Habitat::Forest, "Eurasian Wren", 0);
    zero_food(&mut s, q);
    set_feeder(&mut s, &[Face::Fish, Face::Fish, Face::Fish, Face::Fish, Face::Fish]);
    play(&mut s, p, "American Goldfinch", Habitat::Grassland); // gains 3 [seed]
    drive_until(&mut s, |s| is_pink_offer(s, q) || turn_over(s));
    assert!(is_pink_offer(&s, q), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    assert_eq!(fd(&s, q, Food::Fish), 1);
}

/// Merlin: another player tucks behind a bird with a flocking power: tuck 1
/// from the deck here. (With the European expansion in the game; see the
/// promo-only test below.)
#[test]
fn pink_flock_tuck_merlin() {
    let mut sets = vec![Set::European];
    sets.extend_from_slice(&PROMOS);
    let mut s = promo_sets(3, &sets, 47);
    let p = s.active.0;
    let h = home("European Serin");
    put(&mut s, p, h, "European Serin", 0); // flocking: tucks 3
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Merlin", 0);
    zero_food(&mut s, p);
    set_food(&mut s, p, Food::Seed, 1);
    activate(&mut s, h);
    drive_until(&mut s, |s| is_pink_offer(s, q) || turn_over(s));
    assert!(is_pink_offer(&s, q), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    chances(&mut s);
    assert_eq!(tucked(&s, q, Habitat::Forest, 0), 1);
    assert_eq!(tucked(&s, p, h, 0), 3);
}

/// Merlin in a game with the promo packs but without the European
/// expansion: the tuck behind a flocking bird must still trigger it.
#[test]

fn pink_flock_tuck_merlin_without_european() {
    let (mut s, p, h) = at_offer("European Serin", 47);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Merlin", 0);
    zero_food(&mut s, p);
    set_food(&mut s, p, Food::Seed, 1);
    activate(&mut s, h);
    drive_until(&mut s, |s| is_pink_offer(s, q) || turn_over(s));
    assert!(is_pink_offer(&s, q), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    chances(&mut s);
    assert_eq!(tucked(&s, q, Habitat::Forest, 0), 1);
}

/// Black-and-Yellow Broadbill: another player caches food: cache 1 food
/// from the supply here (Whiskered Treeswift's cache triggers it).
#[test]
fn pink_cache_black_and_yellow_broadbill() {
    let (mut s, p, h) = at_offer("Whiskered Treeswift", 48);
    let q = seat_before(&s, p);
    put(&mut s, q, Habitat::Forest, "Black-and-Yellow Broadbill", 0);
    zero_food(&mut s, p);
    set_food(&mut s, p, Food::Invertebrate, 1);
    let q_food = food(&s, q);
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Invertebrate));
    drive_until(&mut s, |s| slot(s, q, Habitat::Forest, 0).cached_total() > 0 || is_pink_offer(s, q) || turn_over(s));
    if is_pink_offer(&s, q) {
        step(&mut s, Step::Yes);
    }
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 1);
    assert_eq!(slot(&s, q, Habitat::Forest, 0).cached_total(), 1);
    assert_eq!(food(&s, q), q_food, "from the general supply");
}

/// "For any reason": a core cache-from-supply power (Carolina Chickadee)
/// must trigger Black-and-Yellow Broadbill too.
#[test]
fn pink_cache_core_power_black_and_yellow_broadbill() {
    let (mut s, p, h) = at_offer("Carolina Chickadee", 48); // caches 1 [seed]
    let q = seat_before(&s, p);
    put(&mut s, q, Habitat::Forest, "Black-and-Yellow Broadbill", 0);
    activate(&mut s, h);
    drive_until(&mut s, |s| slot(s, q, Habitat::Forest, 0).cached_total() > 0 || is_pink_offer(s, q) || turn_over(s));
    if is_pink_offer(&s, q) {
        step(&mut s, Step::Yes);
    }
    assert_eq!(cached(&s, p, h, 0, Food::Seed), 1);
    assert_eq!(slot(&s, q, Habitat::Forest, 0).cached_total(), 1);
}

/// A die cached from the feeder (Taiwan Blue-Magpie) is a cache too: it
/// must trigger Black-and-Yellow Broadbill.
#[test]
fn pink_cache_from_feeder_black_and_yellow_broadbill() {
    let (mut s, p, h) = at_offer("Taiwan Blue-Magpie", 50);
    let q = seat_before(&s, p);
    put(&mut s, q, Habitat::Forest, "Black-and-Yellow Broadbill", 0);
    zero_food(&mut s, p);
    set_hand(&mut s, p, &["Killdeer"]);
    set_feeder(&mut s, &[Face::Seed, Face::Seed, Face::Fish, Face::Fish, Face::Fish]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Killdeer")));
    step(&mut s, Step::Die(Face::Seed, Food::Seed));
    step(&mut s, Step::No);
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    assert_eq!(cached(&s, p, h, 0, Food::Fish), 1);
    drive_until(&mut s, |s| slot(s, q, Habitat::Forest, 0).cached_total() > 0 || is_pink_offer(s, q) || turn_over(s));
    if is_pink_offer(&s, q) {
        step(&mut s, Step::Yes);
    }
    assert_eq!(slot(&s, q, Habitat::Forest, 0).cached_total(), 1);
}

/// Indian Courser: another player takes the draw-cards action: at the end of
/// their turn, take 1 tray card.
#[test]
fn pink_draw_action_tray_indian_courser() {
    let mut s = promo(49);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Grassland, "Indian Courser", 0);
    set_tray(&mut s, [Some("Mallard"), Some("Killdeer"), Some("Mourning Dove")]);
    step(&mut s, DRAW);
    // The active player draws from the deck.
    drive_until(&mut s, |s| steps(s).contains(&Step::Deck) || is_pink_offer(s, q));
    if steps(&s).contains(&Step::Deck) {
        step(&mut s, Step::Deck);
    }
    drive_until(&mut s, |s| is_pink_offer(s, q));
    step(&mut s, Step::Yes);
    drive_until(&mut s, |s| matches!(top_x(s), Some(XFrame::TrayTakeAny { .. })));
    assert!(steps(&s).contains(&Step::Card(card("Killdeer"))));
    step(&mut s, Step::Card(card("Killdeer")));
    assert!(has_card(&s, q, "Killdeer"));
    assert!(s.players[q as usize].hand_public.contains(card("Killdeer")));
}

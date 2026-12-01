//! Per-bird power tests for the promo packs (RULES-PROMOS §PR-6): British
//! Birds (promoUK) and Birds of New Zealand (promoNZ), 25 birds each. Every
//! bird is named in a test that runs its power through a real turn: brown
//! powers by taking the row's action, white powers by playing the bird, teal
//! at the round end, yellow at the game end, pink on another player's turn.

mod common;
mod promo_helpers;
use promo_helpers::*;
use wingspan::data::Nest;

const INV: usize = Food::Invertebrate as usize;
const SEED: usize = Food::Seed as usize;
const FISH: usize = Food::Fish as usize;
const FRUIT: usize = Food::Fruit as usize;
const RODENT: usize = Food::Rodent as usize;

/// The pending bonus draw draws `name` (taken from wherever it was).
fn bonus_this(s: &mut GameState, name: &str) -> BonusId {
    let b = bonus_id(name);
    bonus_detach(s, b);
    s.bonus_deck.insert(b);
    force(s, Outcome::Bonus(b));
    b
}

/// `p` holds exactly the bonus cards `names`.
fn set_bonus(s: &mut GameState, p: u8, names: &[&str]) -> Vec<BonusId> {
    for b in s.players[p as usize].bonus.iter().collect::<Vec<_>>() {
        s.players[p as usize].bonus.remove(b);
        s.bonus_discard.insert(b);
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

fn hand_len(s: &GameState, p: u8) -> u32 {
    s.players[p as usize].hand.len()
}

fn bonus_len(s: &GameState, p: u8) -> u32 {
    s.players[p as usize].bonus.len()
}

/// Play out the rest of the active player's turn (declining what can be).
fn finish_turn(s: &mut GameState) {
    let a = s.active;
    drive_until(s, |s| s.active != a && matches!(s.stack.top(), Some(Frame::ChooseAction)));
}

/// Step until an `OfferPink` for `q` is on top, then accept it.
fn accept_pink(s: &mut GameState, q: u8) {
    drive_until(s, |s| matches!(top(s), Frame::Power(PFrame::OfferPink { q: o, .. }) if o.0 == q));
    step(s, Step::Yes);
}

// ---------------------------------------------------------------------------
// promoUK: white
// ---------------------------------------------------------------------------

/// §PR-6 Dartford Warbler / Meadow Pipit (white): every player lays 1 egg on
/// each of their birds with a bowl / ground nest (the played bird included).
#[test]
fn all_lay_each_nest_dartford_warbler_meadow_pipit() {
    // (bird, nest, own matching bird, other's matching bird, other's non-matching bird)
    for (name, nest, mine, yes, no) in [
        ("Dartford Warbler", Nest::Bowl, "Cedar Waxwing", "American Robin", "Mallard"),
        ("Meadow Pipit", Nest::Ground, "Killdeer", "Mallard", "American Robin"),
    ] {
        let mut s = promo(101);
        let p = s.active.0;
        let q = seat_after(&s, p);
        let r = seat_before(&s, p);
        assert!(bird(card(name)).nest.matches(nest));
        put(&mut s, p, Habitat::Forest, mine, 0);
        put(&mut s, p, Habitat::Wetland, "Canvasback", 0); // a star nest is every nest
        put(&mut s, q, home(yes), yes, 0);
        put(&mut s, q, home(no), no, 0);
        let others = s.players[r as usize].total_eggs();
        play(&mut s, p, name, Habitat::Grassland);
        accept_white(&mut s); // everyone lays: offered ([DECISION] P46)
        assert_eq!(slot(&s, p, Habitat::Grassland, 0).eggs, 1, "{name}: itself");
        assert_eq!(slot(&s, p, Habitat::Forest, 0).eggs, 1, "{name}: own {mine}");
        assert_eq!(slot(&s, p, Habitat::Wetland, 0).eggs, 1, "{name}: own Canvasback (star nest)");
        assert_eq!(slot(&s, q, home(yes), 0).eggs, 1, "{name}: other player's {yes}");
        assert_eq!(slot(&s, q, home(no), 0).eggs, 0, "{name}: other player's {no}");
        assert_eq!(s.players[r as usize].total_eggs(), others);
    }
}

/// §PR-6 Garden Warbler (white): play another bird in its habitat (paid as
/// usual), then lay 1 egg on both.
#[test]
fn play_plus_lay_both_garden_warbler() {
    let mut s = promo(102);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Mallard", 1); // pays the egg of the second forest bird
    play(&mut s, p, "Garden Warbler", Habitat::Forest);
    assert!(matches!(top(&s), Frame::PlayPick { .. }), "{:?}", top(&s));
    let c = give(&mut s, p, "Northern Cardinal");
    afford(&mut s, p, "Northern Cardinal");
    step(&mut s, Step::Card(c));
    pay_through(&mut s, Habitat::Forest);
    drive_until(&mut s, turn_over);
    assert_eq!(s.players[p as usize].birds_in(Habitat::Forest), 2);
    assert_eq!(slot(&s, p, Habitat::Forest, 0).eggs, 1, "Garden Warbler");
    assert_eq!(slot(&s, p, Habitat::Forest, 1).bird, card("Northern Cardinal").0);
    assert_eq!(slot(&s, p, Habitat::Forest, 1).eggs, 1, "the extra bird");
}

/// §PR-6 Manx Shearwater (white): tuck 1 from the deck per star-nest bird
/// (itself included).
#[test]
fn tuck_per_star_nest_manx_shearwater() {
    let mut s = promo(103);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Canvasback", 1); // star nest; pays the egg
    put(&mut s, p, Habitat::Forest, "American Robin", 0); // bowl
    play(&mut s, p, "Manx Shearwater", Habitat::Wetland);
    accept_white(&mut s); // deck tucks: offered ([DECISION] P46)
    chances(&mut s);
    assert_eq!(slot(&s, p, Habitat::Wetland, 1).tucked, 2);
}

/// §PR-3.4 Western Capercaillie (white): draw 2 new bonus cards, keep 1, give
/// the other to another player.
#[test]
fn bonus_keep_give_western_capercaillie() {
    let mut s = promo(104);
    let p = s.active.0;
    let q = seat_before(&s, p);
    let (bp, bq) = (bonus_len(&s, p), bonus_len(&s, q));
    play(&mut s, p, "Western Capercaillie", Habitat::Forest);
    accept_white(&mut s); // a card is given: offered ([DECISION] P46)
    let a = bonus_this(&mut s, "Anatomist");
    let b = bonus_this(&mut s, "Food Web Expert");
    assert!(matches!(top_x(&s), Some(XFrame::BonusGive { stage: 0, .. })), "{:?}", top(&s));
    step(&mut s, Step::Bonus(a));
    assert!(steps(&s).contains(&Step::Seat(Seat(q))));
    step(&mut s, Step::Seat(Seat(q)));
    assert!(s.players[p as usize].bonus.contains(a));
    assert!(s.players[q as usize].bonus.contains(b));
    assert!(s.players[p as usize].gave_bonus.contains(b), "the giver knows the given card");
    assert_eq!((bonus_len(&s, p), bonus_len(&s, q)), (bp + 1, bq + 1));
}

// ---------------------------------------------------------------------------
// promoUK: brown
// ---------------------------------------------------------------------------

/// §PR-2.3 Ruddy Turnstone: the revealed card is discarded; [inv] in its
/// cost gains 1 [inv], otherwise nothing.
#[test]
fn reveal_gain_inv_ruddy_turnstone() {
    for (drawn, gain) in [("Killdeer", 1), ("Barn Owl", 0)] {
        let (mut s, p, h) = at_offer("Ruddy Turnstone", 105);
        activate(&mut s, h);
        let before = food(&s, p)[INV];
        draw_this(&mut s, drawn);
        assert_eq!(food(&s, p)[INV], before + gain, "{drawn}");
        assert!(s.discard.contains(card(drawn)));
    }
}

/// §PR-6 Eurasian Wigeon: take a tray card with [seed] in its cost (after
/// an optional reset / refill of the tray).
#[test]
fn tray_cost_take_eurasian_wigeon() {
    let (mut s, p, h) = at_offer("Eurasian Wigeon", 106);
    for (k, n) in ["Barn Owl", "Mourning Dove", "Belted Kingfisher"].iter().enumerate() {
        let c = card(n);
        detach(&mut s, c);
        s.tray[k] = c.0;
    }
    activate(&mut s, h);
    // The tray preparation (reset / refill) is declined.
    drive_until(&mut s, |s| top_x(s).is_some());
    assert!(matches!(top_x(&s), Some(XFrame::TrayCostPick { .. })), "{:?}", top(&s));
    assert_eq!(steps(&s), vec![Step::Card(card("Mourning Dove"))]);
    let n = hand_len(&s, p);
    step(&mut s, Step::Card(card("Mourning Dove")));
    assert!(s.players[p as usize].hand.contains(card("Mourning Dove")));
    assert_eq!(hand_len(&s, p), n + 1);
}

/// §PR-6 European Golden Plover: tuck a hand card; then every player gains
/// 1 die from the feeder, starting with the chosen player.
#[test]
fn tuck_each_gains_european_golden_plover() {
    let (mut s, p, h) = at_offer("European Golden Plover", 107);
    set_hand(&mut s, p, &["Mallard"]);
    set_feeder(&mut s, &[Face::Fish, Face::Fish, Face::Fish, Face::Fish, Face::Fish]);
    let before: Vec<u32> = (0..3).map(|q| s.players[q].total_food()).collect();
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert!(matches!(top(&s), Frame::Power(PFrame::ChooseFirst { .. })), "{:?}", top(&s));
    let q = seat_after(&s, p);
    step(&mut s, Step::Seat(Seat(q)));
    for _ in 0..3 {
        drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::FeederGain { .. })));
        step(&mut s, Step::Die(Face::Fish, Food::Fish));
    }
    for k in 0..3 {
        assert_eq!(s.players[k].total_food(), before[k] + 1, "seat {k}");
    }
}

/// §PR-6 European Greenfinch: gain every [seed] die in the feeder (the
/// [inv]/[seed] die too).
#[test]
fn gain_all_seed_european_greenfinch() {
    let (mut s, p, h) = at_offer("European Greenfinch", 108);
    set_feeder(&mut s, &[Face::Seed, Face::Seed, Face::InvertebrateSeed, Face::Fish, Face::Rodent]);
    let seed = food(&s, p)[SEED];
    activate(&mut s, h);
    if matches!(top(&s), Frame::Power(PFrame::GainAll { .. })) {
        step(&mut s, Step::Yes);
    }
    assert_eq!(food(&s, p)[SEED], seed + 3);
    assert_eq!(s.feeder_count(), 2);
}

/// §PR-6 European Shag: tuck a hand card to gain 1 [fish] from the supply.
#[test]
fn tuck_gain_fish_european_shag() {
    let (mut s, p, h) = at_offer("European Shag", 109);
    set_hand(&mut s, p, &["Mallard"]);
    let fish = food(&s, p)[FISH];
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert_eq!(food(&s, p)[FISH], fish + 1);
    assert_eq!(hand_len(&s, p), 0);
}

/// §PR-6 Lesser Spotted Woodpecker: discard 1 [inv] to lay 2 eggs here.
#[test]
fn discard_inv_lay2_lesser_spotted_woodpecker() {
    let (mut s, p, h) = at_offer("Lesser Spotted Woodpecker", 110);
    s.players[p as usize].food = [1, 0, 0, 0, 0, 0];
    activate(&mut s, h);
    assert_eq!(slot(&s, p, h, 0).eggs, 2);
    assert_eq!(food(&s, p)[INV], 0);
    // Without [inv] the power is not offered.
    let (mut s, p, h) = at_offer("Lesser Spotted Woodpecker", 110);
    s.players[p as usize].food = [0, 1, 1, 1, 1, 0];
    assert!(!offered(&mut s, h));
}

/// §PR-6 Sandwich Tern: give 1 [fish] to another player; then tuck 1 from
/// the deck and lay 1 egg here.
#[test]
fn give_fish_tuck_lay_sandwich_tern() {
    let (mut s, p, h) = at_offer("Sandwich Tern", 111);
    let q = seat_after(&s, p);
    s.players[p as usize].food = [0, 0, 1, 0, 0, 0];
    let qf = food(&s, q)[FISH];
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Fish));
    assert_eq!(steps(&s).len(), 2, "either other player");
    step(&mut s, Step::Seat(Seat(q)));
    chances(&mut s);
    assert_eq!(food(&s, p)[FISH], 0);
    assert_eq!(food(&s, q)[FISH], qf + 1);
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert_eq!(slot(&s, p, h, 0).eggs, 1);
}

/// §PR-6 Whooper Swan: tuck 1 hand card behind each of 1-3 birds of its
/// column; having tucked, draw 1.
#[test]
fn tuck_column_whooper_swan() {
    let mut s = promo(112);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "American Robin", 0);
    put(&mut s, p, Habitat::Grassland, "Whooper Swan", 0);
    put(&mut s, p, Habitat::Wetland, "Mallard", 0);
    put(&mut s, p, Habitat::Wetland, "Canvasback", 0); // another column
    set_hand(&mut s, p, &["Killdeer", "Barn Owl", "Blue Jay"]);
    activate(&mut s, Habitat::Grassland);
    let mut v = steps(&s);
    v.sort_by_key(|st| format!("{st:?}"));
    assert_eq!(v.len(), 3, "the three birds of column 0: {v:?}");
    // Cards go in id order (one canonical order per set of tucks).
    let mut ids: Vec<CardId> = s.players[p as usize].hand.iter().collect();
    ids.sort_by_key(|c| c.0);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    step(&mut s, Step::Card(ids[0]));
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    step(&mut s, Step::Card(ids[1]));
    assert_eq!(steps(&s), vec![Step::Stop]);
    step(&mut s, Step::Stop);
    assert_eq!(slot(&s, p, Habitat::Forest, 0).tucked, 1);
    assert_eq!(slot(&s, p, Habitat::Wetland, 0).tucked, 1);
    assert_eq!(slot(&s, p, Habitat::Grassland, 0).tucked, 0);
    assert_eq!(hand_len(&s, p), 1);
    // The card draw.
    drive_until(&mut s, |s| hand_len(s, s.active.0) == 2 || turn_over(s));
    assert_eq!(hand_len(&s, p), 2);
}

// ---------------------------------------------------------------------------
// promoUK: teal
// ---------------------------------------------------------------------------

/// §PR-6 European Stonechat (teal): discard up to 3 [inv]/[seed]/[fruit]:
/// 1 egg here each.
#[test]
fn discard_for_eggs_european_stonechat() {
    let mut s = promo(113);
    put(&mut s, 0, Habitat::Grassland, "European Stonechat", 0);
    s.players[0].food = [1, 1, 1, 1, 0, 0];
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Grassland, 0);
    assert!(!steps(&s).contains(&Step::Food(Food::Fish)));
    step(&mut s, Step::Food(Food::Invertebrate));
    step(&mut s, Step::Food(Food::Seed));
    if steps(&s).contains(&Step::Stop) {
        step(&mut s, Step::Stop);
    }
    assert_eq!(slot(&s, 0, Habitat::Grassland, 0).eggs, 2);
    assert_eq!(food(&s, 0), [0, 0, 1, 1, 0, 0]);
}

/// §PR-6 Sand Martin (teal): tuck 1 from the deck per other bird in its habitat.
#[test]
fn tuck_per_row_sand_martin() {
    let mut s = promo(114);
    put(&mut s, 0, Habitat::Grassland, "Killdeer", 0);
    put(&mut s, 0, Habitat::Grassland, "Sand Martin", 0);
    put(&mut s, 0, Habitat::Grassland, "American Robin", 0);
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Grassland, 1);
    chances(&mut s);
    assert_eq!(slot(&s, 0, Habitat::Grassland, 1).tucked, 2);
}

/// §PR-6 Western Jackdaw (teal): cache up to 3 food from your supply here;
/// gain 1 die from the feeder per food cached.
#[test]
fn cache_for_dice_western_jackdaw() {
    let mut s = promo(115);
    put(&mut s, 0, Habitat::Forest, "Western Jackdaw", 0);
    s.players[0].food = [1, 0, 2, 0, 0, 0];
    set_feeder(&mut s, &[Face::Rodent, Face::Rodent, Face::Rodent, Face::Rodent, Face::Rodent]);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    step(&mut s, Step::Food(Food::Invertebrate));
    step(&mut s, Step::Food(Food::Fish));
    step(&mut s, Step::Stop);
    for _ in 0..2 {
        drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::FeederGain { .. })));
        step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    }
    assert_eq!(cached(&s, 0, Habitat::Forest, 0, Food::Invertebrate), 1);
    assert_eq!(cached(&s, 0, Habitat::Forest, 0, Food::Fish), 1);
    assert_eq!(food(&s, 0), [0, 0, 1, 0, 2, 0]);
}

/// §PR-6 Willow Warbler (teal): choose another player; tuck 1 from the deck
/// per action cube on their [forest].
#[test]
fn cubes_tuck_willow_warbler() {
    let mut s = promo(116);
    put(&mut s, 0, Habitat::Forest, "Willow Warbler", 0);
    s.players[1].cubes_on[1 + Habitat::Forest as usize] = 3;
    s.players[2].cubes_on[1 + Habitat::Forest as usize] = 1;
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    chances(&mut s);
    assert_eq!(slot(&s, 0, Habitat::Forest, 0).tucked, 3, "the player with the most cubes");
}

// ---------------------------------------------------------------------------
// promoUK: yellow
// ---------------------------------------------------------------------------

/// §PR-6 Eurasian Blackcap (yellow): 1 egg on each bird with [fruit] in its
/// cost (itself included).
#[test]
fn lay_each_fruit_eurasian_blackcap() {
    let mut s = promo(117);
    put(&mut s, 0, Habitat::Forest, "Eurasian Blackcap", 0);
    put(&mut s, 0, Habitat::Forest, "Northern Cardinal", 0); // fruit
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0); // no fruit
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    assert_eq!(slot(&s, 0, Habitat::Forest, 0).eggs, 1);
    assert_eq!(slot(&s, 0, Habitat::Forest, 1).eggs, 1);
    assert_eq!(slot(&s, 0, Habitat::Wetland, 0).eggs, 0);
}

/// §PR-6 Marsh Warbler (yellow): copy a game-end power of a neighbour's bird
/// (here Eurasian Blackcap: Marsh Warbler itself has [fruit] in its cost).
#[test]
fn copy_yellow_marsh_warbler() {
    let mut s = promo(118);
    put(&mut s, 0, Habitat::Forest, "Marsh Warbler", 0);
    put(&mut s, 0, Habitat::Forest, "Northern Cardinal", 0);
    put(&mut s, 1, Habitat::Forest, "Eurasian Blackcap", 0);
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    if matches!(top_x(&s), Some(XFrame::CopyYellowSeat { .. })) {
        step(&mut s, Step::Seat(Seat(1)));
    }
    assert!(matches!(top_x(&s), Some(XFrame::CopyYellowPick { .. })), "{:?}", top(&s));
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!(slot(&s, 0, Habitat::Forest, 0).eggs, 1, "Marsh Warbler");
    assert_eq!(slot(&s, 0, Habitat::Forest, 1).eggs, 1, "Northern Cardinal");
    assert_eq!(slot(&s, 1, Habitat::Forest, 0).eggs, 0, "the copied bird's owner gets nothing");
}

/// §PR-6 Tawny Owl (yellow): tuck a hand card; 1 [rodent] cached here per
/// [rodent] in its cost.
#[test]
fn tuck_count_rodent_tawny_owl() {
    let mut s = promo(119);
    put(&mut s, 0, Habitat::Forest, "Tawny Owl", 0);
    set_hand(&mut s, 0, &["Barn Owl", "Mallard"]);
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    step(&mut s, Step::Card(card("Barn Owl")));
    assert_eq!(slot(&s, 0, Habitat::Forest, 0).tucked, 1);
    assert_eq!(cached(&s, 0, Habitat::Forest, 0, Food::Rodent), 2);
}

/// §PR-3.2 Western Yellow Wagtail (yellow): it counts double for the bonus
/// cards it qualifies for, scored at the game end only.
#[test]
fn wagtail_doubles_western_yellow_wagtail() {
    let mut s = promo(120);
    put(&mut s, 0, Habitat::Grassland, "Western Yellow Wagtail", 0);
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0); // not [inv]-only
    let b = set_bonus(&mut s, 0, &["Food Web Expert"])[0];
    assert_eq!(wingspan::score::bonus_count_in(&s, &s.players[0], b, false), 1);
    assert_eq!(wingspan::score::bonus_count_in(&s, &s.players[0], b, true), 2);
    // Ecologist: the Wagtail's habitat counts 1 more bird (ruling), so a
    // habitat that was the fewest by 1 is no longer below the others.
    let mut e = promo(120);
    put(&mut e, 0, Habitat::Forest, "Western Yellow Wagtail", 0);
    put(&mut e, 0, Habitat::Grassland, "Killdeer", 0);
    put(&mut e, 0, Habitat::Grassland, "Eastern Bluebird", 0);
    put(&mut e, 0, Habitat::Wetland, "Mallard", 0);
    put(&mut e, 0, Habitat::Wetland, "Canvasback", 0);
    let eco = bonus_id("Ecologist");
    assert_eq!(wingspan::score::bonus_count_in(&e, &e.players[0], eco, false), 1);
    assert_eq!(wingspan::score::bonus_count_in(&e, &e.players[0], eco, true), 2);
    game_end(&mut s, 0);
    drive_until(&mut s, |s| engine::node(s) == Node::Terminal);
    assert_eq!(wingspan::score::breakdown(&s, Seat(0)).bonus, 4, "2 birds counted at 2 points each");
}

// ---------------------------------------------------------------------------
// promoUK: pink
// ---------------------------------------------------------------------------

/// §PR-4.1 Eurasian Blue Tit / Song Thrush (pink): another player gains
/// [seed] / [inv]: gain 1 of it from the supply.
#[test]
fn pink_gain_eurasian_blue_tit_song_thrush() {
    for (name, face, f) in [("Eurasian Blue Tit", Face::Seed, Food::Seed), ("Song Thrush", Face::Invertebrate, Food::Invertebrate)] {
        let mut s = promo(121);
        let p = s.active.0;
        let q = seat_after(&s, p);
        put(&mut s, q, Habitat::Forest, name, 0);
        set_feeder(&mut s, &[face, face, Face::Fish, Face::Fish, Face::Fish]);
        let before = food(&s, q)[f as usize];
        step(&mut s, FOOD);
        assert!(matches!(top(&s), Frame::TakeDice { .. }), "{:?}", top(&s));
        step(&mut s, Step::Die(face, f));
        drive_until(&mut s, |s| food(s, q)[f as usize] > before || turn_over(s));
        assert_eq!(food(&s, q)[f as usize], before + 1, "{name}");
        // Another food gains nothing.
        let mut s = promo(121);
        let p = s.active.0;
        let q = seat_after(&s, p);
        put(&mut s, q, Habitat::Forest, name, 0);
        set_feeder(&mut s, &[Face::Fish; 5]);
        let before = food(&s, q);
        step(&mut s, FOOD);
        step(&mut s, Step::Die(Face::Fish, Food::Fish));
        finish_turn(&mut s);
        let _ = p;
        assert_eq!(food(&s, q), before, "{name}: fish");
    }
}

/// §PR-4.1 Song Thrush (pink): [inv] gained from the supply by another
/// player's brown power (Rifleman) triggers it too.
#[test]
fn pink_gain_from_supply_song_thrush() {
    let mut s = promo(221);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, p, Habitat::Forest, "Rifleman", 0);
    put(&mut s, q, Habitat::Forest, "Song Thrush", 0);
    set_feeder(&mut s, &[Face::Fish; 5]);
    let (ip, iq) = (food(&s, p)[INV], food(&s, q)[INV]);
    step(&mut s, FOOD);
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    drive_until(&mut s, is_offer);
    step(&mut s, Step::Yes);
    finish_turn(&mut s);
    assert_eq!(food(&s, p)[INV], ip + 1, "Rifleman");
    assert_eq!(food(&s, q)[INV], iq + 1, "Song Thrush");
}

/// §PR-4.1 Eurasian Skylark (pink): on an opponent's bonus draw, its owner
/// gains a bonus card now and sheds one when that turn ends.
#[test]
fn pink_bonus_eurasian_skylark() {
    let mut s = promo(122);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Grassland, "Eurasian Skylark", 0);
    let nq = bonus_len(&s, q);
    play(&mut s, p, "Atlantic Puffin", Habitat::Wetland);
    bonus_this(&mut s, "Anatomist");
    bonus_this(&mut s, "Food Web Expert");
    drive_until(&mut s, |s| engine::node(s) == Node::Chance && matches!(top(s), Frame::DrawBonus { .. }) || turn_over(s));
    assert!(matches!(top(&s), Frame::DrawBonus { p: o, .. } if o.0 == q), "{:?}", top(&s));
    let got = bonus_this(&mut s, "Backyard Birder");
    assert!(s.players[q as usize].bonus.contains(got));
    assert_eq!(bonus_len(&s, q), nq + 1);
    drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::BonusDiscardN { p: o, .. }) if o.0 == q));
    step(&mut s, Step::Bonus(got));
    assert_eq!(bonus_len(&s, q), nq);
    assert!(s.bonus_discard.contains(got));
}

/// §PR-4.1 Tundra Swan (pink): on an opponent's draw-cards action, its owner
/// takes a deck card when that turn ends.
#[test]
fn pink_draw_eot_tundra_swan() {
    let mut s = promo(123);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Wetland, "Tundra Swan", 0);
    let n = hand_len(&s, q);
    step(&mut s, DRAW);
    finish_turn(&mut s);
    assert_eq!(hand_len(&s, q), n + 1);
    // The food action does not trigger it.
    let mut s = promo(123);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Wetland, "Tundra Swan", 0);
    let n = hand_len(&s, q);
    step(&mut s, FOOD);
    finish_turn(&mut s);
    let _ = p;
    assert_eq!(hand_len(&s, q), n);
}

// ---------------------------------------------------------------------------
// promoNZ: white
// ---------------------------------------------------------------------------

/// §PR-3.4 Black Robin (white): draw 2 new bonus cards; from you, each player
/// gives 1 bonus card to the player on their left; then you discard 1.
#[test]
fn bonus_pass_black_robin() {
    let mut s = promo(124);
    let p = s.active.0;
    let l = seat_after(&s, p);
    let r = seat_before(&s, p);
    set_bonus(&mut s, l, &["Wetland Scientist"]);
    set_bonus(&mut s, r, &["Rodentologist"]);
    let mine = set_bonus(&mut s, p, &["Bird Counter"])[0];
    play(&mut s, p, "Black Robin", Habitat::Forest);
    accept_white(&mut s); // every player passes: offered ([DECISION] P46)
    let a = bonus_this(&mut s, "Anatomist");
    let _b = bonus_this(&mut s, "Food Web Expert");
    // You pass first, then the player on your left, then the one on the right.
    assert!(matches!(top_x(&s), Some(XFrame::BonusPassPick { k: 0, .. })), "{:?}", top(&s));
    step(&mut s, Step::Bonus(a));
    assert!(s.players[l as usize].bonus.contains(a));
    step(&mut s, Step::Bonus(bonus_id("Wetland Scientist")));
    step(&mut s, Step::Bonus(bonus_id("Rodentologist")));
    assert!(s.players[p as usize].bonus.contains(bonus_id("Rodentologist")));
    assert!(s.players[r as usize].bonus.contains(bonus_id("Wetland Scientist")));
    assert!(matches!(top(&s), Frame::Power(PFrame::BonusDiscardN { .. })), "{:?}", top(&s));
    step(&mut s, Step::Bonus(mine));
    assert_eq!(bonus_len(&s, p), 2, "Food Web Expert and Rodentologist");
    assert_eq!((bonus_len(&s, l), bonus_len(&s, r)), (1, 1));
}

/// §PR-3.4 Magenta Petrel (white): handing a bonus card to an opponent
/// earns 2 fresh bonus cards and an egg on the petrel.
#[test]
fn bonus_give_draw2_magenta_petrel() {
    let mut s = promo(125);
    let p = s.active.0;
    let q = seat_after(&s, p);
    let mine = set_bonus(&mut s, p, &["Bird Counter"])[0];
    let nq = bonus_len(&s, q);
    play(&mut s, p, "Magenta Petrel", Habitat::Wetland);
    step(&mut s, Step::Bonus(mine));
    step(&mut s, Step::Seat(Seat(q)));
    bonus_this(&mut s, "Anatomist");
    bonus_this(&mut s, "Food Web Expert");
    assert!(s.players[q as usize].bonus.contains(mine));
    assert_eq!(bonus_len(&s, q), nq + 1);
    assert_eq!(bonus_len(&s, p), 2);
    assert_eq!(slot(&s, p, Habitat::Wetland, 0).eggs, 1);
    // Declining gives nothing.
    let mut s = promo(125);
    let p = s.active.0;
    set_bonus(&mut s, p, &["Bird Counter"]);
    play(&mut s, p, "Magenta Petrel", Habitat::Wetland);
    step(&mut s, Step::Stop);
    assert_eq!(bonus_len(&s, p), 1);
    assert_eq!(slot(&s, p, Habitat::Wetland, 0).eggs, 0);
}

/// §PR-6 New Zealand Fairy Tern (white): discard up to 3 bonus cards, 3
/// [fish] cached here per card; then draw 1 new bonus card.
#[test]
fn bonus_for_fish_new_zealand_fairy_tern() {
    let mut s = promo(126);
    let p = s.active.0;
    let mut bs = set_bonus(&mut s, p, &["Bird Counter", "Anatomist"]);
    bs.sort(); // discards go in canonical (id) order
    play(&mut s, p, "New Zealand Fairy Tern", Habitat::Wetland);
    step(&mut s, Step::Bonus(bs[0]));
    step(&mut s, Step::Bonus(bs[1]));
    step(&mut s, Step::Stop);
    let got = bonus_this(&mut s, "Food Web Expert");
    assert_eq!(cached(&s, p, Habitat::Wetland, 0, Food::Fish), 6);
    assert_eq!(s.players[p as usize].bonus.iter().collect::<Vec<_>>(), vec![got]);
    assert!(s.bonus_discard.contains(bs[0]) && s.bonus_discard.contains(bs[1]));
}

/// §PR-6 New Zealand Rock Wren (white): draw 1 new bonus card; up to twice,
/// discard 1 bonus card to draw 1.
#[test]
fn bonus_cycle_new_zealand_rock_wren() {
    let mut s = promo(127);
    let p = s.active.0;
    let old = set_bonus(&mut s, p, &["Bird Counter"])[0];
    play(&mut s, p, "New Zealand Rock Wren", Habitat::Grassland);
    let a = bonus_this(&mut s, "Anatomist");
    assert!(matches!(top_x(&s), Some(XFrame::BonusCyc { left: 2, .. })), "{:?}", top(&s));
    step(&mut s, Step::Bonus(old));
    let b = bonus_this(&mut s, "Food Web Expert");
    step(&mut s, Step::Bonus(a));
    let c = bonus_this(&mut s, "Backyard Birder");
    // Twice at most.
    assert_eq!(steps(&s), vec![Step::Stop]);
    step(&mut s, Step::Stop);
    let mut held: Vec<BonusId> = s.players[p as usize].bonus.iter().collect();
    held.sort_by_key(|b| b.0);
    let mut want = vec![b, c];
    want.sort_by_key(|b| b.0);
    assert_eq!(held, want);
}

/// §PR-6 Shore Plover (white): draw 2 new bonus cards; discard any [rodent]
/// for 2 more each; keep 1 of the drawn cards.
#[test]
fn shore_plover() {
    let mut s = promo(128);
    let p = s.active.0;
    set_bonus(&mut s, p, &["Wetland Scientist"]);
    let n = bonus_len(&s, p);
    play(&mut s, p, "Shore Plover", Habitat::Wetland);
    s.players[p as usize].food[RODENT] = 1;
    bonus_this(&mut s, "Anatomist");
    bonus_this(&mut s, "Food Web Expert");
    assert!(matches!(top(&s), Frame::Power(PFrame::DiscardEach { .. })), "{:?}", top(&s));
    step(&mut s, Step::Food(Food::Rodent));
    if steps(&s).contains(&Step::Stop) {
        step(&mut s, Step::Stop);
    }
    bonus_this(&mut s, "Backyard Birder");
    let keep = bonus_this(&mut s, "Bird Counter");
    assert_eq!(s.bonus_limbo.len(), 4);
    step(&mut s, Step::Bonus(keep));
    assert!(s.players[p as usize].bonus.contains(keep));
    assert_eq!(bonus_len(&s, p), n + 1);
    assert_eq!(food(&s, p)[RODENT], 0);
    assert!(s.bonus_limbo.is_empty());
}

/// §PR-6 South Island Saddleback (white): play another bird in your
/// [forest]; the food spent on it is cached on the Saddleback.
#[test]
fn play_plus_cache_spent_south_island_saddleback() {
    let mut s = promo(129);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Mallard", 1); // pays the egg of the second forest bird
    play(&mut s, p, "South Island Saddleback", Habitat::Forest);
    assert!(matches!(top(&s), Frame::PlayPick { .. }), "{:?}", top(&s));
    s.players[p as usize].food = [0; N_FOOD];
    let c = give(&mut s, p, "Northern Cardinal");
    afford(&mut s, p, "Northern Cardinal"); // 1 [seed], 1 [fruit]
    step(&mut s, Step::Card(c));
    pay_through(&mut s, Habitat::Forest);
    drive_until(&mut s, turn_over);
    assert_eq!(slot(&s, p, Habitat::Forest, 1).bird, card("Northern Cardinal").0);
    assert_eq!(cached(&s, p, Habitat::Forest, 0, Food::Seed), 1);
    assert_eq!(cached(&s, p, Habitat::Forest, 0, Food::Fruit), 1);
}

/// §PR-6 South Island Takahē (white): draw 2 new bonus cards; with more than
/// 1 bird in its habitat, discard 1 (an older one is allowed).
#[test]
fn takahe_south_island_takahe() {
    // Alone in its habitat: keep both.
    let mut s = promo(130);
    let p = s.active.0;
    set_bonus(&mut s, p, &["Bird Counter"]);
    play(&mut s, p, "South Island Takahē", Habitat::Grassland);
    bonus_this(&mut s, "Anatomist");
    bonus_this(&mut s, "Food Web Expert");
    drive_until(&mut s, turn_over);
    assert_eq!(bonus_len(&s, p), 3);
    // With another bird: discard 1, possibly the old one.
    let mut s = promo(130);
    let p = s.active.0;
    let old = set_bonus(&mut s, p, &["Bird Counter"])[0];
    put(&mut s, p, Habitat::Grassland, "Killdeer", 1); // pays the egg
    play(&mut s, p, "South Island Takahē", Habitat::Grassland);
    bonus_this(&mut s, "Anatomist");
    bonus_this(&mut s, "Food Web Expert");
    assert!(matches!(top(&s), Frame::Power(PFrame::BonusDiscardN { .. })), "{:?}", top(&s));
    assert!(steps(&s).contains(&Step::Bonus(old)));
    step(&mut s, Step::Bonus(old));
    assert_eq!(bonus_len(&s, p), 2);
    assert!(!s.players[p as usize].bonus.contains(old));
}

/// §PR-6 Spotted Shag (white): tuck up to 5 hand cards here.
#[test]
fn tuck_up_to_5_spotted_shag() {
    let mut s = promo(131);
    let p = s.active.0;
    set_hand(&mut s, p, &["Mallard", "Killdeer", "Barn Owl"]);
    play(&mut s, p, "Spotted Shag", Habitat::Wetland);
    step(&mut s, Step::Card(card("Killdeer")));
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Stop);
    assert_eq!(slot(&s, p, Habitat::Wetland, 0).tucked, 2);
    assert_eq!(s.players[p as usize].hand.iter().collect::<Vec<_>>(), vec![card("Barn Owl")]);
}

/// §PR-6 Variable Oystercatcher (white, offered): shuffle the discard pile,
/// draw players + 1 from it; from you each player keeps 1, you the last too.
#[test]
fn discard_draft_variable_oystercatcher() {
    let mut s = promo(132);
    let p = s.active.0;
    for n in ["Mallard", "Killdeer", "Barn Owl", "Blue Jay", "Canvasback"] {
        let c = card(n);
        detach(&mut s, c);
        s.discard.insert(c);
    }
    let before: Vec<u32> = (0..3).map(|q| hand_len(&s, q)).collect();
    play(&mut s, p, "Variable Oystercatcher", Habitat::Grassland);
    accept_white(&mut s);
    let pool = ["Mallard", "Killdeer", "Barn Owl", "Blue Jay"];
    for n in pool {
        drive_until(&mut s, |s| engine::node(s) == Node::Chance);
        force(&mut s, Outcome::Card(card(n)));
    }
    assert_eq!(s.limbo.len(), 4);
    for k in 0..3u8 {
        let who = (p + k) % 3;
        assert!(matches!(top(&s), Frame::Power(PFrame::PoolPick { .. })), "{:?}", top(&s));
        let c = s.limbo.iter().next().unwrap();
        step(&mut s, Step::Card(c));
        assert!(s.players[who as usize].hand.contains(c));
    }
    drive_until(&mut s, |s| s.limbo.is_empty());
    assert_eq!(hand_len(&s, p), before[p as usize] + 2);
    for q in [seat_after(&s, p), seat_before(&s, p)] {
        assert_eq!(hand_len(&s, q), before[q as usize] + 1);
    }
}

// ---------------------------------------------------------------------------
// promoNZ: brown
// ---------------------------------------------------------------------------

/// §PR-6 Blue Duck: reset the feeder; no [rodent] rolled: lay 1 egg here.
#[test]
fn reset_lay_if_no_rodent_blue_duck() {
    for (dice, eggs) in [([0u8, 2, 2, 1, 0, 0, 0, 0], 1u8), ([0, 2, 2, 0, 1, 0, 0, 0], 0)] {
        let (mut s, p, h) = at_offer("Blue Duck", 133);
        activate(&mut s, h);
        force(&mut s, Outcome::Dice(dice));
        assert_eq!(s.feeder, dice);
        assert_eq!(slot(&s, p, h, 0).eggs, eggs, "{dice:?}");
    }
}

/// §PR-2.3 Fernbird: [inv] in the revealed card's cost: discard it for 1 egg
/// here or keep it; otherwise it is discarded.
#[test]
fn reveal_fernbird() {
    // Discard it for an egg.
    let (mut s, p, h) = at_offer("Fernbird", 134);
    let n = hand_len(&s, p);
    activate(&mut s, h);
    draw_this(&mut s, "Killdeer");
    assert!(matches!(top_x(&s), Some(XFrame::FernAsk { .. })), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    assert_eq!(slot(&s, p, h, 0).eggs, 1);
    assert!(s.discard.contains(card("Killdeer")));
    assert_eq!(hand_len(&s, p), n);
    // Keep it.
    let (mut s, p, h) = at_offer("Fernbird", 134);
    activate(&mut s, h);
    draw_this(&mut s, "Killdeer");
    step(&mut s, Step::No);
    assert_eq!(slot(&s, p, h, 0).eggs, 0);
    assert!(s.players[p as usize].hand.contains(card("Killdeer")));
    // No [inv]: discarded.
    let (mut s, p, h) = at_offer("Fernbird", 134);
    let n = hand_len(&s, p);
    activate(&mut s, h);
    draw_this(&mut s, "Barn Owl");
    assert!(s.discard.contains(card("Barn Owl")));
    assert_eq!((hand_len(&s, p), slot(&s, p, h, 0).eggs), (n, 0));
}

/// §PR-2.2 New Zealand Dabchick: draw 3; keep 1, put 1 on top of the deck
/// (known to you), discard the third.
#[test]
fn deck_look_new_zealand_dabchick() {
    let (mut s, p, h) = at_offer("New Zealand Dabchick", 135);
    activate(&mut s, h);
    for n in ["Mallard", "Killdeer", "Barn Owl"] {
        draw_this(&mut s, n);
    }
    assert!(matches!(top_x(&s), Some(XFrame::LookKeep { stage: 1, .. })), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Killdeer")));
    assert!(matches!(top_x(&s), Some(XFrame::LookKeep { stage: 3, .. })), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Barn Owl")));
    assert!(s.players[p as usize].hand.contains(card("Killdeer")));
    assert_eq!(s.deck_top[0], card("Barn Owl").0);
    assert!(s.deck.contains(card("Barn Owl")));
    assert!(s.players[p as usize].seen.contains(card("Barn Owl")));
    assert!(s.discard.contains(card("Mallard")));
    // The next deck draw is that card.
    s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(Seat(p)) });
    assert_eq!(engine::chance_outcomes(&s), vec![(Outcome::Card(card("Barn Owl")), 1.0)]);
}

/// §PR-6 New Zealand Falcon: tuck a hand bird under 65 cm here; if you do,
/// cache 1 [rodent].
#[test]
fn tuck_small_cache_new_zealand_falcon() {
    let (mut s, p, h) = at_offer("New Zealand Falcon", 136);
    set_hand(&mut s, p, &["House Wren", "Mallard"]);
    activate(&mut s, h);
    assert!(steps(&s).contains(&Step::Card(card("House Wren"))));
    assert!(!steps(&s).contains(&Step::Card(card("Mallard"))), "89 cm");
    step(&mut s, Step::Card(card("House Wren")));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 1);
    // A flightless bird (wingspan *) satisfies any wingspan condition (pack note).
    let (mut s, p, h) = at_offer("New Zealand Falcon", 136);
    set_hand(&mut s, p, &["South Island Takahē"]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("South Island Takahē")));
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 1);
    // Only large birds in hand: not offered.
    let (mut s, p, h) = at_offer("New Zealand Falcon", 136);
    set_hand(&mut s, p, &["Mallard"]);
    assert!(!offered(&mut s, h));
}

/// §PR-2.3 New Zealand Scaup: the revealed card: [inv] in its cost:
/// discarded for 1 [inv]; otherwise tucked here.
#[test]
fn deck_sort_new_zealand_scaup() {
    let (mut s, p, h) = at_offer("New Zealand Scaup", 137);
    let inv = food(&s, p)[INV];
    activate(&mut s, h);
    draw_this(&mut s, "Killdeer");
    drive_until(&mut s, |s| engine::node(s) != Node::Chance);
    assert_eq!(food(&s, p)[INV], inv + 1);
    assert!(s.discard.contains(card("Killdeer")));
    assert_eq!(slot(&s, p, h, 0).tucked, 0);
    let (mut s, p, h) = at_offer("New Zealand Scaup", 137);
    let inv = food(&s, p)[INV];
    activate(&mut s, h);
    draw_this(&mut s, "Barn Owl");
    assert_eq!(food(&s, p)[INV], inv);
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
}

/// §PR-6 North Island Kōkako: you may reset the feeder; then gain 1 [fruit]
/// or [nectar] from it. Without Oceania there is no [nectar] (pack note).
#[test]
fn may_reset_gain_north_island_kokako() {
    let (mut s, p, h) = at_offer("North Island Kōkako", 138);
    set_feeder(&mut s, &[Face::Fish; 5]);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Yes, Step::No]);
    step(&mut s, Step::Yes);
    // fish 2, fruit 1, rodent 1, inv/seed 1
    force(&mut s, Outcome::Dice([0, 0, 2, 1, 1, 1, 0, 0]));
    let fr = food(&s, p)[FRUIT];
    assert_eq!(steps(&s), vec![Step::Die(Face::Fruit, Food::Fruit)]);
    step(&mut s, Step::Die(Face::Fruit, Food::Fruit));
    assert_eq!(food(&s, p)[FRUIT], fr + 1);
    assert_eq!(s.feeder_count(), 4);
    // With Oceania, a [nectar] die, without resetting.
    let mut s = promo_sets(3, &[Set::Oceania, Set::PromoNz], 138);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "North Island Kōkako", 0);
    set_feeder(&mut s, &[Face::Fish, Face::Fish, Face::Fish, Face::Fish, Face::NectarSeed]);
    activate(&mut s, Habitat::Forest);
    step(&mut s, Step::No);
    let nec = food(&s, p)[Food::Nectar as usize];
    assert_eq!(steps(&s), vec![Step::Die(Face::NectarSeed, Food::Nectar)]);
    step(&mut s, Step::Die(Face::NectarSeed, Food::Nectar));
    assert_eq!(food(&s, p)[Food::Nectar as usize], nec + 1);
}

/// §PR-6 Paradise Shelduck: an egg on an adjacent bird (row or column):
/// draw 1; otherwise lay 1 egg here.
#[test]
fn paradise_shelduck() {
    let (mut s, p, h) = at_offer("Paradise Shelduck", 139);
    assert_eq!(h, Habitat::Grassland);
    put(&mut s, p, Habitat::Wetland, "Mallard", 1); // below it
    let n = hand_len(&s, p);
    activate(&mut s, h);
    drive_until(&mut s, |s| hand_len(s, s.active.0) > n || turn_over(s));
    assert_eq!(hand_len(&s, p), n + 1);
    assert_eq!(slot(&s, p, h, 0).eggs, 0);
    let (mut s, p, h) = at_offer("Paradise Shelduck", 139);
    put(&mut s, p, Habitat::Wetland, "Mallard", 0);
    put(&mut s, p, Habitat::Wetland, "Canvasback", 3); // diagonal: not adjacent
    let n = hand_len(&s, p);
    activate(&mut s, h);
    assert_eq!(slot(&s, p, h, 0).eggs, 1);
    assert_eq!(hand_len(&s, p), n);
}

/// §PR-6 Red-Crowned Parakeet: tuck a hand card to gain 1 die from the feeder.
#[test]
fn tuck_feeder_red_crowned_parakeet() {
    let (mut s, p, h) = at_offer("Red-Crowned Parakeet", 140);
    set_hand(&mut s, p, &["Mallard"]);
    set_feeder(&mut s, &[Face::Rodent, Face::Fish, Face::Fish, Face::Fish, Face::Fish]);
    let r = food(&s, p)[RODENT];
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert_eq!(food(&s, p)[RODENT], r + 1);
    assert_eq!(s.feeder_count(), 4);
}

/// §PR-6 Rifleman: no [rodent] in the feeder: gain 1 [inv] from the supply.
#[test]
fn gain_if_no_rodent_rifleman() {
    let (mut s, p, h) = at_offer("Rifleman", 141);
    set_feeder(&mut s, &[Face::Fish, Face::Seed]);
    let inv = food(&s, p)[INV];
    activate(&mut s, h);
    assert_eq!(food(&s, p)[INV], inv + 1);
    assert_eq!(s.feeder_count(), 2, "from the supply");
    let (mut s, _, h) = at_offer("Rifleman", 141);
    set_feeder(&mut s, &[Face::Fish, Face::Rodent]);
    assert!(!offered(&mut s, h));
}

/// §PR-6 Stitchbird: discard 1 food to draw and discard 1 from the deck: 2
/// eggs here if its beak points left, else 1.
#[test]
fn stitchbird() {
    // Pack notes: Great Spotted Kiwi points both ways, South Island
    // Saddleback left, Tawny Owl neither way.
    for (drawn, eggs) in [
        ("Killdeer", 2u8),
        ("Mallard", 1),
        ("Great Spotted Kiwi", 2),
        ("South Island Saddleback", 2),
        ("Tawny Owl", 1),
    ] {
        let (mut s, p, h) = at_offer("Stitchbird", 142);
        s.players[p as usize].food = [0, 0, 1, 0, 0, 0];
        activate(&mut s, h);
        step(&mut s, Step::Food(Food::Fish));
        draw_this(&mut s, drawn);
        assert_eq!(slot(&s, p, h, 0).eggs, eggs, "{drawn}");
        assert_eq!(food(&s, p)[FISH], 0);
        assert!(s.discard.contains(card(drawn)));
    }
}

/// §PR-6 Tomtit: cache 1 [inv] from your supply here to lay 1 egg here.
#[test]
fn cache_inv_lay_tomtit() {
    let (mut s, p, h) = at_offer("Tomtit", 143);
    s.players[p as usize].food = [1, 0, 0, 0, 0, 0];
    activate(&mut s, h);
    if matches!(top_x(&s), Some(XFrame::CacheForPick { .. })) {
        step(&mut s, Step::Food(Food::Invertebrate));
    }
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 1);
    assert_eq!(slot(&s, p, h, 0).eggs, 1);
    assert_eq!(food(&s, p)[INV], 0);
}

// ---------------------------------------------------------------------------
// promoNZ: teal
// ---------------------------------------------------------------------------

/// §PR-2.6 Great Spotted Kiwi (teal): cache 2 [inv] here; they pay like
/// supply food while the Kiwi holds an egg.
#[test]
fn kiwi_great_spotted_kiwi() {
    let mut s = promo(144);
    put(&mut s, 0, Habitat::Forest, "Great Spotted Kiwi", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    assert_eq!(cached(&s, 0, Habitat::Forest, 0, Food::Invertebrate), 2);
    // A later turn: without an egg the cache cannot pay; with one it can.
    let mut s = promo(144);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Great Spotted Kiwi", 0);
    s.players[p as usize].mat[0][0].cached[INV] = 2;
    s.players[p as usize].food = [0; N_FOOD];
    let c = give(&mut s, p, "House Wren"); // 1 [inv]
    assert!(!steps(&s).contains(&Step::Card(c)), "no egg on the Kiwi");
    s.players[p as usize].mat[0][0].eggs = 1;
    assert!(steps(&s).contains(&Step::Card(c)));
    step(&mut s, Step::Card(c));
    pay_through(&mut s, Habitat::Grassland);
    assert_eq!(s.players[p as usize].birds_in(Habitat::Grassland), 1);
    assert_eq!(cached(&s, p, Habitat::Forest, 0, Food::Invertebrate), 1);
}

// ---------------------------------------------------------------------------
// promoNZ: yellow
// ---------------------------------------------------------------------------

/// §PR-6 Yellow-Eyed Penguin (yellow): draw 5, play 1 of them free; with
/// [fish] in its cost, 2 [fish] are cached on the Penguin; the rest are
/// discarded. The bird played keeps its WHEN PLAYED power (pack ruling).
#[test]
fn penguin_play_yellow_eyed_penguin() {
    let mut s = promo(145);
    put(&mut s, 0, Habitat::Wetland, "Yellow-Eyed Penguin", 0);
    s.players[0].food = [0; N_FOOD];
    let nb = bonus_len(&s, 0);
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Wetland, 0);
    let five = ["Atlantic Puffin", "Mallard", "Killdeer", "Barn Owl", "Blue Jay"];
    for n in five {
        draw_this(&mut s, n);
    }
    assert!(matches!(top(&s), Frame::PlayPick { .. }), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Atlantic Puffin")));
    if matches!(s.stack.top(), Some(Frame::PlayHabitat { .. })) {
        step(&mut s, Step::Habitat(Habitat::Wetland));
    }
    // Atlantic Puffin's WHEN PLAYED power: draw 2 bonus cards, keep 1.
    bonus_this(&mut s, "Anatomist");
    let keep = bonus_this(&mut s, "Food Web Expert");
    step(&mut s, Step::Bonus(keep));
    assert_eq!(slot(&s, 0, Habitat::Wetland, 1).bird, card("Atlantic Puffin").0);
    assert_eq!(cached(&s, 0, Habitat::Wetland, 0, Food::Fish), 2);
    assert_eq!(bonus_len(&s, 0), nb + 1);
    assert!(s.players[0].bonus.contains(keep));
    for n in &five[1..] {
        assert!(s.discard.contains(card(n)), "{n}");
    }
}

/// §PR-6 Yellowhead (yellow): reset the feeder twice, caching every [inv]
/// rolled each time.
#[test]
fn reset_cache_twice_yellowhead() {
    let mut s = promo(146);
    put(&mut s, 0, Habitat::Forest, "Yellowhead", 0);
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    force(&mut s, Outcome::Dice([2, 1, 1, 1, 0, 0, 0, 0]));
    drive_until(&mut s, |s| engine::node(s) == Node::Chance);
    force(&mut s, Outcome::Dice([1, 1, 1, 1, 1, 0, 0, 0]));
    drive_until(&mut s, |s| engine::node(s) != Node::Chance);
    assert_eq!(cached(&s, 0, Habitat::Forest, 0, Food::Invertebrate), 3);
}

// ---------------------------------------------------------------------------
// promoNZ: pink
// ---------------------------------------------------------------------------

/// §PR-6 Long-Tailed Cuckoo (pink): another player takes the lay-eggs
/// action: lay 1 egg on another bird in the Cuckoo's row.
#[test]
fn pink_lay_row_long_tailed_cuckoo() {
    let mut s = promo(147);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Long-Tailed Cuckoo", 0);
    put(&mut s, q, Habitat::Forest, "American Robin", 0);
    put(&mut s, q, Habitat::Grassland, "Killdeer", 0);
    put(&mut s, p, Habitat::Grassland, "Mourning Dove", 0);
    step(&mut s, EGGS);
    accept_pink(&mut s, q);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 1)]);
    step(&mut s, Step::Slot(Habitat::Forest, 1));
    assert_eq!(slot(&s, q, Habitat::Forest, 1).eggs, 1);
    assert_eq!(slot(&s, q, Habitat::Grassland, 0).eggs, 0);
}

/// §PR-4.1 Weka (pink): another player resets the feeder (here with Blue
/// Duck): at the end of their turn, cache 1 die from the feeder on the Weka.
#[test]
fn pink_reset_cache_weka() {
    let mut s = promo(148);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Grassland, "Weka", 0);
    put(&mut s, p, Habitat::Wetland, "Blue Duck", 0);
    activate(&mut s, Habitat::Wetland);
    force(&mut s, Outcome::Dice([0, 0, 0, 0, 5, 0, 0, 0]));
    accept_pink(&mut s, q);
    let rq = food(&s, q)[RODENT];
    drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::FeederGain { p: o, .. }) if o.0 == q));
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert_eq!(cached(&s, q, Habitat::Grassland, 0, Food::Rodent), 1);
    assert_eq!(food(&s, q)[RODENT], rq, "cached, not gained");
    finish_turn(&mut s);
}

//! Per-bird power tests for the promo packs (RULES-PROMOS §PR-6), part
//! promoUS (Birds of the U.S.A.) and promoCA (Birds of Canada). Every bird
//! of both packs is named here; each test runs the power through a real turn
//! (brown: the row's action; white: playing the bird; teal / yellow: the real
//! round end / game end; pink: another player's turn).

mod common;
mod promo_helpers;
use promo_helpers::*;
use wingspan::power::avail;
use wingspan::score;

// ---------------------------------------------------------------------------
// Local helpers
// ---------------------------------------------------------------------------

fn hand_len(s: &GameState, p: u8) -> u32 {
    s.players[p as usize].hand.len()
}

fn bonus_len(s: &GameState, p: u8) -> u32 {
    s.players[p as usize].bonus.len()
}

fn tucked(s: &GameState, p: u8, h: Habitat, c: usize) -> u8 {
    slot(s, p, h, c).tucked
}

fn eggs(s: &GameState, p: u8, h: Habitat, c: usize) -> u8 {
    slot(s, p, h, c).eggs
}

/// Face counts of a roll.
fn dice(faces: &[Face]) -> [u8; N_FACES] {
    let mut d = [0u8; N_FACES];
    for &f in faces {
        d[f as usize] += 1;
    }
    d
}

/// Food bit mask.
fn bits(fs: &[Food]) -> u8 {
    fs.iter().fold(0u8, |m, &f| m | 1 << f as u8)
}

/// Put exactly these birds in the tray (slots 0..).
fn set_tray(s: &mut GameState, names: &[&str]) {
    for k in 0..3 {
        if s.tray[k] != NO_BIRD {
            let c = CardId(s.tray[k]);
            s.tray[k] = NO_BIRD;
            s.deck.insert(c);
        }
    }
    for (k, n) in names.iter().enumerate() {
        let c = card(n);
        detach(s, c);
        s.tray[k] = c.0;
    }
}

/// The pending bonus draw draws `name`.
fn bonus_this(s: &mut GameState, name: &str) {
    let b = bonus_id(name);
    bonus_detach(s, b);
    s.bonus_deck.insert(b);
    force(s, Outcome::Bonus(b));
}

/// Run `f`, take the action of row `h` (no die is taken: the food action
/// stops at once), accept the brown power offered.
fn activate_with(s: &mut GameState, h: Habitat, f: impl FnOnce(&mut GameState)) {
    f(s);
    activate(s, h);
}

fn is_x(s: &GameState, pred: impl Fn(&XFrame) -> bool) -> bool {
    matches!(s.stack.top(), Some(Frame::Power(PFrame::Promo(x))) if pred(x))
}

fn at_pink(s: &GameState, q: u8) -> bool {
    matches!(top(s), Frame::Power(PFrame::OfferPink { q: x, .. }) if x.0 == q)
}

fn at_feeder_gain(s: &GameState, q: u8) -> bool {
    matches!(top(s), Frame::Power(PFrame::FeederGain { p: x, .. }) if x.0 == q)
}

// ===========================================================================
// promoUS: brown
// ===========================================================================

/// §PR-2.3 Acadian Flycatcher: a revealed draw with [invertebrate] in its
/// cost gains 1 and caches 1; any other card is just discarded.
#[test]
fn acadian_flycatcher() {
    let (mut s, p, h) = at_offer("Acadian Flycatcher", 101);
    activate(&mut s, h);
    let inv = food(&s, p)[Food::Invertebrate as usize];
    draw_this(&mut s, "Killdeer");
    assert_eq!(food(&s, p)[Food::Invertebrate as usize], inv + 1);
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 1);
    assert_eq!(wingspan::power::discard_top(&s), Some(card("Killdeer")));

    let (mut s, p, h) = at_offer("Acadian Flycatcher", 102);
    activate(&mut s, h);
    let f0 = food(&s, p);
    draw_this(&mut s, "Mourning Dove"); // [seed] only
    assert_eq!((food(&s, p), cached(&s, p, h, 0, Food::Invertebrate)), (f0, 0));
    assert!(s.discard.contains(card("Mourning Dove")));
}

/// American Wigeon: each player may tuck a hand card behind a [wetland]
/// bird; if the owner did, 1 more from the deck goes behind the Wigeon.
#[test]
fn american_wigeon() {
    let mut s = promo(103);
    let p = s.active.0;
    let q = seat_after(&s, p);
    let r = seat_after(&s, q);
    put(&mut s, p, Habitat::Wetland, "American Wigeon", 0);
    put(&mut s, q, Habitat::Wetland, "Mallard", 0);
    set_hand(&mut s, p, &["Killdeer"]);
    set_hand(&mut s, q, &["Wood Duck"]);
    activate(&mut s, Habitat::Wetland);
    // The owner first.
    assert!(is_x(&s, |x| matches!(x, XFrame::RowTuck { p: x, .. } if x.0 == p)), "{:?}", top(&s));
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    step(&mut s, Step::Card(card("Killdeer")));
    chances(&mut s); // the tuck from the deck
    assert_eq!(tucked(&s, p, Habitat::Wetland, 0), 2);
    // The next player tucks too (behind their own bird only).
    assert!(is_x(&s, |x| matches!(x, XFrame::RowTuck { p: x, .. } if x.0 == q)), "{:?}", top(&s));
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Wetland, 0), Step::Stop]);
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    step(&mut s, Step::Card(card("Wood Duck")));
    assert_eq!(tucked(&s, q, Habitat::Wetland, 0), 1);
    assert_eq!(tucked(&s, p, Habitat::Wetland, 0), 2, "only the owner's own tuck pays");
    let _ = r;
}

/// American Wigeon: if the owner declines, nothing comes from the deck.
#[test]
fn american_wigeon_owner_declines() {
    let mut s = promo(104);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "American Wigeon", 0);
    set_hand(&mut s, p, &["Killdeer"]);
    activate(&mut s, Habitat::Wetland);
    step(&mut s, Step::Stop);
    drive_until(&mut s, turn_over);
    assert_eq!(tucked(&s, p, Habitat::Wetland, 0), 0);
}

/// §PR-2.5 Black-and-White Warbler: roll any 1 die; gain the food shown or
/// the food on the opposite face.
#[test]
fn black_and_white_warbler() {
    let (mut s, p, h) = at_offer("Black-and-White Warbler", 105);
    activate_with(&mut s, h, |s| set_feeder(s, &[Face::Seed, Face::Seed, Face::Rodent]));
    // A feeder die, or one from outside the feeder.
    assert_eq!(steps(&s), vec![Step::Die(Face::Seed, Food::Seed), Step::Die(Face::Rodent, Food::Rodent), Step::Stop]);
    step(&mut s, Step::Stop);
    // It shows [invertebrate]: the opposite face shows [fish].
    force(&mut s, Outcome::Count(bits(&[Food::Invertebrate, Food::Fish])));
    assert_eq!(steps(&s), vec![Step::Food(Food::Invertebrate), Step::Food(Food::Fish)]);
    let f0 = food(&s, p);
    step(&mut s, Step::Food(Food::Fish));
    let mut want = f0;
    want[Food::Fish as usize] += 1;
    assert_eq!(food(&s, p), want, "exactly 1 food");
}

/// Brown Thrasher: may reset / refill the tray; discard a tray bird with a
/// brown power and copy it (here Mallard's draw 1).
#[test]
fn brown_thrasher() {
    let (mut s, p, h) = at_offer("Brown Thrasher", 106);
    set_tray(&mut s, &["Mallard", "Wild Turkey", "Carolina Chickadee"]);
    activate(&mut s, h);
    // The tray is full: reset it, or leave it.
    assert_eq!(steps(&s), vec![Step::Reset, Step::Stop]);
    step(&mut s, Step::Stop);
    // Only the birds with a brown power (no Wild Turkey), in tray order.
    assert_eq!(steps(&s), vec![Step::Card(card("Mallard")), Step::Card(card("Carolina Chickadee"))]);
    step(&mut s, Step::Card(card("Mallard")));
    assert!(s.discard.contains(card("Mallard")));
    assert!(!s.tray.contains(&card("Mallard").0));
    assert!(is_x(&s, |x| matches!(x, XFrame::MayCopy { .. })));
    let n = hand_len(&s, p);
    step(&mut s, Step::Yes);
    step(&mut s, Step::Deck);
    chances(&mut s);
    assert_eq!(hand_len(&s, p), n + 1, "Mallard's power: draw 1");
}

/// Cactus Wren: discard a hand card; lay 2 eggs on a bird sharing its nest
/// (star nests match any).
#[test]
fn cactus_wren() {
    let (mut s, p, h) = at_offer("Cactus Wren", 107);
    put(&mut s, p, Habitat::Forest, "Blue-Gray Gnatcatcher", 0); // bowl
    put(&mut s, p, Habitat::Wetland, "Mallard", 0); // ground
    set_hand(&mut s, p, &["Killdeer"]); // ground
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Card(card("Killdeer"))]);
    step(&mut s, Step::Card(card("Killdeer")));
    assert!(s.discard.contains(card("Killdeer")));
    // The Wren (star) and the Mallard (ground); not the bowl.
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0), Step::Slot(Habitat::Wetland, 0)]);
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    assert_eq!(eggs(&s, p, Habitat::Wetland, 0), 2);
}

/// Eastern Meadowlark: 2 eggs on itself; every other player lays 1 on a
/// [ground]-nest bird.
#[test]
fn eastern_meadowlark() {
    let mut s = promo(108);
    let p = s.active.0;
    let q = seat_after(&s, p);
    let r = seat_after(&s, q);
    put(&mut s, p, Habitat::Grassland, "Eastern Meadowlark", 0);
    put(&mut s, q, Habitat::Forest, "Blue-Gray Gnatcatcher", 0); // bowl
    put(&mut s, q, Habitat::Wetland, "Mallard", 0); // ground
    put(&mut s, r, Habitat::Forest, "Northern Cardinal", 0); // bowl only
    step(&mut s, EGGS);
    drive_until(&mut s, is_offer);
    let e0 = eggs(&s, p, Habitat::Grassland, 0);
    step(&mut s, Step::Yes);
    assert_eq!(eggs(&s, p, Habitat::Grassland, 0), e0 + 2);
    assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { p: x, .. }) if x.0 == q), "{:?}", top(&s));
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Wetland, 0)]);
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    assert_eq!(eggs(&s, q, Habitat::Wetland, 0), 1);
    drive_until(&mut s, turn_over);
    assert_eq!(eggs(&s, r, Habitat::Forest, 0), 0, "no ground nest");
}

/// Phainopepla: activate the brown power of an adjacent bird (here the
/// Mourning Dove below it lays on itself).
#[test]
fn phainopepla() {
    let (mut s, p, h) = at_offer("Phainopepla", 109);
    assert_eq!(h, Habitat::Forest);
    put(&mut s, p, Habitat::Grassland, "Mourning Dove", 0);
    put(&mut s, p, Habitat::Wetland, "Mallard", 0); // not adjacent
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0)]);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(eggs(&s, p, Habitat::Grassland, 0), 1);
}

/// Prairie Falcon: tuck a tray bird under 65 cm, or cache a [rodent] from
/// the feeder (predator). Yellow-Billed Magpie: at game end it activates
/// each brown predator; 1 [wild] on itself per success.
#[test]
fn prairie_falcon_and_yellow_billed_magpie() {
    let (mut s, p, h) = at_offer("Prairie Falcon", 110);
    set_tray(&mut s, &["Carolina Chickadee", "Wild Turkey", "Mallard"]);
    activate_with(&mut s, h, |s| set_feeder(s, &[Face::Rodent, Face::Fish, Face::Seed]));
    assert_eq!(steps(&s), vec![Step::Card(card("Carolina Chickadee")), Step::Food(Food::Rodent)]);
    step(&mut s, Step::Card(card("Carolina Chickadee")));
    assert_eq!(tucked(&s, p, h, 0), 1);

    let (mut s, p, h) = at_offer("Prairie Falcon", 111);
    set_tray(&mut s, &["Wild Turkey", "Mallard", "Trumpeter Swan"]);
    activate_with(&mut s, h, |s| set_feeder(s, &[Face::Rodent, Face::Fish, Face::Seed]));
    assert_eq!(steps(&s), vec![Step::Food(Food::Rodent)]);
    let f0 = food(&s, p);
    step(&mut s, Step::Food(Food::Rodent));
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert_eq!((cached(&s, p, h, 0, Food::Rodent), food(&s, p)), (1, f0));
}

/// Yellow-Billed Magpie (game end): activate each brown predator power; 1
/// [wild] here per success (Great Grey Owl succeeds, then fails).
#[test]
fn yellow_billed_magpie() {
    let mut s = promo(112);
    put(&mut s, 0, Habitat::Forest, "Yellow-Billed Magpie", 0);
    put(&mut s, 0, Habitat::Grassland, "Great Grey Owl", 0);
    put(&mut s, 0, Habitat::Wetland, "Trumpeter Swan", 0); // not a predator
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    assert!(is_x(&s, |x| matches!(x, XFrame::PredPick { .. })), "{:?}", top(&s));
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0), Step::Stop]);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    for name in ["Barn Owl", "Mallard", "Killdeer", "Wood Duck", "Mourning Dove"] {
        draw_this(&mut s, name);
    }
    assert_eq!(cached(&s, 0, Habitat::Grassland, 0, Food::Rodent), 2);
    assert_eq!(slot(&s, 0, Habitat::Forest, 0).cached_total(), 1, "1 per success");
    // Each predator once.
    if is_x(&s, |x| matches!(x, XFrame::PredPick { .. })) {
        assert!(!steps(&s).contains(&Step::Slot(Habitat::Grassland, 0)));
    }

    // A predator that fails: nothing here.
    let mut s = promo(113);
    put(&mut s, 0, Habitat::Forest, "Yellow-Billed Magpie", 0);
    put(&mut s, 0, Habitat::Grassland, "Great Grey Owl", 0);
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    for name in ["Mallard", "Killdeer", "Wood Duck", "Mourning Dove", "Wild Turkey"] {
        draw_this(&mut s, name);
    }
    assert_eq!(slot(&s, 0, Habitat::Forest, 0).cached_total(), 0);
}

/// Purple Finch: draw 1 from the deck, then tuck 1 hand card.
#[test]
fn purple_finch() {
    let (mut s, p, h) = at_offer("Purple Finch", 113);
    set_hand(&mut s, p, &["Killdeer"]);
    activate(&mut s, h);
    draw_this(&mut s, "Mallard");
    assert!(s.players[p as usize].hand.contains(card("Mallard")));
    assert_eq!(steps(&s), {
        let mut v = vec![Step::Card(card("Killdeer")), Step::Card(card("Mallard"))];
        v.sort_by_key(|st| if let Step::Card(c) = st { c.0 } else { 0 });
        v
    });
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!((tucked(&s, p, h, 0), hand_len(&s, p)), (1, 1));
}

/// Scarlet Tanager: may reset; gain [invertebrate] and/or [fruit] from the
/// feeder; then every other player may gain 1 of them from the supply.
#[test]
fn scarlet_tanager() {
    let (mut s, p, h) = at_offer("Scarlet Tanager", 114);
    let q = seat_after(&s, p);
    let r = seat_after(&s, q);
    activate_with(&mut s, h, |s| {
        set_feeder(s, &[Face::Invertebrate, Face::Fruit, Face::Fish, Face::Seed, Face::Rodent])
    });
    assert_eq!(steps(&s), vec![Step::Yes, Step::No]);
    step(&mut s, Step::No);
    assert_eq!(steps(&s), vec![Step::Die(Face::Invertebrate, Food::Invertebrate), Step::Die(Face::Fruit, Food::Fruit)]);
    let f0 = food(&s, p);
    step(&mut s, Step::Die(Face::Invertebrate, Food::Invertebrate));
    assert_eq!(steps(&s), vec![Step::Die(Face::Fruit, Food::Fruit), Step::Stop]);
    step(&mut s, Step::Die(Face::Fruit, Food::Fruit));
    assert_eq!(food(&s, p)[Food::Invertebrate as usize], f0[Food::Invertebrate as usize] + 1);
    assert_eq!(food(&s, p)[Food::Fruit as usize], f0[Food::Fruit as usize] + 1);
    assert_eq!(s.feeder_count(), 3);
    // The others, from the supply.
    assert!(matches!(top(&s), Frame::Power(PFrame::GainChoice { p: x, .. }) if x.0 == q), "{:?}", top(&s));
    let fq = food(&s, q)[Food::Fruit as usize];
    step(&mut s, Step::Food(Food::Fruit));
    assert_eq!(food(&s, q)[Food::Fruit as usize], fq + 1);
    assert!(matches!(top(&s), Frame::Power(PFrame::GainChoice { p: x, .. }) if x.0 == r), "{:?}", top(&s));
    let fr = food(&s, r)[Food::Invertebrate as usize];
    step(&mut s, Step::Food(Food::Invertebrate));
    assert_eq!(food(&s, r)[Food::Invertebrate as usize], fr + 1);
    assert_eq!(s.feeder_count(), 3, "the others take from the supply");
}

/// Surfbird: every player draws 1; you may trade a hand card for a tray card.
#[test]
fn surfbird() {
    let (mut s, p, h) = at_offer("Surfbird", 115);
    set_tray(&mut s, &["Mallard", "Wild Turkey", "Wood Duck"]);
    set_hand(&mut s, p, &["Killdeer"]);
    activate(&mut s, h);
    let before: Vec<u32> = (0..3).map(|q| hand_len(&s, q)).collect();
    chances(&mut s);
    for q in 0..3 {
        assert_eq!(hand_len(&s, q), before[q as usize] + 1, "seat {q}");
    }
    assert!(steps(&s).contains(&Step::Card(card("Wild Turkey"))));
    assert!(steps(&s).contains(&Step::Stop));
    step(&mut s, Step::Card(card("Wild Turkey")));
    step(&mut s, Step::Card(card("Killdeer")));
    assert!(s.players[p as usize].hand.contains(card("Wild Turkey")));
    assert_eq!(s.tray[1], card("Killdeer").0);
}

/// Western Screech-Owl: roll the feeder's dice; cache 1 [invertebrate]
/// and/or 1 [rodent] shown; then reset the feeder (predator).
#[test]
fn western_screech_owl() {
    let (mut s, p, h) = at_offer("Western Screech-Owl", 116);
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::RollDice { .. }), "{:?}", top(&s));
    force(&mut s, Outcome::Count(bits(&[Food::Invertebrate, Food::Rodent])));
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 1);
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 1);
    // Then the feeder is reset.
    assert!(matches!(top(&s), Frame::RollFeeder), "{:?}", top(&s));
    force(&mut s, Outcome::Dice(dice(&[Face::Fish; 5])));
    assert_eq!(s.feeder[Face::Fish as usize], 5);
}

/// Review D3, [DECISION] P25: the Screech-Owl's roll of the feeder's dice is
/// a reset, and the reset pinks see every food it showed, not only the
/// cacheable [inv]/[rodent].
#[test]
fn western_screech_owl_reset_shows_every_food() {
    let (mut s, p, h) = at_offer("Western Screech-Owl", 116);
    activate(&mut s, h);
    let shown = bits(&[Food::Invertebrate, Food::Seed, Food::Fish]);
    let outs = engine::chance_outcomes(&s);
    assert!(outs.iter().any(|(o, _)| *o == Outcome::Count(shown)), "the outcomes carry every shown food");
    force(&mut s, Outcome::Count(shown));
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 1);
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 0);
    assert_eq!(s.reset_foods[p as usize] & shown, shown, "{:b}", s.reset_foods[p as usize]);
}

// ===========================================================================
// promoUS: white
// ===========================================================================

/// Black Rosy Finch: 2 new bonus cards; keep 1, score the other now: 1 egg
/// here per point; the scored card is discarded.
#[test]
fn black_rosy_finch() {
    let mut s = promo(117);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 4);
    put(&mut s, p, Habitat::Wetland, "Mallard", 4);
    play(&mut s, p, "Black Rosy Finch", Habitat::Grassland);
    bonus_this(&mut s, "Breeding Manager");
    bonus_this(&mut s, "Visionary Leader");
    let (bm, vl) = (bonus_id("Breeding Manager"), bonus_id("Visionary Leader"));
    assert!(is_x(&s, |x| matches!(x, XFrame::BonusScoreKeep { .. })), "{:?}", top(&s));
    assert_eq!(steps(&s), vec![Step::Bonus(bm), Step::Bonus(vl)]);
    step(&mut s, Step::Bonus(vl));
    // Breeding Manager now: 2 birds with 4+ eggs: 2 points, 2 eggs.
    assert_eq!(eggs(&s, p, Habitat::Grassland, 0), 2);
    assert!(s.players[p as usize].bonus.contains(vl));
    assert!(s.bonus_discard.contains(bm));
}

/// Brown Creeper: play another [forest] bird; you may activate its brown power.
#[test]
fn brown_creeper() {
    let mut s = promo(118);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 2); // eggs for the second bird
    play(&mut s, p, "Brown Creeper", Habitat::Forest);
    assert!(matches!(top(&s), Frame::PlayPick { src: PlaySrc::Plus(Habitat::Forest, ..), .. }), "{:?}", top(&s));
    let c = give(&mut s, p, "Carolina Chickadee");
    afford(&mut s, p, "Carolina Chickadee");
    step(&mut s, Step::Card(c));
    pay_through(&mut s, Habitat::Forest);
    assert_eq!(slot(&s, p, Habitat::Forest, 1).bird, c.0);
    assert!(matches!(top(&s), Frame::OfferBrown { col: 1, .. }), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    assert_eq!(cached(&s, p, Habitat::Forest, 1, Food::Seed), 1, "the Chickadee's power ran");
}

/// Eastern Whip-Poor-Will: 2 new bonus cards; keep 1, or pay 2 food to keep both.
#[test]
fn eastern_whip_poor_will() {
    let mut s = promo(119);
    let p = s.active.0;
    s.players[p as usize].food = [0, 0, 2, 0, 0, 0];
    play(&mut s, p, "Eastern Whip-Poor-Will", Habitat::Forest);
    chances(&mut s);
    let b0 = bonus_len(&s, p);
    assert!(is_x(&s, |x| matches!(x, XFrame::WhipKeep { .. })), "{:?}", top(&s));
    assert_eq!(steps(&s).len(), 3, "either card, or Yes: keep both");
    assert_eq!(*steps(&s).last().unwrap(), Step::Yes);
    step(&mut s, Step::Yes);
    step(&mut s, Step::Food(Food::Fish));
    step(&mut s, Step::Food(Food::Fish));
    assert_eq!(bonus_len(&s, p), b0 + 2);
    assert_eq!(food(&s, p), [0; N_FOOD]);

    // Without 2 food: keep 1 only.
    let mut s = promo(120);
    let p = s.active.0;
    s.players[p as usize].food = [0; N_FOOD];
    play(&mut s, p, "Eastern Whip-Poor-Will", Habitat::Forest);
    chances(&mut s);
    let b0 = bonus_len(&s, p);
    let ls = steps(&s);
    assert_eq!(ls.len(), 2);
    assert!(!ls.contains(&Step::Yes));
    step(&mut s, ls[0]);
    assert_eq!(bonus_len(&s, p), b0 + 1);
    assert!(s.bonus_limbo.is_empty());
}

/// Review W1, [DECISION] O4: [nectar] paid to keep both goes to the spent
/// space of the row the Whip-Poor-Will was played in (the frame carries it;
/// here rewritten to grassland, as a play into another row would give).
#[test]
fn eastern_whip_poor_will_nectar_row() {
    let mut s = promo_sets(3, &[Set::PromoUs, Set::Oceania], 119);
    let p = s.active.0;
    s.players[p as usize].food = [0, 0, 0, 0, 0, 2];
    play(&mut s, p, "Eastern Whip-Poor-Will", Habitat::Forest);
    chances(&mut s);
    assert!(is_x(&s, |x| matches!(x, XFrame::WhipKeep { h: Habitat::Forest, .. })), "{:?}", top(&s));
    if let Some(Frame::Power(PFrame::Promo(XFrame::WhipKeep { h, .. }))) = s.stack.top_mut() {
        *h = Habitat::Grassland;
    }
    let before = s.players[p as usize].spent_nectar;
    step(&mut s, Step::Yes);
    while let Some(&st) = steps(&s).iter().find(|st| matches!(st, Step::Food(Food::Nectar))) {
        step(&mut s, st);
    }
    let after = s.players[p as usize].spent_nectar;
    assert_eq!(after[Habitat::Grassland as usize], before[Habitat::Grassland as usize] + 2);
    assert_eq!(after[Habitat::Forest as usize], before[Habitat::Forest as usize]);
}

/// §PR-3.1 Lesser Prairie-Chicken: keep 1 of 2 new bonus cards; the other
/// is revealed and every player scores it at game end.
#[test]
fn lesser_prairie_chicken() {
    let mut s = promo(121);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Wetland, "Mallard", 4);
    play(&mut s, p, "Lesser Prairie-Chicken", Habitat::Grassland);
    accept_white(&mut s); // a shared card: offered ([DECISION] P46)
    bonus_this(&mut s, "Breeding Manager");
    bonus_this(&mut s, "Visionary Leader");
    let (bm, vl) = (bonus_id("Breeding Manager"), bonus_id("Visionary Leader"));
    let q0 = score::breakdown(&s, Seat(q)).bonus;
    step(&mut s, Step::Bonus(vl));
    assert!(s.players[p as usize].bonus.contains(vl));
    assert!(s.shared_bonus.contains(bm));
    assert!(!s.players[p as usize].bonus.contains(bm));
    // The other player scores the shared card too (1 bird with 4+ eggs).
    assert_eq!(score::breakdown(&s, Seat(q)).bonus, q0 + 1);
}

/// Pyrrhuloxia: reset the feeder; gain every [seed]; tuck 1 from the deck
/// per die left in the feeder.
#[test]
fn pyrrhuloxia() {
    let mut s = promo(122);
    let p = s.active.0;
    play(&mut s, p, "Pyrrhuloxia", Habitat::Grassland);
    // The shared feeder is reset: offered ([DECISION] P46); declining does nothing.
    let mut t = s;
    step(&mut t, Step::No);
    assert!(!matches!(top(&t), Frame::RollFeeder));
    accept_white(&mut s);
    assert!(matches!(top(&s), Frame::RollFeeder), "{:?}", top(&s));
    let seed = food(&s, p)[Food::Seed as usize];
    force(&mut s, Outcome::Dice(dice(&[Face::Seed, Face::InvertebrateSeed, Face::Fish, Face::Fruit, Face::Rodent])));
    chances(&mut s);
    assert_eq!(food(&s, p)[Food::Seed as usize], seed + 2);
    assert_eq!(s.feeder_count(), 3);
    assert_eq!(tucked(&s, p, Habitat::Grassland, 0), 3);
}

/// Virginia Rail: discard any hand cards, draw as many plus 1.
#[test]
fn virginia_rail() {
    let mut s = promo(123);
    let p = s.active.0;
    set_hand(&mut s, p, &["Killdeer", "Mallard"]);
    play(&mut s, p, "Virginia Rail", Habitat::Wetland);
    assert!(is_x(&s, |x| matches!(x, XFrame::RailDiscard { .. })), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Killdeer")));
    assert!(s.discard.contains(card("Killdeer")));
    step(&mut s, Step::Stop);
    step(&mut s, Step::Deck);
    chances(&mut s);
    step(&mut s, Step::Deck);
    chances(&mut s);
    assert_eq!(hand_len(&s, p), 3, "1 kept + 2 drawn");
}

// ===========================================================================
// promoUS: teal and yellow
// ===========================================================================

/// Blue-Winged Teal (round end): reset the feeder; draw 1 per [seed] die;
/// tuck any of them.
#[test]
fn blue_winged_teal() {
    let mut s = promo(124);
    put(&mut s, 0, Habitat::Wetland, "Blue-Winged Teal", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Wetland, 0);
    force(&mut s, Outcome::Dice(dice(&[Face::Seed, Face::Seed, Face::InvertebrateSeed, Face::Fish, Face::Rodent])));
    let h0 = hand_len(&s, 0);
    for name in ["Mallard", "Killdeer", "Wood Duck"] {
        step(&mut s, Step::Deck);
        draw_this(&mut s, name);
    }
    assert_eq!(s.drawn.len(), 3, "3 dice show [seed]");
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Card(card("Wood Duck")));
    step(&mut s, Step::Stop);
    assert_eq!(tucked(&s, 0, Habitat::Wetland, 0), 2);
    assert_eq!(hand_len(&s, 0), h0 + 1);
    assert!(s.players[0].hand.contains(card("Killdeer")));
}

/// Mountain Quail (round end): reset the feeder; remove every die of a
/// chosen face; 1 egg here per die removed.
#[test]
fn mountain_quail() {
    let mut s = promo(125);
    put(&mut s, 0, Habitat::Forest, "Mountain Quail", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    force(&mut s, Outcome::Dice(dice(&[Face::Seed, Face::Seed, Face::Seed, Face::Fish, Face::Rodent])));
    assert_eq!(
        steps(&s),
        vec![Step::Die(Face::Seed, Food::Seed), Step::Die(Face::Fish, Food::Fish), Step::Die(Face::Rodent, Food::Rodent)]
    );
    step(&mut s, Step::Die(Face::Seed, Food::Seed));
    assert_eq!(eggs(&s, 0, Habitat::Forest, 0), 3);
    assert_eq!(s.feeder_count(), 2);
    assert_eq!(s.feeder[Face::Seed as usize], 0);

    // [DECISION] P29: an emptied feeder refills at once, before the egg
    // choice that follows when an egg can hurt (European, "birds with no
    // eggs" goal). Found by the determinized fuzz: the choice was offered
    // with an empty feeder.
    let mut s = promo_sets(3, &[Set::PromoUs, Set::European], 125);
    s.goals = [wingspan::data::Goal::BirdsNoEggs; 4];
    put(&mut s, 0, Habitat::Forest, "Mountain Quail", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    force(&mut s, Outcome::Dice(dice(&[Face::Seed; 5])));
    step(&mut s, Step::Die(Face::Seed, Food::Seed));
    assert!(matches!(top(&s), Frame::RollFeeder), "refill first: {:?}", top(&s));
    force(&mut s, Outcome::Dice(dice(&[Face::Fish; 5])));
    assert!(matches!(top(&s), Frame::Power(PFrame::LaySome { .. })), "{:?}", top(&s));
    assert_eq!(s.feeder_count(), 5);
    wingspan::invariants::validate(&s).unwrap();
}

/// American Cliff Swallow (game end): 1 egg on each bird in its row and
/// its column (itself included).
#[test]
fn american_cliff_swallow() {
    let mut s = promo(126);
    put(&mut s, 0, Habitat::Forest, "Blue-Gray Gnatcatcher", 0);
    put(&mut s, 0, Habitat::Forest, "Northern Cardinal", 0);
    put(&mut s, 0, Habitat::Grassland, "Wild Turkey", 0);
    put(&mut s, 0, Habitat::Grassland, "American Cliff Swallow", 0);
    put(&mut s, 0, Habitat::Grassland, "Mourning Dove", 0);
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0);
    put(&mut s, 0, Habitat::Wetland, "Wood Duck", 0);
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Grassland, 1);
    let got: Vec<u8> = [
        (Habitat::Forest, 0),
        (Habitat::Forest, 1),
        (Habitat::Grassland, 0),
        (Habitat::Grassland, 1),
        (Habitat::Grassland, 2),
        (Habitat::Wetland, 0),
        (Habitat::Wetland, 1),
    ]
    .iter()
    .map(|&(h, c)| eggs(&s, 0, h, c))
    .collect();
    assert_eq!(got, vec![0, 1, 1, 1, 1, 0, 1]);
}

// ===========================================================================
// promoUS: pink
// ===========================================================================

/// §PR-4.1 Boat-Tailed Grackle: another player caches food: cache 1 food
/// from your own supply here, then gain 1 die at the end of their turn.
#[test]
fn boat_tailed_grackle() {
    let mut s = promo(127);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, p, Habitat::Forest, "Acadian Flycatcher", 0);
    put(&mut s, q, Habitat::Grassland, "Boat-Tailed Grackle", 0);
    s.players[q as usize].food = [0, 0, 0, 1, 0, 0];
    activate(&mut s, Habitat::Forest);
    draw_this(&mut s, "Killdeer"); // the Flycatcher caches 1 [invertebrate]
    drive_until(&mut s, |s| at_pink(s, q));
    step(&mut s, Step::Yes);
    assert_eq!(steps(&s), vec![Step::Food(Food::Fruit)]);
    step(&mut s, Step::Food(Food::Fruit));
    assert_eq!(cached(&s, q, Habitat::Grassland, 0, Food::Fruit), 1);
    assert_eq!(food(&s, q), [0; N_FOOD]);
    // At the end of the turn: a die from the feeder.
    drive_until(&mut s, |s| at_feeder_gain(s, q));
    let st = steps(&s)[0];
    step(&mut s, st);
    assert_eq!(s.players[q as usize].total_food(), 1);
}

/// Boat-Tailed Grackle with an empty supply is not triggered.
#[test]
fn boat_tailed_grackle_needs_food() {
    let mut s = promo(128);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, p, Habitat::Forest, "Acadian Flycatcher", 0);
    put(&mut s, q, Habitat::Grassland, "Boat-Tailed Grackle", 0);
    s.players[q as usize].food = [0; N_FOOD];
    activate(&mut s, Habitat::Forest);
    draw_this(&mut s, "Killdeer");
    drive_until(&mut s, |s| at_pink(s, q) || turn_over(s));
    assert!(!at_pink(&s, q));
    assert_eq!(cached(&s, p, Habitat::Forest, 0, Food::Invertebrate), 1, "the cache happened");
}

/// §PR-4.1 Boat-Tailed Grackle: "for any reason" includes a core cacher
/// (Carolina Chickadee caches 1 [seed] from the supply).
#[test]

fn boat_tailed_grackle_core_cacher() {
    let mut s = promo(127);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, p, Habitat::Forest, "Carolina Chickadee", 0); // caches [seed]
    put(&mut s, q, Habitat::Grassland, "Boat-Tailed Grackle", 0);
    s.players[q as usize].food = [0, 0, 0, 1, 0, 0];
    activate(&mut s, Habitat::Forest);
    assert_eq!(cached(&s, p, Habitat::Forest, 0, Food::Seed), 1);
    drive_until(&mut s, |s| at_pink(s, q) || turn_over(s));
    assert!(at_pink(&s, q), "the Grackle is offered");
}

/// §PR-4.1 Boat-Tailed Grackle: a cache from the birdfeeder (Rock
/// Ptarmigan) is a cache too.
#[test]

fn boat_tailed_grackle_feeder_cache() {
    let mut s = promo(134);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, p, Habitat::Grassland, "Rock Ptarmigan", 0);
    put(&mut s, q, Habitat::Grassland, "Boat-Tailed Grackle", 0);
    s.players[q as usize].food = [0, 0, 0, 1, 0, 0];
    activate_with(&mut s, Habitat::Grassland, |s| set_feeder(s, &[Face::Seed, Face::Fish]));
    step(&mut s, Step::Die(Face::Seed, Food::Seed));
    assert_eq!(cached(&s, p, Habitat::Grassland, 0, Food::Seed), 1);
    drive_until(&mut s, |s| at_pink(s, q) || turn_over(s));
    assert!(at_pink(&s, q), "the Grackle is offered");
}

/// §PR-4.2 California Scrub-Jay: another player pays for a mat upgrade:
/// cache the same food here / lay the egg here / tuck that card here.
#[test]
fn california_scrub_jay() {
    // Food for an extra egg.
    let mut s = promo(129);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "California Scrub-Jay", 0);
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 0);
    s.players[p as usize].food = [0, 1, 0, 0, 0, 0];
    step(&mut s, EGGS);
    while matches!(top(&s), Frame::LayEggs { .. }) {
        step(&mut s, Step::Slot(Habitat::Grassland, 0));
    }
    assert!(matches!(top(&s), Frame::EggBonus { .. }), "{:?}", top(&s));
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    drive_until(&mut s, |s| at_pink(s, q));
    step(&mut s, Step::Yes);
    assert_eq!(cached(&s, q, Habitat::Forest, 0, Food::Seed), 1);

    // A card for an extra die: that card is tucked.
    let mut s = promo(130);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "California Scrub-Jay", 0);
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 0);
    set_hand(&mut s, p, &["Killdeer"]);
    step(&mut s, FOOD);
    let st = steps(&s)[0];
    step(&mut s, st); // a die
    chances(&mut s);
    assert!(matches!(top(&s), Frame::FoodBonus { .. }), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Killdeer")));
    let st = steps(&s)[0];
    step(&mut s, st);
    drive_until(&mut s, |s| at_pink(s, q));
    step(&mut s, Step::Yes);
    assert_eq!(tucked(&s, q, Habitat::Forest, 0), 1);
    assert!(!s.discard.contains(card("Killdeer")), "the very card");

    // An egg for an extra card: an egg here.
    let mut s = promo(131);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "California Scrub-Jay", 0);
    put(&mut s, p, Habitat::Wetland, "Mallard", 2);
    step(&mut s, DRAW);
    step(&mut s, Step::Deck);
    chances(&mut s);
    assert!(matches!(top(&s), Frame::CardBonus { .. }), "{:?}", top(&s));
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    step(&mut s, Step::Deck);
    chances(&mut s);
    drive_until(&mut s, |s| at_pink(s, q));
    step(&mut s, Step::Yes);
    assert_eq!(eggs(&s, q, Habitat::Forest, 0), 1);
    assert_eq!(eggs(&s, p, Habitat::Wetland, 0), 1);
}

/// Laughing Gull: another player resets the feeder: gain 1 die at the end
/// of their turn.
#[test]
fn laughing_gull() {
    let mut s = promo(132);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Wetland, "Laughing Gull", 0);
    set_feeder(&mut s, &[Face::Seed; 5]);
    step(&mut s, FOOD);
    assert!(steps(&s).contains(&Step::Reset));
    step(&mut s, Step::Reset);
    force(&mut s, Outcome::Dice(dice(&[Face::Invertebrate, Face::Seed, Face::Fish, Face::Fruit, Face::Rodent])));
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    drive_until(&mut s, |s| at_pink(s, q));
    step(&mut s, Step::Yes);
    let n0 = s.players[q as usize].total_food();
    drive_until(&mut s, |s| at_feeder_gain(s, q));
    let st = steps(&s)[0];
    step(&mut s, st);
    assert_eq!(s.players[q as usize].total_food(), n0 + 1);
}

/// Laughing Gull: the Western Screech-Owl's roll of the feeder's dice is a
/// reset (ruling: any reroll, however it comes about); once per turn.
#[test]
fn laughing_gull_screech_owl_reset() {
    let mut s = promo(133);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, p, Habitat::Forest, "Western Screech-Owl", 0);
    put(&mut s, q, Habitat::Wetland, "Laughing Gull", 0);
    activate(&mut s, Habitat::Forest);
    let mut offers = 0;
    let n0 = s.players[q as usize].total_food();
    drive_until(&mut s, |s| {
        at_pink(s, q) || at_feeder_gain(s, q) || matches!(s.stack.top(), Some(Frame::ChooseAction))
    });
    while at_pink(&s, q) {
        offers += 1;
        step(&mut s, Step::Yes);
        drive_until(&mut s, |s| {
            at_pink(s, q) || at_feeder_gain(s, q) || matches!(s.stack.top(), Some(Frame::ChooseAction))
        });
    }
    assert_eq!(offers, 1);
    assert!(at_feeder_gain(&s, q), "{:?}", top(&s));
    let st = steps(&s)[0];
    step(&mut s, st);
    assert_eq!(s.players[q as usize].total_food(), n0 + 1);
}

// ===========================================================================
// promoCA: brown
// ===========================================================================

/// Canada Jay: cache 1 food from your supply here and/or gain 1 food of a
/// type cached here (the same food may be cached and regained at once).
#[test]
fn canada_jay() {
    let (mut s, p, h) = at_offer("Canada Jay", 201);
    activate_with(&mut s, h, |s| s.players[p as usize].food = [0, 1, 0, 0, 0, 0]);
    assert_eq!(steps(&s), vec![Step::Food(Food::Seed), Step::Stop]);
    step(&mut s, Step::Food(Food::Seed));
    assert_eq!(cached(&s, p, h, 0, Food::Seed), 1);
    assert_eq!(food(&s, p), [0, 1, 0, 0, 0, 0], "regained from the general supply");

    // Nothing to cache: still gains a cached type.
    let (mut s, p, h) = at_offer("Canada Jay", 202);
    s.players[p as usize].mat[h as usize][0].cached[Food::Fish as usize] = 1;
    activate_with(&mut s, h, |s| s.players[p as usize].food = [0; N_FOOD]);
    assert_eq!(steps(&s), vec![Step::Stop]);
    step(&mut s, Step::Stop);
    assert_eq!(food(&s, p)[Food::Fish as usize], 1);
}

/// Canada Warbler: all players lay 1 egg, or all players draw 1 card.
#[test]
fn canada_warbler() {
    let (mut s, p, h) = at_offer("Canada Warbler", 203);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Action(2), Step::Action(3)]);
    let before: Vec<u32> = (0..3).map(|q| hand_len(&s, q)).collect();
    step(&mut s, Step::Action(3));
    chances(&mut s);
    for q in 0..3 {
        assert_eq!(hand_len(&s, q), before[q as usize] + 1, "seat {q}");
    }

    let (mut s, p2, h) = at_offer("Canada Warbler", 204);
    let q = seat_after(&s, p2);
    put(&mut s, q, Habitat::Wetland, "Mallard", 0);
    activate(&mut s, h);
    step(&mut s, Step::Action(2));
    assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { p: x, .. }) if x.0 == p2), "{:?}", top(&s));
    step(&mut s, Step::Slot(h, 0));
    assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { p: x, .. }) if x.0 == q), "{:?}", top(&s));
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    assert_eq!((eggs(&s, p2, h, 0), eggs(&s, q, Habitat::Wetland, 0)), (1, 1));
    let _ = p;
}

/// Great Grey Owl: draw and discard 5; cache 1 [rodent] per [rodent] in
/// their costs (predator).
#[test]
fn great_grey_owl() {
    let (mut s, p, h) = at_offer("Great Grey Owl", 205);
    activate(&mut s, h);
    for name in ["Great Horned Owl", "Barn Owl", "Mallard", "Red-Tailed Hawk", "Killdeer"] {
        draw_this(&mut s, name);
    }
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 7);
    for name in ["Great Horned Owl", "Barn Owl", "Mallard", "Red-Tailed Hawk", "Killdeer"] {
        assert!(s.discard.contains(card(name)), "{name}");
    }
}

/// §PR-2.2 Greater Scaup: draw 3; keep 1 or tuck 1; the other 2 go back on
/// top of the deck in a chosen order (known to the owner).
#[test]
fn greater_scaup() {
    let (mut s, p, h) = at_offer("Greater Scaup", 206);
    activate(&mut s, h);
    for name in ["Mallard", "Killdeer", "Wood Duck"] {
        draw_this(&mut s, name);
    }
    assert_eq!(steps(&s), vec![Step::Yes, Step::No]);
    step(&mut s, Step::No); // tuck
    step(&mut s, Step::Card(card("Killdeer")));
    assert_eq!(tucked(&s, p, h, 0), 1);
    assert!(is_x(&s, |x| matches!(x, XFrame::TopOrder { .. })), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Wood Duck")));
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(&s.deck_top[..2], &[card("Wood Duck").0, card("Mallard").0]);
    assert!(s.deck.contains(card("Mallard")) && s.deck.contains(card("Wood Duck")));
    assert!(s.players[p as usize].seen.contains(card("Mallard")));

    // Keep instead.
    let (mut s, p, h) = at_offer("Greater Scaup", 207);
    activate(&mut s, h);
    for name in ["Mallard", "Killdeer", "Wood Duck"] {
        draw_this(&mut s, name);
    }
    step(&mut s, Step::Yes);
    step(&mut s, Step::Card(card("Mallard")));
    assert!(s.players[p as usize].hand.contains(card("Mallard")));
    assert_eq!(tucked(&s, p, h, 0), 0);
}

/// §PR-2.2 Gyrfalcon: draw 3; tuck 1 under 100 cm (predator); the rest
/// back on top in a chosen order.
#[test]
fn gyrfalcon() {
    let (mut s, p, h) = at_offer("Gyrfalcon", 208);
    activate(&mut s, h);
    for name in ["Trumpeter Swan", "Mallard", "Killdeer"] {
        draw_this(&mut s, name);
    }
    let mut want = vec![Step::Card(card("Mallard")), Step::Card(card("Killdeer"))];
    want.sort_by_key(|st| if let Step::Card(c) = st { c.0 } else { 0 });
    assert_eq!(steps(&s), want, "not the 203 cm swan");
    step(&mut s, Step::Card(card("Killdeer")));
    assert_eq!(tucked(&s, p, h, 0), 1);
    step(&mut s, Step::Card(card("Trumpeter Swan")));
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(&s.deck_top[..2], &[card("Trumpeter Swan").0, card("Mallard").0]);

    // Nothing small: no tuck.
    let (mut s, p, h) = at_offer("Gyrfalcon", 209);
    activate(&mut s, h);
    for name in ["Trumpeter Swan", "Bald Eagle", "Great Grey Owl"] {
        draw_this(&mut s, name);
    }
    assert_eq!(steps(&s), vec![Step::Stop]);
    step(&mut s, Step::Stop);
    assert_eq!(tucked(&s, p, h, 0), 0);
    assert!(is_x(&s, |x| matches!(x, XFrame::TopOrder { .. })), "{:?}", top(&s));
}

/// Harlequin Duck: discard 1 [invertebrate] or [fish] to tuck up to 2 tray
/// cards.
#[test]
fn harlequin_duck() {
    let (mut s, p, h) = at_offer("Harlequin Duck", 210);
    set_tray(&mut s, &["Mallard", "Wild Turkey", "Wood Duck"]);
    activate_with(&mut s, h, |s| s.players[p as usize].food = [0, 1, 1, 0, 0, 0]);
    assert_eq!(steps(&s), vec![Step::Food(Food::Fish)], "[seed] cannot pay");
    step(&mut s, Step::Food(Food::Fish));
    assert_eq!(food(&s, p), [0, 1, 0, 0, 0, 0]);
    step(&mut s, Step::Card(card("Mallard")));
    assert!(steps(&s).contains(&Step::Stop));
    step(&mut s, Step::Card(card("Wood Duck")));
    let ls = steps(&s);
    if !ls.is_empty() {
        assert_eq!(ls, vec![Step::Stop]);
        step(&mut s, Step::Stop);
    }
    assert_eq!(tucked(&s, p, h, 0), 2);
}

/// §PR-2.4 / §PR-2.6 Ivory Gull: cache 1 food of the discard pile's top
/// card's cost; food cached here pays bird-power costs (Harlequin Duck) but
/// never plays a bird.
#[test]
fn ivory_gull() {
    let (mut s, p, h) = at_offer("Ivory Gull", 211);
    detach(&mut s, card("Killdeer"));
    s.discard_push(card("Killdeer"));
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Invertebrate), Step::Food(Food::Seed)]);
    step(&mut s, Step::Food(Food::Invertebrate));
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 1);
    let sup = food(&s, p)[Food::Invertebrate as usize] as u32;
    assert_eq!(avail(&s, Seat(p), Food::Invertebrate), sup + 1, "spendable on powers");

    // Pays the Harlequin Duck's cost.
    let mut s = promo(212);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Ivory Gull", 0);
    put(&mut s, p, Habitat::Wetland, "Harlequin Duck", 0);
    s.players[p as usize].mat[Habitat::Wetland as usize][0].cached[Food::Invertebrate as usize] = 1;
    s.players[p as usize].food = [0; N_FOOD];
    set_tray(&mut s, &["Mallard", "Wild Turkey", "Wood Duck"]);
    step(&mut s, DRAW);
    drive_until(&mut s, |s| matches!(top(s), Frame::OfferBrown { col: 1, .. }));
    step(&mut s, Step::Yes);
    assert_eq!(steps(&s), vec![Step::Food(Food::Invertebrate)]);
    step(&mut s, Step::Food(Food::Invertebrate));
    assert_eq!(cached(&s, p, Habitat::Wetland, 0, Food::Invertebrate), 0);
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(tucked(&s, p, Habitat::Wetland, 1), 1);

    // Never plays a bird.
    let mut s = promo(213);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Ivory Gull", 0);
    s.players[p as usize].mat[Habitat::Wetland as usize][0].cached[Food::Invertebrate as usize] = 1;
    s.players[p as usize].food = [0; N_FOOD];
    set_hand(&mut s, p, &["Blue-Gray Gnatcatcher"]);
    assert!(!steps(&s).contains(&Step::Card(card("Blue-Gray Gnatcatcher"))));
    s.players[p as usize].food[Food::Invertebrate as usize] = 1;
    assert!(steps(&s).contains(&Step::Card(card("Blue-Gray Gnatcatcher"))), "control");
}

/// King Eider: with fewer than 4 food in your supply, gain 1 die.
#[test]
fn king_eider() {
    let (mut s, p, h) = at_offer("King Eider", 214);
    s.players[p as usize].food = [1, 1, 1, 0, 0, 0];
    activate(&mut s, h);
    let st = steps(&s)[0];
    step(&mut s, st);
    assert_eq!(s.players[p as usize].total_food(), 4);

    let (mut s, p, h) = at_offer("King Eider", 215);
    s.players[p as usize].food = [1, 1, 1, 1, 0, 0];
    assert!(!offered(&mut s, h), "4 food: nothing");
}

/// Northern Pintail: tuck a hand card to draw 1; up to 2 times discard the
/// last drawn to draw again.
#[test]
fn northern_pintail() {
    let (mut s, p, h) = at_offer("Northern Pintail", 216);
    set_hand(&mut s, p, &["Killdeer"]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Killdeer")));
    assert_eq!(tucked(&s, p, h, 0), 1);
    draw_this(&mut s, "Mallard");
    assert_eq!(steps(&s), vec![Step::Yes, Step::No]);
    step(&mut s, Step::Yes);
    assert!(s.discard.contains(card("Mallard")));
    draw_this(&mut s, "Wood Duck");
    step(&mut s, Step::Yes);
    draw_this(&mut s, "Wild Turkey");
    assert_eq!(steps(&s), vec![Step::No], "only 2 redraws");
    step(&mut s, Step::No);
    assert!(s.players[p as usize].hand.contains(card("Wild Turkey")));
    assert_eq!(hand_len(&s, p), 1);
}

/// Northern Saw-Whet Owl: roll the dice outside the feeder; on a [rodent]
/// gain 1 and cache 1 (predator).
#[test]
fn northern_saw_whet_owl() {
    let (mut s, p, h) = at_offer("Northern Saw-Whet Owl", 217);
    activate_with(&mut s, h, |s| set_feeder(s, &[Face::Fish, Face::Fish, Face::Seed]));
    assert!(matches!(top(&s), Frame::RollOutside { .. }), "{:?}", top(&s));
    let r0 = food(&s, p)[Food::Rodent as usize];
    force(&mut s, Outcome::Flag(true));
    assert_eq!(food(&s, p)[Food::Rodent as usize], r0 + 1);
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 1);

    // All dice in the feeder: nothing to roll.
    let (mut s, _, h) = at_offer("Northern Saw-Whet Owl", 218);
    set_feeder(&mut s, &[Face::Fish, Face::Seed, Face::Fruit, Face::Rodent, Face::Invertebrate]);
    assert!(!offered(&mut s, h), "the food action takes no die here: none outside");
}

/// Piping Plover: roll any 1 die up to 3 times; on an [invertebrate] cache
/// 1 (predator).
#[test]
fn piping_plover() {
    let (mut s, p, h) = at_offer("Piping Plover", 219);
    activate_with(&mut s, h, |s| set_feeder(s, &[Face::Fish, Face::Seed]));
    assert_eq!(steps(&s), vec![Step::Die(Face::Seed, Food::Seed), Step::Die(Face::Fish, Food::Fish), Step::Stop]);
    step(&mut s, Step::Stop);
    force(&mut s, Outcome::Count(bits(&[Food::Invertebrate])));
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 1);

    let (mut s, p, h) = at_offer("Piping Plover", 220);
    activate_with(&mut s, h, |s| set_feeder(s, &[Face::Fish, Face::Seed]));
    step(&mut s, Step::Stop);
    force(&mut s, Outcome::Count(0));
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 0);
}

/// §PR-2.6 Rock Ptarmigan: cache 1 [seed] or [fruit] from the feeder; food
/// cached here pays for birds as any food.
#[test]
fn rock_ptarmigan() {
    let (mut s, p, h) = at_offer("Rock Ptarmigan", 221);
    activate_with(&mut s, h, |s| set_feeder(s, &[Face::Seed, Face::Fruit, Face::Fish]));
    assert_eq!(steps(&s), vec![Step::Die(Face::Seed, Food::Seed), Step::Die(Face::Fruit, Food::Fruit)]);
    let f0 = food(&s, p);
    step(&mut s, Step::Die(Face::Fruit, Food::Fruit));
    assert_eq!((cached(&s, p, h, 0, Food::Fruit), food(&s, p)), (1, f0));

    // The cached [fruit] pays a [invertebrate] cost.
    let mut s = promo(222);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Rock Ptarmigan", 0);
    s.players[p as usize].mat[Habitat::Grassland as usize][0].cached[Food::Fruit as usize] = 1;
    s.players[p as usize].food = [0; N_FOOD];
    let c = set_hand(&mut s, p, &["Blue-Gray Gnatcatcher"])[0];
    assert!(steps(&s).contains(&Step::Card(c)));
    step(&mut s, Step::Card(c));
    pay_through(&mut s, Habitat::Forest);
    assert_eq!(slot(&s, p, Habitat::Forest, 0).bird, c.0);
    assert_eq!(cached(&s, p, Habitat::Grassland, 0, Food::Fruit), 0);
}

// ===========================================================================
// promoCA: white
// ===========================================================================

/// Black-Capped Chickadee: play a bird from the tray, paying its costs.
#[test]
fn black_capped_chickadee() {
    let mut s = promo(223);
    let p = s.active.0;
    set_tray(&mut s, &["Mallard", "Wild Turkey", "Wood Duck"]);
    play(&mut s, p, "Black-Capped Chickadee", Habitat::Forest);
    assert!(matches!(top(&s), Frame::PlayPick { src: PlaySrc::Tray, .. }), "{:?}", top(&s));
    afford(&mut s, p, "Mallard");
    step(&mut s, Step::Card(card("Mallard")));
    pay_through(&mut s, Habitat::Wetland);
    assert_eq!(slot(&s, p, Habitat::Wetland, 0).bird, card("Mallard").0);
    assert!(!s.tray.contains(&card("Mallard").0));
}

/// Blackpoll Warbler: play another bird in its habitat; if you do, draw 1
/// new bonus card.
#[test]
fn blackpoll_warbler() {
    let mut s = promo(224);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 2);
    play(&mut s, p, "Blackpoll Warbler", Habitat::Forest);
    assert!(matches!(top(&s), Frame::PlayPick { src: PlaySrc::Plus(Habitat::Forest, ..), .. }), "{:?}", top(&s));
    let b0 = bonus_len(&s, p);
    let c = give(&mut s, p, "Blue-Gray Gnatcatcher");
    afford(&mut s, p, "Blue-Gray Gnatcatcher");
    step(&mut s, Step::Card(c));
    pay_through(&mut s, Habitat::Forest);
    chances(&mut s);
    assert_eq!(slot(&s, p, Habitat::Forest, 1).bird, c.0);
    assert_eq!(bonus_len(&s, p), b0 + 1);

    // No play: no bonus card.
    let mut s = promo(225);
    let p = s.active.0;
    play(&mut s, p, "Blackpoll Warbler", Habitat::Forest);
    let b0 = bonus_len(&s, p);
    assert!(steps(&s).contains(&Step::Stop));
    step(&mut s, Step::Stop);
    drive_until(&mut s, turn_over);
    assert_eq!(bonus_len(&s, p), b0);
}

/// Evening Grosbeak: all players draw 1 new bonus card; you 1 more.
#[test]
fn evening_grosbeak() {
    let mut s = promo(226);
    let p = s.active.0;
    let before: Vec<u32> = (0..3).map(|q| bonus_len(&s, q)).collect();
    play(&mut s, p, "Evening Grosbeak", Habitat::Forest);
    accept_white(&mut s);
    chances(&mut s);
    for q in 0..3u8 {
        let want = before[q as usize] + if q == p { 2 } else { 1 };
        assert_eq!(bonus_len(&s, q), want, "seat {q}");
    }
}

/// Qupanuaq: tuck up to 5 hand cards; draw that many new bonus cards, keep 1.
#[test]
fn qupanuaq() {
    let mut s = promo(227);
    let p = s.active.0;
    let hand = set_hand(&mut s, p, &["Killdeer", "Mallard", "Wood Duck"]);
    play(&mut s, p, "Qupanuaq", Habitat::Forest);
    let b0 = bonus_len(&s, p);
    let mut sorted = hand.clone();
    sorted.sort_by_key(|c| c.0);
    step(&mut s, Step::Card(sorted[0]));
    step(&mut s, Step::Card(sorted[1]));
    step(&mut s, Step::Stop);
    assert_eq!(tucked(&s, p, Habitat::Forest, 0), 2);
    chances(&mut s);
    assert_eq!(s.bonus_limbo.len(), 2);
    let st = steps(&s)[0];
    step(&mut s, st);
    assert_eq!(bonus_len(&s, p), b0 + 1);
    assert!(s.bonus_limbo.is_empty());
    assert_eq!(hand_len(&s, p), 1);
}

/// Rufous Hummingbird: draw as many new bonus cards as players; from you,
/// each player keeps 1.
#[test]
fn rufous_hummingbird() {
    let mut s = promo(228);
    let p = s.active.0;
    let before: Vec<u32> = (0..3).map(|q| bonus_len(&s, q)).collect();
    play(&mut s, p, "Rufous Hummingbird", Habitat::Forest);
    accept_white(&mut s);
    chances(&mut s);
    assert_eq!(s.bonus_limbo.len(), 3);
    for q in s.seats_from(Seat(p)).collect::<Vec<_>>() {
        assert_eq!(engine::node(&s), Node::Decision(q), "from you, in turn order");
        let st = steps(&s)[0];
        step(&mut s, st);
    }
    for q in 0..3u8 {
        assert_eq!(bonus_len(&s, q), before[q as usize] + 1, "seat {q}");
    }
}

/// Rusty Blackbird: discard any bonus cards, draw as many plus 1.
#[test]
fn rusty_blackbird() {
    let mut s = promo(229);
    let p = s.active.0;
    play(&mut s, p, "Rusty Blackbird", Habitat::Forest);
    let b0 = bonus_len(&s, p);
    assert!(b0 >= 1);
    let b = s.players[p as usize].bonus.iter().next().unwrap();
    step(&mut s, Step::Bonus(b));
    assert!(s.bonus_discard.contains(b));
    step(&mut s, Step::Stop);
    chances(&mut s);
    assert_eq!(bonus_len(&s, p), b0 + 1);
}

// ===========================================================================
// promoCA: teal and yellow
// ===========================================================================

/// Greater Snow Goose (round end): move up to 4 eggs between your birds.
#[test]
fn greater_snow_goose() {
    let mut s = promo(230);
    put(&mut s, 0, Habitat::Grassland, "Greater Snow Goose", 0);
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 3);
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Grassland, 0);
    for _ in 0..3 {
        step(&mut s, Step::Slot(Habitat::Forest, 0));
        step(&mut s, Step::Slot(Habitat::Wetland, 0));
    }
    assert_eq!(steps(&s), vec![Step::Stop], "nothing left to move");
    step(&mut s, Step::Stop);
    assert_eq!((eggs(&s, 0, Habitat::Forest, 0), eggs(&s, 0, Habitat::Wetland, 0)), (0, 3));
}

/// §PR-2.6 Pine Grosbeak (round end): fewer than 2 [seed] here: cache 2;
/// the [seed] here is spendable at any time.
#[test]
fn pine_grosbeak() {
    let mut s = promo(231);
    put(&mut s, 0, Habitat::Forest, "Pine Grosbeak", 0);
    s.players[0].food = [0; N_FOOD];
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    assert_eq!(cached(&s, 0, Habitat::Forest, 0, Food::Seed), 2);
    assert_eq!(avail(&s, Seat(0), Food::Seed), 2);
    assert_eq!(wingspan::power::eff_food(&s, Seat(0))[Food::Seed as usize], 2);

    // 1 already there (fewer than 2): 2 more.
    let mut s = promo(239);
    put(&mut s, 0, Habitat::Forest, "Pine Grosbeak", 0);
    s.players[0].mat[0][0].cached[Food::Seed as usize] = 1;
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    assert_eq!(cached(&s, 0, Habitat::Forest, 0, Food::Seed), 3);
}

/// Tufted Puffin (round end): roll the dice outside the feeder 3 times;
/// cache every [fish] rolled (predator).
#[test]
fn tufted_puffin() {
    let mut s = promo(232);
    put(&mut s, 0, Habitat::Wetland, "Tufted Puffin", 0);
    round_end(&mut s, 0);
    set_feeder(&mut s, &[Face::Seed, Face::Seed, Face::Rodent]);
    teal_slot(&mut s, 0, Habitat::Wetland, 0);
    assert!(matches!(top(&s), Frame::RollDice { n: 2, .. }), "{:?}", top(&s));
    force(&mut s, Outcome::Count(4));
    assert_eq!(cached(&s, 0, Habitat::Wetland, 0, Food::Fish), 4);
}

/// Dovekie (game end): choose a player; draw 1 per game-end bird of
/// theirs; play 1 for free, discard the rest ([DECISION] P9: the player
/// with the most).
#[test]
fn dovekie() {
    let mut s = promo(233);
    put(&mut s, 0, Habitat::Wetland, "Dovekie", 0);
    put(&mut s, 1, Habitat::Forest, "Varied Thrush", 0);
    put(&mut s, 1, Habitat::Forest, "American Cliff Swallow", 0);
    s.players[0].food = [0; N_FOOD];
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Wetland, 0);
    draw_this(&mut s, "Mallard");
    draw_this(&mut s, "Wild Turkey");
    assert_eq!(s.drawn.len(), 2, "2 game-end birds");
    step(&mut s, Step::Card(card("Mallard")));
    pay_through(&mut s, Habitat::Wetland);
    chances(&mut s);
    assert_eq!(slot(&s, 0, Habitat::Wetland, 1).bird, card("Mallard").0, "free: no food, no egg");
    assert!(s.discard.contains(card("Wild Turkey")));
    assert!(s.drawn.is_empty());

    // A bird played this way still gets its WHEN PLAYED power (ruling):
    // Pyrrhuloxia resets the feeder.
    let mut s = promo(240);
    put(&mut s, 0, Habitat::Wetland, "Dovekie", 0);
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Wetland, 0);
    draw_this(&mut s, "Pyrrhuloxia");
    step(&mut s, Step::Card(card("Pyrrhuloxia")));
    pay_through(&mut s, Habitat::Grassland);
    assert_eq!(slot(&s, 0, Habitat::Grassland, 0).bird, card("Pyrrhuloxia").0);
    accept_white(&mut s); // the reset is offered ([DECISION] P46)
    assert!(matches!(top(&s), Frame::RollFeeder), "{:?}", top(&s));
    let seed = food(&s, 0)[Food::Seed as usize];
    force(&mut s, Outcome::Dice(dice(&[Face::Seed, Face::Seed, Face::Fish, Face::Fish, Face::Fish])));
    assert_eq!(food(&s, 0)[Food::Seed as usize], seed + 2);
}

/// Varied Thrush (game end): per [forest] bird with [invertebrate] or
/// [fruit] in its cost (itself included), cache 1 here ([DECISION] P7: as
/// [invertebrate]).
#[test]
fn varied_thrush() {
    let mut s = promo(234);
    put(&mut s, 0, Habitat::Forest, "Varied Thrush", 0);
    put(&mut s, 0, Habitat::Forest, "Blue-Gray Gnatcatcher", 0); // [inv]
    put(&mut s, 0, Habitat::Forest, "Northern Cardinal", 0); // [fruit]
    put(&mut s, 0, Habitat::Forest, "Mourning Dove", 0); // [seed] only
    put(&mut s, 0, Habitat::Grassland, "Spotted Towhee", 0); // not forest
    game_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    assert_eq!(slot(&s, 0, Habitat::Forest, 0).cached_total(), 3);
}

// ===========================================================================
// promoCA: pink
// ===========================================================================

/// §PR-4.1 Ovenbird: another player plays a star-nest bird: lay 1 egg on a
/// star-nest bird.
#[test]
fn ovenbird() {
    let mut s = promo(235);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Ovenbird", 0); // star
    put(&mut s, q, Habitat::Wetland, "Mallard", 0); // ground
    play(&mut s, p, "Acadian Flycatcher", Habitat::Forest); // star
    drive_until(&mut s, |s| at_pink(s, q));
    step(&mut s, Step::Yes);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 0)]);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!(eggs(&s, q, Habitat::Forest, 0), 1);

    // A bowl nest: no trigger.
    let mut s = promo(236);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Ovenbird", 0);
    play(&mut s, p, "Blue-Gray Gnatcatcher", Habitat::Forest);
    drive_until(&mut s, |s| at_pink(s, q) || turn_over(s));
    assert!(!at_pink(&s, q));
}

/// Sharp-Tailed Grouse: another player plays a bird in their [grassland]:
/// lay 1 egg here.
#[test]
fn sharp_tailed_grouse() {
    let mut s = promo(237);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Sharp-Tailed Grouse", 0);
    play(&mut s, p, "Wild Turkey", Habitat::Grassland);
    drive_until(&mut s, turn_over);
    assert_eq!(eggs(&s, q, Habitat::Forest, 0), 1);

    let mut s = promo(238);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Sharp-Tailed Grouse", 0);
    play(&mut s, p, "Wild Turkey", Habitat::Forest);
    drive_until(&mut s, turn_over);
    assert_eq!(eggs(&s, q, Habitat::Forest, 0), 0, "not a [grassland] play");
}



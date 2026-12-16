//! Per-bird power tests for the Oceania expansion (RULES-OCEANIA §OC-7).
//! Every Oceania bird is named in some test here, and each family test runs
//! the power through a real turn (or the real game end, for yellow powers).
//! tools/status.py counts the names for the "power test" bar.

mod common;
use common::*;
use rand::rngs::SmallRng;
use rand::SeedableRng;
use wingspan::data::{bird, Set, BIRDS};
use wingspan::engine::{self, Node};
use wingspan::frame::{DrawDest, Frame, Outcome, PlaySrc, Step};
use wingspan::ids::*;
use wingspan::power::{self, PFrame};
use wingspan::state::*;

fn oc(seed: u64) -> GameState {
    to_first_turn_oc(3, seed)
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
    for _ in 0..400 {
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

/// Resolve chance events only, until a decision.
fn chances(s: &mut GameState) {
    let mut r = rng();
    while engine::node(s) == Node::Chance {
        let o = engine::sample_chance(s, &mut r);
        engine::apply_chance(s, o);
    }
}

fn is_offer(s: &GameState) -> bool {
    matches!(top(s), Frame::OfferBrown { .. })
}

fn turn_over(s: &GameState) -> bool {
    matches!(top(s), Frame::ChooseAction | Frame::EndTurn | Frame::DrawDeck { dest: DrawDest::Tray(_) })
}

/// An Oceania game where the active player has `name` alone in its home habitat.
fn at_offer(name: &str, seed: u64) -> (GameState, u8, Habitat) {
    let mut s = oc(seed);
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

fn nectar(s: &GameState, p: u8) -> u8 {
    s.players[p as usize].food[Food::Nectar as usize]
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

/// Jump to the end of round 4 (the game end) with `first` as round 4's first
/// player; returns at the first decision (a game-end pick).
fn game_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.round = 3;
    s.first = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
    chances(s);
}

fn yellow_pick(s: &GameState) -> Option<Seat> {
    match top(s) {
        Frame::YellowPick { p, .. } => Some(p),
        _ => None,
    }
}

fn is_white_test_pending(s: &GameState) -> bool {
    !matches!(top(s), Frame::PlaceBird { .. })
}

// ---------------------------------------------------------------------------
// §OC-7.1 food
// ---------------------------------------------------------------------------

/// §OC-7.1 all players gain; the owner gains an extra food.
#[test]
fn all_players_gain() {
    let cases: [(&str, Food, Option<Food>); 3] = [
        ("Silvereye", Food::Nectar, None),
        ("Eastern Rosella", Food::Nectar, Some(Food::Seed)),
        ("Many-Colored Fruit-Dove", Food::Fruit, Some(Food::Fruit)),
    ];
    for (name, all, extra) in cases {
        let (mut s, p, h) = at_offer(name, 1);
        let before: Vec<_> = (0..3).map(|q| food(&s, q)).collect();
        activate(&mut s, h);
        drive_until(&mut s, turn_over);
        for q in 0..3u8 {
            let mut want = before[q as usize];
            want[all as usize] += 1;
            if q == p {
                if let Some(e) = extra {
                    want[e as usize] += 1;
                }
            }
            // The acting player also gained dice from the action: compare only these foods.
            assert!(food(&s, q)[all as usize] >= want[all as usize], "{name} seat {q}");
            if q != p {
                assert_eq!(food(&s, q), want, "{name}: seat {q}");
            }
        }
    }
}

/// §OC-7.1 "Choose 1 other player. You both gain 1 [food]."
#[test]
fn choose_other_both_gain() {
    let cases = [
        ("Count Raggi's Bird-of-Paradise", Food::Fruit),
        ("Eastern Whipbird", Food::Seed),
        ("Lewin's Honeyeater", Food::Nectar),
        ("Regent Bowerbird", Food::Invertebrate),
    ];
    for (name, f) in cases {
        let (mut s, p, h) = at_offer(name, 2);
        let q = seat_before(&s, p);
        activate(&mut s, h);
        assert!(matches!(top(&s), Frame::Power(PFrame::ChooseOther { .. })), "{name}");
        assert_eq!(steps(&s).len(), 2, "{name}: two other players");
        let (mine, theirs) = (food(&s, p)[f as usize], food(&s, q)[f as usize]);
        step(&mut s, Step::Seat(Seat(q)));
        assert_eq!(food(&s, p)[f as usize], mine + 1, "{name}");
        assert_eq!(food(&s, q)[f as usize], theirs + 1, "{name}");
    }
}

/// §OC-7.1 discard one food to gain another; Mistletoebird may gain or trade;
/// Korimako discards any number of [rodent].
#[test]
fn discard_to_gain() {
    // Rufous-Banded Honeyeater: needs an [invertebrate].
    let (mut s, p, h) = at_offer("Rufous-Banded Honeyeater", 3);
    s.players[p as usize].food = [0; N_FOOD];
    assert!(!offered(&mut s, h), "nothing to discard");
    let (mut s, p, h) = at_offer("Rufous-Banded Honeyeater", 3);
    s.players[p as usize].food = [1, 0, 0, 0, 0, 0];
    activate(&mut s, h);
    assert_eq!(food(&s, p)[Food::Invertebrate as usize], 0);
    assert_eq!(nectar(&s, p), 1);

    // Mistletoebird: gain 1 fruit, or trade 1 fruit for 1 nectar.
    let (mut s, p, h) = at_offer("Mistletoebird", 3);
    s.players[p as usize].food = [0, 0, 0, 1, 0, 0];
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Fruit), Step::Food(Food::Nectar)]);
    step(&mut s, Step::Food(Food::Nectar));
    assert_eq!((food(&s, p)[Food::Fruit as usize], nectar(&s, p)), (0, 1));
    let (mut s, p, h) = at_offer("Mistletoebird", 3);
    s.players[p as usize].food = [0; N_FOOD];
    activate(&mut s, h);
    assert_eq!(food(&s, p)[Food::Fruit as usize], 1, "no fruit to trade: gain one");

    // Korimako: 3 rodents, discard 2.
    let (mut s, p, h) = at_offer("Korimako", 3);
    s.players[p as usize].food = [0, 0, 0, 0, 3, 0];
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Rodent)], "the offer was the decline");
    step(&mut s, Step::Food(Food::Rodent));
    step(&mut s, Step::Food(Food::Rodent));
    step(&mut s, Step::Stop);
    assert_eq!((food(&s, p)[Food::Rodent as usize], nectar(&s, p)), (1, 2));
}

/// §OC-7.1 New Holland Honeyeater: a [nectar] die from the feeder, if any.
#[test]
fn new_holland_honeyeater() {
    let (mut s, p, h) = at_offer("New Holland Honeyeater", 4);
    set_feeder(&mut s, &[Face::Fish, Face::Rodent]);
    s.players[p as usize].food = [0; N_FOOD];
    // Lay eggs (grassland): no nectar face, so it is not offered... unless
    // the main action changes the feeder (it does not).
    assert!(!offered(&mut s, h));
    let (mut s, p, h) = at_offer("New Holland Honeyeater", 4);
    set_feeder(&mut s, &[Face::NectarSeed, Face::NectarFruit, Face::Fish]);
    activate(&mut s, h);
    let ls = steps(&s);
    assert_eq!(ls, vec![Step::Die(Face::NectarFruit, Food::Nectar), Step::Die(Face::NectarSeed, Food::Nectar)]);
    let n0 = nectar(&s, p);
    step(&mut s, Step::Die(Face::NectarSeed, Food::Nectar));
    assert_eq!(nectar(&s, p), n0 + 1);
    assert_eq!(s.feeder[Face::NectarSeed as usize], 0);
}

/// §OC-1.7 / §OC-7.1 neighbour conditions: left is the next seat clockwise.
#[test]
fn neighbour_conditions() {
    let cases: [(&str, Option<bool>, Food); 6] = [
        ("Kererū", Some(true), Food::Nectar),
        ("Pesquet's Parrot", Some(false), Food::Nectar),
        ("Red-Capped Robin", Some(true), Food::Invertebrate),
        ("Red-Necked Avocet", None, Food::Invertebrate),
        ("South Island Robin", Some(false), Food::Invertebrate),
        ("Australian Zebra Finch", Some(false), Food::Seed),
    ];
    for (name, left, f) in cases {
        for has in [false, true] {
            let (mut s, p, h) = at_offer(name, 5);
            for q in 0..3 {
                s.players[q].food = [0; N_FOOD];
            }
            let target = match left {
                Some(true) => seat_after(&s, p),
                Some(false) => seat_before(&s, p),
                None => seat_before(&s, p), // either neighbour
            };
            if has {
                s.players[target as usize].food[f as usize] = 1;
            } else {
                // The other neighbour having it does not count.
                if left.is_some() {
                    let other = if left == Some(true) { seat_before(&s, p) } else { seat_after(&s, p) };
                    s.players[other as usize].food[f as usize] = 1;
                }
            }
            set_feeder(&mut s, &[Face::Fish, Face::Fish, Face::Fish, Face::Fish, Face::Fish]);
            let ok = offered(&mut s, h);
            assert_eq!(ok, has, "{name} has={has}");
            if !ok {
                continue;
            }
            let before = slot(&s, p, h, 0);
            let fp = food(&s, p);
            step(&mut s, Step::Yes);
            chances(&mut s);
            let after = slot(&s, p, h, 0);
            match name {
                "South Island Robin" => assert_eq!(after.cached[f as usize], before.cached[f as usize] + 1, "{name}"),
                "Australian Zebra Finch" => assert_eq!(after.tucked, before.tucked + 1, "{name}"),
                _ => assert_eq!(food(&s, p)[f as usize], fp[f as usize] + 1, "{name}"),
            }
            // From the general supply: the neighbour keeps theirs.
            assert_eq!(s.players[target as usize].food[f as usize], 1, "{name}");
        }
    }
}

/// §OC-7.1 Emu: gain all [seed] (nectar/seed and invertebrate/seed dice
/// count), keep half rounded up, give the rest to the others.
#[test]
fn emu_shares_seed() {
    let (mut s, p, h) = at_offer("Emu", 6);
    s.players[p as usize].food = [0; N_FOOD];
    let q = seat_after(&s, p);
    let r = seat_after(&s, q);
    let fq = food(&s, q)[1];
    let fr = food(&s, r)[1];
    // A uniform feeder: the gain asks whether to reset first.
    set_feeder(&mut s, &[Face::Fish, Face::Fish]);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Reset, Step::Yes]);
    step(&mut s, Step::Reset);
    let seed0 = food(&s, p)[1];
    engine::apply_chance(&mut s, Outcome::Dice([0, 0, 1, 0, 1, 1, 0, 2]));
    // 3 seed: keep 2, give 1.
    assert_eq!(food(&s, p)[1], seed0 + 3);
    assert!(matches!(top(&s), Frame::Power(PFrame::ShareGive { left: 1, .. })));
    step(&mut s, Step::Seat(Seat(r)));
    assert_eq!(food(&s, p)[1], seed0 + 2);
    assert_eq!((food(&s, q)[1], food(&s, r)[1]), (fq, fr + 1));
    assert_eq!(s.feeder_count(), 2);
}

/// §OC-7.1 Emu without a uniform feeder takes the seed at once.
#[test]
fn emu_no_reset() {
    let (mut s, p, h) = at_offer("Emu", 6);
    set_feeder(&mut s, &[Face::Seed, Face::Fish]);
    let s0 = food(&s, p)[1];
    activate(&mut s, h);
    drive_until(&mut s, turn_over);
    assert!(food(&s, p)[1] >= s0 + 1);
}

/// §OC-7.1 Rainbow Lorikeet: the [nectar] goes to the forest spent space;
/// then 2 dice.
#[test]
fn rainbow_lorikeet() {
    let (mut s, p, h) = at_offer("Rainbow Lorikeet", 7);
    s.players[p as usize].food = [0; N_FOOD];
    assert!(!offered(&mut s, h));
    let (mut s, p, h) = at_offer("Rainbow Lorikeet", 7);
    s.players[p as usize].food = [0, 0, 0, 0, 0, 1];
    activate(&mut s, h);
    assert_eq!(s.players[p as usize].spent_nectar, [1, 0, 0]);
    assert_eq!(nectar(&s, p), 0);
    let mut taken = 0;
    while matches!(top(&s), Frame::Power(PFrame::FeederGain { .. })) {
        let st = steps(&s).into_iter().find(|st| matches!(st, Step::Die(..))).unwrap();
        step(&mut s, st);
        chances(&mut s);
        taken += 1;
    }
    assert_eq!(taken, 2);
}

/// §OC-7.1 Red Wattlebird (white): 1 [nectar] per forest bird under 49 cm
/// (star wingspans count).
#[test]
fn red_wattlebird() {
    let mut s = oc(8);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Grey Warbler", 0); // 16 cm
    put(&mut s, p, Habitat::Forest, "Southern Cassowary", 0); // star
    put(&mut s, p, Habitat::Forest, "Superb Lyrebird", 0); // 73 cm
    s.players[p as usize].food = [0; N_FOOD];
    s.players[p as usize].mat[0][0].eggs = 2;
    play(&mut s, p, "Red Wattlebird", Habitat::Forest); // 49 cm: not under 49
    assert_eq!(nectar(&s, p), 2);
}

/// §OC-7.1 Masked Lapwing (white): reset, then 1 of each food type shown; a
/// dual die gives both its types; at most 1 per type.
#[test]
fn masked_lapwing() {
    let mut s = oc(9);
    let p = s.active.0;
    s.players[p as usize].food = [0; N_FOOD];
    let c = give(&mut s, p, "Masked Lapwing");
    afford(&mut s, p, "Masked Lapwing");
    step(&mut s, Step::Card(c));
    pay_through(&mut s, Habitat::Grassland);
    // Rerolling the shared feeder affects others: offered (Q11, [DECISION] O28).
    assert!(matches!(top(&s), Frame::Power(PFrame::OfferWhite { .. })));
    let mut no = s;
    step(&mut no, Step::No);
    assert!(!matches!(top(&no), Frame::RollFeeder | Frame::Power(PFrame::LapwingPick { .. })));
    step(&mut s, Step::Yes);
    assert!(matches!(top(&s), Frame::RollFeeder));
    engine::apply_chance(&mut s, Outcome::Dice([1, 0, 0, 0, 0, 1, 1, 2]));
    // Faces: inv, inv/seed, nectar/fruit, 2 nectar/seed.
    assert!(matches!(top(&s), Frame::Power(PFrame::LapwingPick { .. })));
    step(&mut s, Step::Die(Face::NectarSeed, Food::Nectar));
    step(&mut s, Step::Die(Face::InvertebrateSeed, Food::Invertebrate));
    // Only fruit is new now: the nectar/fruit die.
    assert_eq!(steps(&s), vec![Step::Die(Face::NectarFruit, Food::Nectar), Step::Stop]);
    step(&mut s, Step::Die(Face::NectarFruit, Food::Nectar));
    assert_eq!(food(&s, p), [1, 1, 0, 1, 0, 1]);
    assert_eq!(s.feeder_count(), 2, "dice are removed as food is gained");
    assert!(!steps(&s).contains(&Step::Reset), "no reroll during the power");
}

/// §OC-7.1 Lesser Frigatebird: every player, in turn order from the active
/// player, may discard 1 egg from a wetland bird for 1 [wild].
#[test]
fn lesser_frigatebird() {
    let (mut s, p, h) = at_offer("Lesser Frigatebird", 10);
    let q = seat_after(&s, p);
    put(&mut s, p, Habitat::Wetland, "Trumpeter Swan", 1);
    put(&mut s, q, Habitat::Wetland, "Canvasback", 0);
    let r = seat_after(&s, q);
    put(&mut s, r, Habitat::Wetland, "Wood Duck", 2);
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::Power(PFrame::EggForWildOpt { p: Seat(x), .. }) if x == p));
    step(&mut s, Step::Slot(Habitat::Wetland, 1));
    assert!(matches!(top(&s), Frame::Power(PFrame::GainChoice { .. })));
    assert!(steps(&s).contains(&Step::Food(Food::Nectar)), "the wild icon includes nectar");
    step(&mut s, Step::Food(Food::Nectar));
    // q has no egg in the wetland: skipped. r may decline.
    assert!(matches!(top(&s), Frame::Power(PFrame::EggForWildOpt { p: Seat(x), .. }) if x == r), "{:?}", top(&s));
    step(&mut s, Step::Stop);
    assert_eq!(slot(&s, r, Habitat::Wetland, 0).eggs, 2);
}

/// §OC-7.1 Australian Owlet-Nightjar, Sacred Kingfisher: triggered by the
/// gain-food action, the die comes at the end of that turn; the Kingfisher's
/// gain is a predator success.
#[test]
fn food_action_pinks() {
    for (name, foods) in [
        ("Australian Owlet-Nightjar", vec![Food::Invertebrate]),
        ("Sacred Kingfisher", vec![Food::Invertebrate, Food::Fish, Food::Rodent]),
    ] {
        let mut s = oc(11);
        let p = s.active.0;
        let q = seat_after(&s, p);
        let r = seat_after(&s, q);
        put(&mut s, q, Habitat::Forest, name, 0);
        put(&mut s, r, Habitat::Forest, "Turkey Vulture", 0);
        set_feeder(&mut s, &[Face::Invertebrate, Face::Fish, Face::Rodent, Face::Fish, Face::Fish]);
        step(&mut s, FOOD);
        drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::OfferPink { .. })));
        step(&mut s, Step::Yes);
        drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::FeederGain { .. })));
        let below: Vec<Frame> = s.stack.iter().copied().collect();
        assert!(matches!(below[below.len() - 2], Frame::EndTurn), "{name}: at the end of the turn");
        let st = steps(&s).into_iter().find(|st| matches!(st, Step::Die(..))).expect("a die");
        if let Step::Die(_, f) = st {
            assert!(foods.contains(&f), "{name}");
        }
        step(&mut s, st);
        let vulture = matches!(top(&s), Frame::Power(PFrame::OfferPink { q: Seat(x), .. }) if x == r);
        assert_eq!(vulture, name == "Sacred Kingfisher", "{name}: predator success opens Turkey Vulture");
    }
}

/// §OC-7.1 Spangled Drongo: another player gains [nectar] in any way; the
/// owner gains 1 [nectar]. Never on the owner's own turn.
#[test]
fn spangled_drongo() {
    let (mut s, p, h) = at_offer("Silvereye", 12);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Spangled Drongo", 0);
    let n0 = nectar(&s, q);
    activate(&mut s, h);
    chances(&mut s);
    // Silvereye: every player gained nectar, q too: q gains 1 more.
    assert_eq!(nectar(&s, q), n0 + 2, "{:?}", top(&s));
    // Its own turn: no trigger.
    let mut s = oc(12);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Spangled Drongo", 0);
    put(&mut s, p, Habitat::Grassland, "Silvereye", 0);
    let n0 = nectar(&s, p);
    activate(&mut s, Habitat::Grassland);
    assert_eq!(nectar(&s, p), n0 + 1);
}

// ---------------------------------------------------------------------------
// §OC-7.2 cards
// ---------------------------------------------------------------------------

/// §OC-7.2 Brolga (they lay, you draw 2) and Australasian Shoveler (you both
/// draw 1 from the deck).
#[test]
fn brolga_and_shoveler() {
    let (mut s, p, h) = at_offer("Brolga", 13);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Wild Turkey", 0);
    let hand = s.players[p as usize].hand.len();
    activate(&mut s, h);
    step(&mut s, Step::Seat(Seat(q)));
    assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { p: Seat(x), .. }) if x == q));
    // B:Brolga 20221121: they may decline ([DECISION] O22).
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 0), Step::Stop]);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!(slot(&s, q, Habitat::Forest, 0).eggs, 1);
    while matches!(top(&s), Frame::DrawCards { .. }) {
        step(&mut s, Step::Deck);
        chances(&mut s);
    }
    assert!(s.players[p as usize].hand.len() >= hand + 2);

    let (mut s, p, h) = at_offer("Australasian Shoveler", 13);
    let q = seat_before(&s, p);
    let (hp, hq) = (s.players[p as usize].hand.len(), s.players[q as usize].hand.len());
    activate(&mut s, h);
    step(&mut s, Step::Seat(Seat(q)));
    chances(&mut s);
    assert_eq!(s.players[q as usize].hand.len(), hq + 1);
    assert!(s.players[p as usize].hand.len() >= hp + 1);
}

/// §OC-7.2 Pink-Eared Duck, Green Pygmy-Goose: draw 2 from the deck, keep
/// 1, give the other away (known to giver and receiver only).
#[test]
fn keep_one_give_one() {
    for name in ["Pink-Eared Duck", "Green Pygmy-Goose"] {
        let (mut s, p, h) = at_offer(name, 14);
        activate(&mut s, h);
        chances(&mut s);
        assert!(matches!(top(&s), Frame::Power(PFrame::DrawnChoose { .. })), "{name}");
        let drawn: Vec<CardId> = s.drawn.iter().collect();
        assert_eq!(drawn.len(), 2);
        step(&mut s, Step::Card(drawn[0]));
        let q = seat_after(&s, p);
        step(&mut s, Step::Seat(Seat(q)));
        assert!(s.players[p as usize].hand.contains(drawn[0]), "{name}");
        assert!(s.players[q as usize].hand.contains(drawn[1]), "{name}");
        assert!(s.drawn.is_empty());
        let r = seat_after(&s, q);
        let hid = wingspan::determinize::hidden_birds(&s, Seat(p));
        assert!(!hid.contains(drawn[1]), "{name}: the giver knows it");
        assert!(wingspan::determinize::hidden_birds(&s, Seat(r)).contains(drawn[1]), "{name}: a third player does not");
    }
}

/// §OC-7.2 Kelp Gull: discard any number of [wild] (nectar included) to draw that many.
#[test]
fn kelp_gull() {
    let (mut s, p, h) = at_offer("Kelp Gull", 15);
    s.players[p as usize].food = [0, 1, 0, 0, 0, 1];
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Food(Food::Nectar));
    step(&mut s, Step::Stop);
    assert_eq!(s.players[p as usize].spent_nectar[Habitat::Wetland as usize], 1, "nectar for an any-food power is spent");
    assert!(matches!(top(&s), Frame::DrawCards { left: 2, .. }), "{:?}", top(&s));
}

/// §OC-7.2 take a tray card with a nest type (or star), after an optional
/// reset or refill of the tray.
#[test]
fn tray_nest_draw() {
    let cases = [
        ("Australian Shelduck", "Hooded Warbler"), // cavity? use a cavity bird below
        ("Musk Duck", "Killdeer"),
        ("Royal Spoonbill", "Osprey"),
        ("Willie-Wagtail", "American Robin"),
    ];
    let want_nest = [wingspan::data::Nest::Cavity, wingspan::data::Nest::Ground, wingspan::data::Nest::Platform, wingspan::data::Nest::Bowl];
    for ((name, _), nest) in cases.iter().zip(want_nest) {
        let (mut s, p, h) = at_offer(name, 16);
        // A tray with one matching bird, one star nest and one other.
        let matching = BIRDS.iter().position(|b| b.set == Set::Core && b.nest == nest).unwrap() as u16;
        let star = BIRDS.iter().position(|b| b.set == Set::Core && b.nest == wingspan::data::Nest::Wild).unwrap() as u16;
        let other = BIRDS
            .iter()
            .position(|b| b.set == Set::Core && b.nest != nest && b.nest != wingspan::data::Nest::Wild)
            .unwrap() as u16;
        for (k, c) in [matching, star, other].into_iter().enumerate() {
            detach(&mut s, CardId(c));
            s.tray[k] = c;
        }
        activate(&mut s, h);
        drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::TrayPrep { .. })));
        let ls = steps(&s);
        assert!(ls.contains(&Step::Reset) && ls.contains(&Step::Stop), "{name}");
        assert!(!ls.contains(&Step::Deck), "{name}: the tray is full");
        // With deck and discard empty, a reset only reshuffles the same cards
        // back: pruned ([DECISION] O6).
        let mut t = s;
        t.deck = Default::default();
        t.discard = Default::default();
        assert_eq!(steps(&t), vec![Step::Stop], "{name}");
        step(&mut s, Step::Stop);
        let mut picks = steps(&s);
        picks.sort();
        let mut want = vec![Step::Card(CardId(matching)), Step::Card(CardId(star))];
        want.sort();
        assert_eq!(picks, want, "{name}");
        step(&mut s, Step::Card(CardId(star)));
        assert!(s.players[p as usize].hand.contains(CardId(star)));
        let _ = p;
    }
}

// ---------------------------------------------------------------------------
// §OC-7.3 eggs
// ---------------------------------------------------------------------------

/// §OC-7.3 lay-eggs pinks: Horsfield's Bronze-Cuckoo (a bird under 30 cm, star
/// counts), Pheasant Coucal (this bird, automatic).
#[test]
fn lay_action_pinks() {
    let mut s = oc(17);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Horsfield's Bronze-Cuckoo", 0);
    put(&mut s, q, Habitat::Forest, "Grey Warbler", 0); // 16 cm
    put(&mut s, q, Habitat::Forest, "Superb Lyrebird", 0); // 73 cm
    put(&mut s, q, Habitat::Forest, "Kākāpō", 0); // star
    put(&mut s, q, Habitat::Grassland, "Pheasant Coucal", 0);
    step(&mut s, EGGS);
    drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::OfferPink { .. })));
    // The Coucal is automatic; the Cuckoo asks.
    step(&mut s, Step::Yes);
    let mut ls = steps(&s);
    ls.sort();
    assert_eq!(ls, vec![Step::Slot(Habitat::Forest, 1), Step::Slot(Habitat::Forest, 3)]);
    step(&mut s, Step::Slot(Habitat::Forest, 3));
    drive_until(&mut s, turn_over);
    assert_eq!(slot(&s, q, Habitat::Forest, 3).eggs, 1);
    assert_eq!(slot(&s, q, Habitat::Grassland, 0).eggs, 1, "Pheasant Coucal");
}

/// §OC-7.3 Princess Stephanie's Astrapia: you and another player each lay 1.
#[test]
fn astrapia() {
    let (mut s, p, h) = at_offer("Princess Stephanie's Astrapia", 18);
    let q = seat_after(&s, p);
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 0);
    put(&mut s, q, Habitat::Grassland, "Mourning Dove", 0);
    activate(&mut s, h);
    step(&mut s, Step::Seat(Seat(q)));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(slot(&s, p, Habitat::Grassland, 0).eggs, 1);
    assert_eq!(slot(&s, q, Habitat::Grassland, 0).eggs, 1);
}

/// §OC-7.3 discard food to lay eggs on this bird: Horsfield's Bushlark (1
/// [seed]: up to 2), Peaceful Dove (any [seed]), Stubble Quail (white, up to
/// 6 [wild]); never more than room.
#[test]
fn discard_for_eggs() {
    let (mut s, p, h) = at_offer("Horsfield's Bushlark", 19);
    s.players[p as usize].food = [0, 1, 0, 0, 0, 0];
    activate(&mut s, h);
    assert_eq!(slot(&s, p, h, 0).eggs, 2);

    let (mut s, p, h) = at_offer("Peaceful Dove", 19);
    s.players[p as usize].food = [0, 3, 0, 0, 0, 0];
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Stop);
    assert_eq!(slot(&s, p, h, 0).eggs, 2);
    assert_eq!(food(&s, p)[1], 1);

    let mut s = oc(19);
    let p = s.active.0;
    s.players[p as usize].food = [3, 3, 0, 0, 0, 2];
    play(&mut s, p, "Stubble Quail", Habitat::Grassland);
    // White power: Stop is offered at once (it is optional).
    assert!(steps(&s).contains(&Step::Stop));
    for _ in 0..6 {
        let st = steps(&s).into_iter().find(|st| matches!(st, Step::Food(_))).unwrap();
        step(&mut s, st);
    }
    assert_eq!(slot(&s, p, Habitat::Grassland, 0).eggs, 6);
}

/// §OC-1.8 Pūkeko: an adjacent bird (left/right, or directly above/below).
#[test]
fn pukeko_adjacent() {
    let (mut s, p, h) = at_offer("Pūkeko", 20);
    put(&mut s, p, Habitat::Wetland, "Trumpeter Swan", 0); // right of it (no power)
    put(&mut s, p, Habitat::Grassland, "Killdeer", 0); // above it
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 0); // not adjacent (two rows up)
    activate(&mut s, h);
    let mut ls = steps(&s);
    ls.sort();
    assert_eq!(ls, vec![Step::Slot(Habitat::Grassland, 0), Step::Slot(Habitat::Wetland, 1)]);
}

/// §OC-7.3 lay 1 egg on each bird in a row (White-Breasted Woodswallow, white;
/// Spotless Crake, yellow).
#[test]
fn lay_each_in_row() {
    let mut s = oc(21);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 1);
    play(&mut s, p, "White-Breasted Woodswallow", Habitat::Grassland);
    chances(&mut s);
    assert_eq!(slot(&s, p, Habitat::Grassland, 1).eggs, 1);
    assert_eq!(slot(&s, p, Habitat::Grassland, 0).eggs, 1, "the egg paid, then 1 laid");
}

/// §OC-4 / §OC-7.3 yellow egg powers at the game end, after the round-4 goal.
/// Each case: the yellow bird, the other birds (habitat, name, eggs), and
/// the eggs expected on every bird afterwards, in the same order (yellow first).
#[test]
fn game_end_eggs() {
    use Habitat::*;
    type Case = (&'static str, Habitat, &'static [(Habitat, &'static str, u8)], &'static [u8]);
    let cases: [Case; 8] = [
        // 5 eggs in the wetland -> 2 on the duck (rounded down).
        ("Pacific Black Duck", Wetland, &[(Wetland, "Wood Duck", 3), (Wetland, "Mallard", 2)], &[2, 3, 2]),
        ("Spotless Crake", Wetland, &[(Wetland, "Wood Duck", 4), (Wetland, "Mallard", 0), (Forest, "Hooded Warbler", 0)], &[1, 4, 1, 0]),
        // Platform nests and star nests.
        ("Little Pied Cormorant", Wetland, &[(Wetland, "Anhinga", 0), (Forest, "Grey Warbler", 0), (Forest, "Hooded Warbler", 0)], &[1, 1, 1, 0]),
        ("Malleefowl", Forest, &[(Grassland, "Wild Turkey", 0), (Forest, "Grey Warbler", 0), (Forest, "Hooded Warbler", 0)], &[1, 1, 1, 0]),
        ("Orange-Footed Scrubfowl", Forest, &[(Grassland, "Killdeer", 0), (Forest, "Hooded Warbler", 0)], &[1, 1, 0]),
        // Only star nests.
        ("Red-Backed Fairywren", Grassland, &[(Forest, "Grey Warbler", 0), (Grassland, "Wild Turkey", 0)], &[1, 1, 0]),
        // Over 100 cm, star wingspans wild.
        ("Black Swan", Wetland, &[(Wetland, "Trumpeter Swan", 0), (Forest, "Kākāpō", 0), (Forest, "Hooded Warbler", 0)], &[1, 1, 1, 0]),
        // Under 30 cm, star wingspans wild.
        ("Splendid Fairywren", Forest, &[(Forest, "Hooded Warbler", 0), (Forest, "Kākāpō", 0), (Wetland, "Trumpeter Swan", 0)], &[1, 1, 1, 0]),
    ];
    for (name, h, others, want) in cases {
        let mut s = oc(22);
        put(&mut s, 0, h, name, 0);
        let mut slots = vec![(h, s.players[0].birds_in(h) - 1)];
        for &(oh, on, eggs) in others {
            let c = put(&mut s, 0, oh, on, eggs);
            slots.push((oh, c));
        }
        game_end(&mut s, 0);
        assert_eq!(yellow_pick(&s), Some(Seat(0)), "{name}");
        step(&mut s, Step::Slot(slots[0].0, slots[0].1 as u8));
        let got: Vec<u8> = slots.iter().map(|&(bh, bc)| slot(&s, 0, bh, bc).eggs).collect();
        assert_eq!(got, want, "{name}");
    }
}

// ---------------------------------------------------------------------------
// §OC-7.4 flocking
// ---------------------------------------------------------------------------

/// §OC-7.4 Galah: the chosen player resets the feeder and may take a [seed];
/// you tuck 2 from the deck either way.
#[test]
fn galah() {
    let (mut s, p, h) = at_offer("Galah", 23);
    let q = seat_after(&s, p);
    activate(&mut s, h);
    step(&mut s, Step::Seat(Seat(q)));
    assert!(matches!(top(&s), Frame::RollFeeder));
    engine::apply_chance(&mut s, Outcome::Dice([1, 0, 1, 0, 1, 1, 1, 0]));
    assert!(matches!(top(&s), Frame::Power(PFrame::FeederGain { p: Seat(x), .. }) if x == q));
    assert!(steps(&s).contains(&Step::Stop), "they may decline (Q11)");
    step(&mut s, Step::Die(Face::InvertebrateSeed, Food::Seed));
    chances(&mut s);
    assert_eq!(slot(&s, p, h, 0).tucked, 2);
}

/// §OC-7.4 discard food to tuck: Crimson Chat (1 [wild] -> 1 from the deck),
/// Cockatiel (1 [seed] -> any tray card).
#[test]
fn discard_to_tuck() {
    let (mut s, p, h) = at_offer("Crimson Chat", 24);
    s.players[p as usize].food = [0, 0, 0, 0, 0, 1];
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Nectar)]);
    step(&mut s, Step::Food(Food::Nectar));
    chances(&mut s);
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert_eq!(s.players[p as usize].spent_nectar[h as usize], 1);

    let (mut s, p, h) = at_offer("Cockatiel", 24);
    s.players[p as usize].food = [0, 1, 0, 0, 0, 0];
    activate(&mut s, h);
    let t = s.tray_cards().next().unwrap();
    assert_eq!(steps(&s).len(), s.tray_cards().count());
    step(&mut s, Step::Card(t));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert!(s.tucked_public.contains(t));
}

/// §OC-7.4 tuck from hand, then: all players gain (Sulphur-Crested and Major
/// Mitchell's Cockatoo); up to 2 eggs here and 1 for each other player (Noisy
/// Miner); 1 [seed] for 1-3 tucks (Maned Duck).
#[test]
fn tuck_from_hand_then() {
    for (name, f) in [("Sulphur-Crested Cockatoo", Food::Nectar), ("Major Mitchell's Cockatoo", Food::Seed)] {
        let (mut s, p, h) = at_offer(name, 25);
        let before: Vec<u8> = (0..3).map(|q| food(&s, q)[f as usize]).collect();
        activate(&mut s, h);
        let c = s.players[p as usize].hand.iter().next().unwrap();
        step(&mut s, Step::Card(c));
        for q in 0..3u8 {
            if q != p {
                assert_eq!(food(&s, q)[f as usize], before[q as usize] + 1, "{name}");
            }
        }
    }
    let (mut s, p, h) = at_offer("Noisy Miner", 25);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Wetland, "Mallard", 0);
    activate(&mut s, h);
    let c = s.players[p as usize].hand.iter().next().unwrap();
    step(&mut s, Step::Card(c));
    assert_eq!(slot(&s, p, h, 0).eggs, 2);
    assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { p: Seat(x), .. }) if x == q));
    // "may lay" (printed): Stop always offered ([DECISION] O22).
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Wetland, 0), Step::Stop]);
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    assert_eq!(slot(&s, q, Habitat::Wetland, 0).eggs, 1);

    let (mut s, p, h) = at_offer("Maned Duck", 25);
    let seed = food(&s, p)[1];
    activate(&mut s, h);
    let cs: Vec<CardId> = s.players[p as usize].hand.iter().take(2).collect();
    step(&mut s, Step::Card(cs[0]));
    step(&mut s, Step::Card(cs[1]));
    step(&mut s, Step::Stop);
    assert_eq!(slot(&s, p, h, 0).tucked, 2);
    assert_eq!(food(&s, p)[1], seed + 1, "only 1 seed however many tucks");
}

/// §OC-7.4 Budgerigar: tuck the smallest tray bird (a star wingspan may count
/// as smallest; ties are the player's choice).
#[test]
fn budgerigar() {
    let (mut s, p, h) = at_offer("Budgerigar", 26);
    let tray = [card("Grey Warbler"), card("Golden-Headed Cisticola"), card("Emu")]; // 16, 15, star
    for (k, c) in tray.into_iter().enumerate() {
        detach(&mut s, c);
        s.tray[k] = c.0;
    }
    activate(&mut s, h);
    let mut ls = steps(&s);
    ls.sort();
    let mut want = vec![Step::Card(tray[1]), Step::Card(tray[2])];
    want.sort();
    assert_eq!(ls, want);
    step(&mut s, Step::Card(tray[1]));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
}

/// §OC-7.4 tuck 1 from the deck behind each bird of a row: Welcome Swallow
/// (white, its habitat), Australasian Pipit (yellow, grassland).
#[test]
fn tuck_each_in_row() {
    let mut s = oc(27);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Mallard", 1);
    play(&mut s, p, "Welcome Swallow", Habitat::Wetland);
    // Offered (it shrinks the shared deck, [DECISION] O28 revised).
    assert!(matches!(top(&s), Frame::Power(PFrame::OfferWhite { .. })), "{:?}", top(&s));
    step(&mut s, Step::Yes);
    chances(&mut s);
    assert_eq!((slot(&s, p, Habitat::Wetland, 0).tucked, slot(&s, p, Habitat::Wetland, 1).tucked), (1, 1));

    let mut s = oc(27);
    put(&mut s, 1, Habitat::Grassland, "Wild Turkey", 0);
    put(&mut s, 1, Habitat::Grassland, "Australasian Pipit", 0);
    game_end(&mut s, 1);
    assert_eq!(yellow_pick(&s), Some(Seat(1)));
    step(&mut s, Step::Slot(Habitat::Grassland, 1));
    chances(&mut s);
    assert_eq!((slot(&s, 1, Habitat::Grassland, 0).tucked, slot(&s, 1, Habitat::Grassland, 1).tucked), (1, 1));
}

/// §OC-7.4 Blyth's Hornbill (white): all eggs off 1 cavity (or star) bird;
/// tuck twice that many from the deck; optional.
#[test]
fn blyths_hornbill() {
    let mut s = oc(28);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Budgerigar", 2); // cavity
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 2); // ground
    s.players[p as usize].food = [0; N_FOOD];
    let c = give(&mut s, p, "Blyth's Hornbill");
    afford(&mut s, p, "Blyth's Hornbill");
    step(&mut s, Step::Card(c));
    pay_through(&mut s, Habitat::Forest);
    let ls = steps(&s);
    assert!(ls.contains(&Step::Stop));
    let eggs: Vec<Step> = ls.into_iter().filter(|st| matches!(st, Step::Slot(..))).collect();
    assert_eq!(eggs.len(), 1, "only the cavity bird with eggs ({eggs:?})");
    let left = slot(&s, p, Habitat::Forest, 0).eggs;
    step(&mut s, eggs[0]);
    chances(&mut s);
    assert_eq!(slot(&s, p, Habitat::Forest, 1).tucked, 2 * left);
}

/// §OC-7.4 Black Noddy: reset, gain all [fish]; any of them may become tucks.
#[test]
fn black_noddy() {
    let (mut s, p, h) = at_offer("Black Noddy", 29);
    s.players[p as usize].food = [0; N_FOOD];
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::RollFeeder));
    engine::apply_chance(&mut s, Outcome::Dice([0, 0, 3, 0, 1, 1, 0, 0]));
    assert_eq!(food(&s, p)[Food::Fish as usize], 3);
    assert!(matches!(top(&s), Frame::Power(PFrame::ConvertTuck { .. })));
    step(&mut s, Step::Food(Food::Fish));
    step(&mut s, Step::Food(Food::Fish));
    step(&mut s, Step::Stop);
    chances(&mut s);
    assert_eq!((food(&s, p)[Food::Fish as usize], slot(&s, p, h, 0).tucked), (1, 2));
}

/// §OC-7.4 Grey Teal: look at 3; keep a wetland bird in hand or tucked;
/// Australian Ibis: 2 from the discard pile, keep one (tucked or in hand).
#[test]
fn look_and_keep() {
    let (mut s, p, h) = at_offer("Grey Teal", 30);
    activate(&mut s, h);
    chances(&mut s);
    let drawn: Vec<CardId> = s.drawn.iter().collect();
    if let Frame::Power(PFrame::DrawnChoose { .. }) = top(&s) {
        for st in steps(&s) {
            let Step::Card(c) = st else { panic!() };
            assert!(bird(c).lives_in(Habitat::Wetland));
        }
        let Step::Card(c) = steps(&s)[0] else { panic!() };
        step(&mut s, Step::Card(c));
        step(&mut s, Step::No);
        assert_eq!(slot(&s, p, h, 0).tucked, 1);
        assert!(s.tucked.contains(c));
        for d in drawn.into_iter().filter(|&d| d != c) {
            assert!(s.discard.contains(d));
        }
    } else {
        assert!(drawn.is_empty() && s.drawn.is_empty());
    }

    let (mut s, p, h) = at_offer("Australian Ibis", 30);
    let pile: Vec<CardId> = s.deck.iter().take(4).collect();
    for &c in &pile {
        s.deck.remove(c);
        s.discard.insert(c);
    }
    activate(&mut s, h);
    chances(&mut s);
    let drawn: Vec<CardId> = s.drawn.iter().collect();
    assert_eq!(drawn.len(), 2);
    assert!(drawn.iter().all(|c| pile.contains(c) && s.held_public.contains(*c)), "public by elimination");
    step(&mut s, Step::Card(drawn[1]));
    step(&mut s, Step::Yes);
    assert!(s.players[p as usize].hand_public.contains(drawn[1]));
    assert!(s.discard.contains(drawn[0]));
    let _ = h;
}

// ---------------------------------------------------------------------------
// §OC-7.5 hunting and fishing
// ---------------------------------------------------------------------------

/// §OC-7.5 Little Penguin: 5 cards discarded, 1 [fish] per [fish] in their costs.
#[test]
fn little_penguin() {
    let (mut s, p, h) = at_offer("Little Penguin", 31);
    activate(&mut s, h);
    let mut fish = 0;
    for _ in 0..5 {
        let Frame::DrawDeck { .. } = top(&s) else { panic!("{:?}", top(&s)) };
        let c = s.deck.iter().find(|&c| bird(c).cost.food[Food::Fish as usize] > 0).unwrap();
        fish += bird(c).cost.food[Food::Fish as usize];
        engine::apply_chance(&mut s, Outcome::Card(c));
        assert!(s.discard.contains(c));
    }
    assert_eq!(slot(&s, p, h, 0).cached[Food::Fish as usize], fish);
}

/// §OC-7.5 Rufous Owl: tuck a tray card under 75 cm (a predator success).
#[test]
fn rufous_owl() {
    let (mut s, p, h) = at_offer("Rufous Owl", 32);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Black Vulture", 0);
    let tray = [card("Golden Eagle"), card("Emu"), card("Grey Warbler")];
    for (k, c) in tray.into_iter().enumerate() {
        detach(&mut s, c);
        s.tray[k] = c.0;
    }
    activate(&mut s, h);
    let mut ls = steps(&s);
    ls.sort();
    let mut want = vec![Step::Card(tray[1]), Step::Card(tray[2])];
    want.sort();
    assert_eq!(ls, want);
    step(&mut s, Step::Card(tray[1]));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert!(matches!(top(&s), Frame::Power(PFrame::OfferPink { .. })), "Black Vulture: predator success");
}

/// §OC-7.5 look at the top card: tuck if it passes the test (star wingspans
/// are wild).
#[test]
fn look_at_top_card() {
    let cases: [(&str, &str, &str, bool); 4] = [
        ("Rufous Night-Heron", "Mallard", "Wild Turkey", false),
        ("Brown Falcon", "Barn Owl", "Anhinga", false),
        ("Wedge-Tailed Eagle", "Emu", "Grey Warbler", true),
        ("Grey Butcherbird", "Grey Warbler", "Golden Eagle", true),
    ];
    for (name, pass, fail, caches) in cases {
        for (c, ok) in [(pass, true), (fail, false)] {
            let (mut s, p, h) = at_offer(name, 33);
            activate(&mut s, h);
            let Frame::DrawDeck { .. } = top(&s) else { panic!("{name}: {:?}", top(&s)) };
            let cd = card(c);
            engine::apply_chance(&mut s, Outcome::Card(cd));
            assert_eq!(s.tucked.contains(cd), ok, "{name} on {c}");
            assert_eq!(s.discard.contains(cd), !ok, "{name} on {c}");
            assert_eq!(slot(&s, p, h, 0).cached[Food::Rodent as usize] > 0, ok && caches, "{name}");
        }
    }
}

/// §OC-7.5 Black-Shouldered Kite: reset, gain 1 [rodent]; give it away to lay
/// up to 3 eggs here.
#[test]
fn black_shouldered_kite() {
    let (mut s, p, h) = at_offer("Black-Shouldered Kite", 34);
    let q = seat_after(&s, p);
    activate(&mut s, h);
    engine::apply_chance(&mut s, Outcome::Dice([0, 0, 1, 0, 3, 1, 0, 0]));
    let r0 = food(&s, q)[Food::Rodent as usize];
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert!(matches!(top(&s), Frame::Power(PFrame::GiveFood { .. })));
    step(&mut s, Step::Seat(Seat(q)));
    assert_eq!(food(&s, q)[Food::Rodent as usize], r0 + 1);
    assert_eq!(slot(&s, p, h, 0).eggs, 3);
}

/// §OC-7.5 reset, gain all of a food, cache any of it (Grey Shrikethrush,
/// White-Faced Heron).
#[test]
fn reset_gain_all_may_cache() {
    for (name, f, face) in [("Grey Shrikethrush", Food::Rodent, 4usize), ("White-Faced Heron", Food::Fish, 2)] {
        let (mut s, p, h) = at_offer(name, 35);
        s.players[p as usize].food = [0; N_FOOD];
        activate(&mut s, h);
        let mut d = [0u8; N_FACES];
        d[face] = 2;
        d[Face::NectarFruit as usize] = 3;
        engine::apply_chance(&mut s, Outcome::Dice(d));
        assert_eq!(food(&s, p)[f as usize], 2, "{name}");
        step(&mut s, Step::Food(f));
        step(&mut s, Step::Stop);
        assert_eq!((food(&s, p)[f as usize], slot(&s, p, h, 0).cached[f as usize]), (1, 1), "{name}");
    }
}

/// §OC-7.5 reset, then gain 1 of some foods: Tawny Frogmouth and White-Bellied
/// Sea-Eagle cache it; Laughing Kookaburra keeps it.
#[test]
fn reset_gain_one() {
    for (name, cached) in [("Tawny Frogmouth", true), ("White-Bellied Sea-Eagle", true), ("Laughing Kookaburra", false)] {
        let (mut s, p, h) = at_offer(name, 36);
        s.players[p as usize].food = [0; N_FOOD];
        activate(&mut s, h);
        engine::apply_chance(&mut s, Outcome::Dice([1, 0, 1, 0, 1, 0, 1, 1]));
        let st = steps(&s).into_iter().find(|st| matches!(st, Step::Die(_, Food::Rodent))).expect(name);
        step(&mut s, st);
        assert_eq!(slot(&s, p, h, 0).cached[Food::Rodent as usize], cached as u8, "{name}");
        assert_eq!(food(&s, p)[Food::Rodent as usize], !cached as u8, "{name}");
    }
}

// ---------------------------------------------------------------------------
// §OC-7.6 bonus cards
// ---------------------------------------------------------------------------

/// §OC-7.6 the bonus card powers.
#[test]
fn bonus_card_powers() {
    // North Island Brown Kiwi: discard 1, draw 4, keep 2.
    let mut s = oc(37);
    let p = s.active.0;
    let b0 = s.players[p as usize].bonus.len();
    play(&mut s, p, "North Island Brown Kiwi", Habitat::Forest);
    let Step::Bonus(b) = steps(&s)[0] else { panic!() };
    step(&mut s, Step::Bonus(b));
    chances(&mut s);
    assert_eq!(s.bonus_limbo.len(), 4);
    let Step::Bonus(k1) = steps(&s)[0] else { panic!() };
    step(&mut s, Step::Bonus(k1));
    let Step::Bonus(k2) = steps(&s)[0] else { panic!() };
    step(&mut s, Step::Bonus(k2));
    assert_eq!(s.players[p as usize].bonus.len(), b0 + 1);
    assert!(s.bonus_limbo.is_empty() && s.bonus_discard.contains(b));

    // Plains-Wanderer: one per grassland bird, itself included.
    let mut s = oc(37);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 0);
    s.players[p as usize].mat[1][0].eggs = 1;
    play(&mut s, p, "Plains-Wanderer", Habitat::Grassland);
    chances(&mut s);
    assert_eq!(s.bonus_limbo.len(), 2);

    // Kea: 1 bonus card, then any [wild] for 1 more each; keep 1.
    let mut s = oc(37);
    let p = s.active.0;
    play(&mut s, p, "Kea", Habitat::Forest);
    chances(&mut s);
    assert_eq!(s.bonus_limbo.len(), 1);
    s.players[p as usize].food = [1, 1, 0, 0, 0, 0];
    step(&mut s, Step::Food(Food::Invertebrate));
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Stop);
    chances(&mut s);
    assert_eq!(s.bonus_limbo.len(), 3);
    let Step::Bonus(k) = steps(&s)[0] else { panic!() };
    step(&mut s, Step::Bonus(k));
    assert!(s.bonus_limbo.is_empty());

    // Abbott's Booby: 3 into hand, then discard any 2.
    let mut s = oc(37);
    let p = s.active.0;
    let b0 = s.players[p as usize].bonus.len();
    play(&mut s, p, "Abbott's Booby", Habitat::Wetland);
    chances(&mut s);
    assert_eq!(s.players[p as usize].bonus.len(), b0 + 3);
    for _ in 0..2 {
        let Step::Bonus(b) = steps(&s)[0] else { panic!() };
        step(&mut s, Step::Bonus(b));
    }
    assert_eq!(s.players[p as usize].bonus.len(), b0 + 1);

    // Wrybill: keep 1 card of the bonus discard pile (it stays public).
    let mut s = oc(37);
    let p = s.active.0;
    let b = s.bonus_deck.iter().next().unwrap();
    s.bonus_deck.remove(b);
    s.bonus_discard.insert(b);
    play(&mut s, p, "Wrybill", Habitat::Wetland);
    let ls = steps(&s);
    assert!(ls.contains(&Step::Bonus(b)));
    step(&mut s, Step::Bonus(b));
    assert!(s.players[p as usize].bonus.contains(b) && s.bonus_public.contains(b));
    let q = Seat(seat_after(&s, p));
    assert!(!wingspan::determinize::hidden_bonus(&s, q).contains(b));

    // Kākāpō (yellow): draw 4, keep 1.
    let mut s = oc(37);
    put(&mut s, 2, Habitat::Forest, "Kākāpō", 0);
    let b0 = s.players[2].bonus.len();
    game_end(&mut s, 2);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    chances(&mut s);
    assert_eq!(s.bonus_limbo.len(), 4);
    let Step::Bonus(k) = steps(&s)[0] else { panic!() };
    step(&mut s, Step::Bonus(k));
    assert_eq!(s.players[2].bonus.len(), b0 + 1);
}

// ---------------------------------------------------------------------------
// §OC-7.7 copy powers
// ---------------------------------------------------------------------------

/// §OC-7.7 Superb Lyrebird (right) and Tūī (left): copy a brown power in a
/// neighbour's forest as if printed on the copying bird.
#[test]
fn copy_powers() {
    for (name, left) in [("Superb Lyrebird", false), ("Tūī", true)] {
        let (mut s, p, h) = at_offer(name, 38);
        let q = if left { seat_after(&s, p) } else { seat_before(&s, p) };
        let other = if left { seat_before(&s, p) } else { seat_after(&s, p) };
        put(&mut s, q, Habitat::Forest, "Mourning Dove", 0); // lay 1 egg on this bird
        put(&mut s, q, Habitat::Forest, "Wild Turkey", 0); // no power
        put(&mut s, other, Habitat::Forest, "Spotted Towhee", 0);
        activate(&mut s, h);
        assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 0)], "{name}");
        step(&mut s, Step::Slot(Habitat::Forest, 0));
        assert_eq!(slot(&s, p, h, 0).eggs, 1, "{name}: the egg lands on the copier");
        assert_eq!(slot(&s, q, Habitat::Forest, 0).eggs, 0, "{name}");
    }
    // Copying a copy power copies relative to the copier, one level only.
    let (mut s, p, h) = at_offer("Superb Lyrebird", 38);
    let right = seat_before(&s, p);
    let left = seat_after(&s, p);
    put(&mut s, right, Habitat::Forest, "Tūī", 0);
    put(&mut s, left, Habitat::Forest, "Mourning Dove", 0);
    activate(&mut s, h);
    step(&mut s, Step::Slot(Habitat::Forest, 0)); // copy the Tūī
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 0)]);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!(slot(&s, p, h, 0).eggs, 1);
}

// ---------------------------------------------------------------------------
// §OC-7.8 other powers
// ---------------------------------------------------------------------------

/// §OC-7.8 Red-Winged Parrot: give 1 [nectar] (not spent) to lay 2 eggs here
/// or gain 2 dice.
#[test]
fn red_winged_parrot() {
    let (mut s, p, h) = at_offer("Red-Winged Parrot", 39);
    s.players[p as usize].food = [0, 0, 0, 0, 0, 1];
    let q = seat_after(&s, p);
    let n0 = nectar(&s, q);
    activate(&mut s, h);
    step(&mut s, Step::Seat(Seat(q)));
    assert_eq!(nectar(&s, q), n0 + 1);
    assert_eq!(s.players[p as usize].spent_nectar, [0; 3], "giving is not spending");
    assert_eq!(steps(&s), vec![Step::Action(2), Step::Action(1)]);
    step(&mut s, Step::Action(2));
    assert_eq!(slot(&s, p, h, 0).eggs, 2);
}

/// §OC-7.8 game-end caches: Australian Raven (up to 5 [wild]), Crested Pigeon
/// (up to 8 [seed]) from the supply; Australian Magpie (eggs in its row and
/// column for 2 [seed] each).
#[test]
fn game_end_caches() {
    let mut s = oc(40);
    put(&mut s, 0, Habitat::Forest, "Australian Raven", 0);
    put(&mut s, 0, Habitat::Grassland, "Crested Pigeon", 0);
    put(&mut s, 0, Habitat::Grassland, "Australian Magpie", 0);
    put(&mut s, 0, Habitat::Grassland, "Wild Turkey", 2); // same row
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0);
    put(&mut s, 0, Habitat::Wetland, "Wood Duck", 1); // same column (1)
    put(&mut s, 0, Habitat::Forest, "Mourning Dove", 3); // forest col 1: same column
    s.players[0].food = [2, 3, 1, 0, 0, 0];
    game_end(&mut s, 0);
    step(&mut s, Step::Slot(Habitat::Grassland, 1)); // Magpie
    assert_eq!(slot(&s, 0, Habitat::Grassland, 1).cached[Food::Seed as usize], 6);
    assert_eq!(slot(&s, 0, Habitat::Grassland, 2).eggs, 1);
    assert_eq!(slot(&s, 0, Habitat::Wetland, 1).eggs, 0);
    assert_eq!(slot(&s, 0, Habitat::Forest, 1).eggs, 2);
    step(&mut s, Step::Slot(Habitat::Grassland, 0)); // Pigeon: seeds only
    assert_eq!(steps(&s), vec![Step::Food(Food::Seed), Step::Stop]);
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Stop);
    step(&mut s, Step::Slot(Habitat::Forest, 0)); // Raven
    for _ in 0..4 {
        let st = steps(&s)[0];
        step(&mut s, st);
    }
    assert_eq!(slot(&s, 0, Habitat::Forest, 0).cached_total(), 4);
    assert_eq!(s.players[0].total_food(), 0);
}

/// §OC-7.9 Southern Cassowary: replace a forest bird (no egg cost; the old
/// bird, its eggs, food and tucks are discarded), then 4 eggs and 2 [fruit];
/// or play normally in an empty space without the bonus.
#[test]
fn southern_cassowary() {
    let mut s = oc(41);
    let p = s.active.0;
    for name in ["Wild Turkey", "Mourning Dove", "Spotted Towhee", "Hooded Warbler", "Blue Jay"] {
        put(&mut s, p, Habitat::Forest, name, 1);
    }
    s.players[p as usize].mat[0][2].tucked = 2;
    let tucks: Vec<CardId> = s.deck.iter().take(2).collect();
    for c in tucks {
        s.deck.remove(c);
        s.tucked.insert(c);
    }
    s.players[p as usize].food = [0; N_FOOD];
    let c = give(&mut s, p, "Southern Cassowary");
    afford(&mut s, p, "Southern Cassowary");
    assert!(steps(&s).contains(&Step::Card(c)), "a full forest row is fine");
    step(&mut s, Step::Card(c));
    step(&mut s, Step::Slot(Habitat::Forest, 2));
    while matches!(top(&s), Frame::PlayFood { .. }) {
        let st = steps(&s)[0];
        step(&mut s, st);
    }
    let sl = slot(&s, p, Habitat::Forest, 2);
    assert_eq!((sl.bird, sl.eggs, sl.tucked), (c.0, 4, 0));
    assert!(s.discard.contains(card("Spotted Towhee")));
    assert_eq!(s.tucked_lost, 2);
    assert_eq!(food(&s, p)[Food::Fruit as usize], 2);
    wingspan::invariants::validate(&s).unwrap();
}

/// §OC-7.10 "play another bird" with a 1-egg discount: Australian Reed
/// Warbler (wetland), Golden-Headed Cisticola (grassland), Grey Warbler (forest).
#[test]
fn play_with_discount() {
    for (name, h) in [
        ("Australian Reed Warbler", Habitat::Wetland),
        ("Golden-Headed Cisticola", Habitat::Grassland),
        ("Grey Warbler", Habitat::Forest),
    ] {
        let mut s = oc(42);
        let p = s.active.0;
        let filler = match h {
            Habitat::Forest => "Hooded Warbler",
            Habitat::Grassland => "Wild Turkey",
            Habitat::Wetland => "Trumpeter Swan",
        };
        put(&mut s, p, h, filler, 1); // 1 egg in total
        s.players[p as usize].food = [0; N_FOOD];
        let c = give(&mut s, p, name);
        afford(&mut s, p, name);
        step(&mut s, Step::Card(c));
        pay_through(&mut s, h);
        // Now in column 2 (cost 1 egg): the next bird costs 1 - 1 = 0 eggs.
        assert!(matches!(top(&s), Frame::PlayPick { src: PlaySrc::ExtraDisc(_, 1), .. }), "{name}: {:?}", top(&s));
        let extra_name = match h {
            Habitat::Forest => "Blue Jay",
            Habitat::Grassland => "Killdeer",
            Habitat::Wetland => "Mallard",
        };
        let extra = give(&mut s, p, extra_name);
        afford(&mut s, p, extra_name);
        // The single egg was spent: only the discount makes it playable.
        assert_eq!(s.players[p as usize].total_eggs(), 0, "{name}");
        assert!(steps(&s).contains(&Step::Card(extra)), "{name}");
        step(&mut s, Step::Card(extra));
        assert!(is_white_test_pending(&s));
    }
}

/// §OC-7.10 game-end plays: Gould's Finch (normal costs), Grey-Headed
/// Mannikin (1 egg off), Magpie-Lark (2 forest eggs, then a grassland bird
/// ignoring its egg cost). The played bird's yellow power may then be used.
#[test]
fn game_end_plays() {
    let mut s = oc(43);
    put(&mut s, 0, Habitat::Grassland, "Gould's Finch", 0);
    put(&mut s, 0, Habitat::Forest, "Grey-Headed Mannikin", 0);
    put(&mut s, 0, Habitat::Forest, "Magpie-Lark", 0);
    s.players[0].mat[0][0].eggs = 0;
    put(&mut s, 0, Habitat::Forest, "Mourning Dove", 2);
    s.players[0].mat[0][2].eggs = 2;
    set_hand(&mut s, 0, &["Crested Pigeon", "Wild Turkey", "Spotless Crake"]);
    s.players[0].food = [1, 3, 0, 0, 0, 0];
    game_end(&mut s, 0);
    // Magpie-Lark: pay 2 forest eggs, then a grassland bird with no egg cost.
    let ml = card("Magpie-Lark");
    let (h, col, _) = s.players[0].birds().find(|(_, _, sl)| sl.bird == ml.0).unwrap();
    step(&mut s, Step::Slot(h, col as u8));
    while matches!(top(&s), Frame::Power(PFrame::ForestEggs { .. })) {
        let st = steps(&s)[0];
        step(&mut s, st);
    }
    assert!(matches!(top(&s), Frame::PlayPick { .. }));
    step(&mut s, Step::Card(card("Crested Pigeon")));
    pay_through(&mut s, Habitat::Grassland);
    assert_eq!(s.players[0].birds_in(Habitat::Grassland), 2);
    // The new yellow bird joins the game-end powers.
    assert!(steps(&s).contains(&Step::Slot(Habitat::Grassland, 1)), "{:?}", steps(&s));
    // Gould's Finch: Spotless Crake (wetland, column 1: no egg cost).
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    step(&mut s, Step::Card(card("Spotless Crake")));
    pay_through(&mut s, Habitat::Wetland);
    assert_eq!(s.players[0].birds_in(Habitat::Wetland), 1);
    // Grey-Headed Mannikin: Wild Turkey with 1 egg off (grassland column 3 costs 1).
    s.players[0].food = [0; N_FOOD];
    afford(&mut s, 0, "Wild Turkey");
    let gm = card("Grey-Headed Mannikin");
    let (h, col, _) = s.players[0].birds().find(|(_, _, sl)| sl.bird == gm.0).unwrap();
    let eggs = s.players[0].total_eggs();
    step(&mut s, Step::Slot(h, col as u8));
    step(&mut s, Step::Card(card("Wild Turkey")));
    pay_through(&mut s, Habitat::Grassland);
    assert_eq!(s.players[0].total_eggs(), eggs, "the 1-egg cost was ignored");
}

/// Every Oceania bird has an encoding (DESIGN.md §4).
#[test]
fn every_oceania_bird_is_encoded() {
    let n = BIRDS.iter().filter(|b| b.set == Set::Oceania).count();
    assert_eq!(n, 95);
    for (i, b) in BIRDS.iter().enumerate() {
        if b.set == Set::Oceania {
            assert!(wingspan::data::powers::oceania_power(b.name).is_some(), "{} has no encoding", b.name);
            let _ = power::power_of(CardId(i as u16));
        }
    }
}

// ---------------------------------------------------------------------------
// Q11 offers that depend on other players ([DECISION] O28, item 4 of the
// European review) and E17 with both expansions
// ---------------------------------------------------------------------------

fn eu_oc(seed: u64) -> GameState {
    let mut s = to_first_turn_cfg(wingspan::Config::with_sets(3, &[Set::European, Set::Oceania]), seed);
    s.goals = [wingspan::data::Goal::TotalBirds; 4];
    s
}

/// Red Wattlebird's [nectar] is offered only when another player's Spangled
/// Drongo would fire on it ([DECISION] O28).
#[test]
fn nectar_offers_when_a_drongo_would_fire() {
    let mut s = oc(60);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Spangled Drongo", 0);
    put(&mut s, p, Habitat::Forest, "Grey Warbler", 0);
    s.players[p as usize].mat[0][0].eggs = 1;
    play(&mut s, p, "Red Wattlebird", Habitat::Forest);
    assert!(matches!(top(&s), Frame::Power(PFrame::OfferWhite { .. })), "{:?}", top(&s));
    let n0 = nectar(&s, p);
    step(&mut s, Step::No);
    assert_eq!(nectar(&s, p), n0, "declined");

    // Spangled Drongo's own [nectar] could only open another Drongo, and the
    // deck has one: its pink stays automatic in practice (`spangled_drongo`).
}

/// Welcome Swallow's deck tucks are always offered: like European
/// Goldfinch's (E18) they shrink the shared deck, and they may open another
/// player's tuck pink ([DECISION] O28 revised). Declining tucks nothing.
#[test]
fn tuck_each_offered() {
    for goldfinch in [false, true] {
        let mut s = eu_oc(62);
        let p = s.active.0;
        let q = seat_after(&s, p);
        if goldfinch {
            put(&mut s, q, Habitat::Forest, "European Goldfinch", 0);
        }
        put(&mut s, p, Habitat::Wetland, "Mallard", 1);
        play(&mut s, p, "Welcome Swallow", Habitat::Wetland);
        assert!(matches!(top(&s), Frame::Power(PFrame::OfferWhite { .. })), "{:?}", top(&s));
        let deck = s.deck.len();
        step(&mut s, Step::No);
        chances(&mut s);
        assert_eq!(s.deck.len(), deck);
        assert_eq!(slot(&s, p, Habitat::Wetland, 0).tucked, 0);
    }
}

/// E17 with Oceania birds: Pheasant Coucal is offered (not automatic) when a
/// no-eggs goal remains; Brolga's chosen player may always decline.
#[test]
fn coucal_offered_when_an_egg_can_hurt() {
    let mut s = eu_oc(63);
    s.goals[3] = wingspan::data::Goal::BirdsNoEggs;
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Grassland, "Pheasant Coucal", 0);
    step(&mut s, EGGS);
    drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::OfferPink { .. })));
    assert!(matches!(top(&s), Frame::Power(PFrame::OfferPink { q: Seat(x), .. }) if x == q));
    step(&mut s, Step::No);
    drive_until(&mut s, turn_over);
    assert_eq!(slot(&s, q, Habitat::Grassland, 0).eggs, 0);
}

/// E15 (revised) with Oceania: [nectar] paid to Common Moorhen scores on the
/// spent-nectar space (§OC-2.3), so it is offered with no bird to play, and
/// Stop is offered after it even when a bird could be played.
#[test]
fn moorhen_nectar_payment() {
    // No bird in hand: only the nectar payment is offered.
    let mut s = eu_oc(64);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Common Moorhen", 0);
    clear_hand(&mut s, p);
    s.players[p as usize].food = [0; N_FOOD];
    s.players[p as usize].food[Food::Fish as usize] = 1;
    let mut t = s;
    assert!(!offered(&mut t, Habitat::Wetland), "fish alone: nothing to play, pruned");
    s.players[p as usize].food[Food::Nectar as usize] = 1;
    activate(&mut s, Habitat::Wetland);
    assert_eq!(steps(&s), vec![Step::Food(Food::Nectar)]);
    step(&mut s, Step::Food(Food::Nectar));
    assert!(matches!(top(&s), Frame::PlayPick { src: PlaySrc::Extra(Habitat::Wetland), .. }));
    assert_eq!(steps(&s), vec![Step::Stop]);
    assert_eq!(s.players[p as usize].spent_nectar[Habitat::Wetland as usize], 1);

    // A playable Mallard: Stop after nectar, but not after fish.
    for f in [Food::Nectar, Food::Fish] {
        let mut s = eu_oc(64);
        let p = s.active.0;
        put(&mut s, p, Habitat::Wetland, "Common Moorhen", 1);
        set_hand(&mut s, p, &["Mallard"]);
        s.players[p as usize].food = [0; N_FOOD];
        s.players[p as usize].food[Food::Fish as usize] = 1;
        s.players[p as usize].food[Food::Nectar as usize] = 1;
        afford(&mut s, p, "Mallard");
        activate(&mut s, Habitat::Wetland);
        step(&mut s, Step::Food(f));
        let ls = steps(&s);
        assert!(ls.contains(&Step::Card(card("Mallard"))), "{f:?}");
        assert_eq!(ls.contains(&Step::Stop), f == Food::Nectar, "{f:?}: {ls:?}");
    }
}

/// [DECISION] O28 (Q11): when another player's unused Spangled Drongo would
/// fire, Masked Lapwing may take a [nectar] dual die for its other food only.
#[test]
fn masked_lapwing_declines_nectar_for_a_drongo() {
    for drongo in [false, true] {
        let mut s = oc(9);
        let p = s.active.0;
        let q = seat_after(&s, p);
        if drongo {
            put(&mut s, q, Habitat::Forest, "Spangled Drongo", 0);
        }
        s.players[p as usize].food = [0; N_FOOD];
        let c = give(&mut s, p, "Masked Lapwing");
        afford(&mut s, p, "Masked Lapwing");
        step(&mut s, Step::Card(c));
        pay_through(&mut s, Habitat::Grassland);
        step(&mut s, Step::Yes);
        engine::apply_chance(&mut s, Outcome::Dice([1, 0, 0, 0, 0, 1, 1, 2]));
        let ls = steps(&s);
        assert_eq!(ls.contains(&Step::Die(Face::NectarSeed, Food::Seed)), drongo, "{ls:?}");
        assert_eq!(ls.contains(&Step::Die(Face::NectarFruit, Food::Fruit)), drongo, "{ls:?}");
        if drongo {
            let qn = nectar(&s, q);
            step(&mut s, Step::Die(Face::NectarSeed, Food::Seed));
            assert_eq!(food(&s, p)[Food::Seed as usize], 1);
            assert_eq!(nectar(&s, p), 0, "nectar declined");
            // Nectar is still new: the nectar/fruit die still offers both ways.
            let ls = steps(&s);
            assert!(ls.contains(&Step::Die(Face::NectarFruit, Food::Nectar)), "{ls:?}");
            assert!(ls.contains(&Step::Die(Face::NectarFruit, Food::Fruit)), "{ls:?}");
            step(&mut s, Step::Stop);
            drive_until(&mut s, turn_over);
            assert_eq!(nectar(&s, q), qn, "no Drongo trigger");
        }
    }
}

/// [DECISION] O21: a Southern Cassowary that replaces a sideways bird takes
/// its place sideways (both spaces), as a bird played on top of one does
/// (B:Common Buzzard 03b, B:Grey Heron 20200218); the row keeps its spaces.
#[test]
fn cassowary_replacing_a_sideways_bird() {
    let mut s = eu_oc(65);
    let p = s.active.0;
    put_wide(&mut s, p, Habitat::Forest, "Common Blackbird", 1);
    put(&mut s, p, Habitat::Forest, "Hooded Warbler", 0);
    assert_eq!(s.players[p as usize].spaces_in(Habitat::Forest), 3);
    s.players[p as usize].food = [0; N_FOOD];
    let c = give(&mut s, p, "Southern Cassowary");
    afford(&mut s, p, "Southern Cassowary");
    step(&mut s, Step::Card(c));
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    while matches!(top(&s), Frame::PlayFood { .. }) {
        let st = steps(&s)[0];
        step(&mut s, st);
    }
    let pl = &s.players[p as usize];
    assert_eq!(pl.slot(Habitat::Forest, 0).bird, c.0);
    assert!(pl.slot(Habitat::Forest, 0).wide);
    assert_eq!(pl.spaces_in(Habitat::Forest), 3);
    assert_eq!(pl.slot(Habitat::Forest, 1).bird, card("Hooded Warbler").0);
    wingspan::invariants::validate(&s).unwrap();
}

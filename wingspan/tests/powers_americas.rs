//! Per-bird power tests for the Americas expansion (RULES-AMERICAS §AM-6).
//! Every Americas bird is named in some test here, and each family test runs
//! the power through a real turn (or the real round end / game end for teal
//! and yellow powers, or another player's turn for pink ones).
//! tools/status.py counts the names for the "power test" bar.

mod common;
use common::*;
use rand::rngs::SmallRng;
use rand::SeedableRng;
use wingspan::data::{bird, Set, HUMMINGBIRDS};
use wingspan::engine::{self, Node};
use wingspan::frame::{DrawDest, Frame, HumDest, Outcome, PlaySrc, Step};
use wingspan::hum::HFrame;
use wingspan::ids::*;
use wingspan::power::PFrame;
use wingspan::state::*;

fn americas(seed: u64) -> GameState {
    let mut s = to_first_turn_cfg(wingspan::Config::with_sets(3, &[Set::Americas]), seed);
    s.goals = [wingspan::data::Goal::TotalBirds; 4];
    clear_hums(&mut s);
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
                } else {
                    // Forced, or a choice inside the mandatory hummingbird
                    // action ([DECISION] M4) and its benefit.
                    ls[0]
                };
                step(s, st);
            }
            Node::Terminal => panic!("game over"),
        }
    }
    panic!("condition never reached; top {:?}", top(s));
}

fn chances(s: &mut GameState) {
    let mut r = rng();
    while engine::node(s) == Node::Chance {
        let o = engine::sample_chance(s, &mut r);
        engine::apply_chance(s, o);
    }
}

fn force(s: &mut GameState, o: Outcome) {
    assert_eq!(engine::node(s), Node::Chance, "{:?}", top(s));
    engine::apply_chance(s, o);
}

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
        || matches!(top(s), Frame::Hum(HFrame::Attract { .. } | HFrame::Return { .. }))
}

fn at_offer(name: &str, seed: u64) -> (GameState, u8, Habitat) {
    let mut s = americas(seed);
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

fn cached(s: &GameState, p: u8, h: Habitat, c: usize, f: Food) -> u8 {
    slot(s, p, h, c).cached[f as usize]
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

fn play(s: &mut GameState, p: u8, name: &str, h: Habitat) {
    let c = give(s, p, name);
    afford(s, p, name);
    step(s, Step::Card(c));
    pay_through(s, h);
}

fn accept_white(s: &mut GameState) {
    assert!(matches!(top(s), Frame::Power(PFrame::OfferWhite { .. })), "{:?}", top(s));
    step(s, Step::Yes);
}

fn round_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.first = Seat(first);
    s.active = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
}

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
    drive_until(s, |s| {
        matches!(top(s), Frame::TealPick { p: q, .. } if q.0 == p) || matches!(top(s), Frame::YellowPick { p: q, .. } if q.0 == p)
    });
    step(s, Step::Slot(h, c));
}

// ---- hummingbird helpers ---------------------------------------------------

fn hid(name: &str) -> u8 {
    HUMMINGBIRDS.iter().position(|h| h.name == name).unwrap_or_else(|| panic!("no hummingbird {name}")) as u8
}

/// Take hummingbird `id` out of wherever it is (it goes nowhere).
fn hum_detach(s: &mut GameState, id: u8) {
    let b = 1u64 << id;
    s.hum_deck &= !b;
    s.hum_discard &= !b;
    for k in 0..5 {
        s.garden[k] &= !b;
    }
    s.hum_h[id as usize] = 0;
    for p in 0..MAX_PLAYERS {
        for h in 0..3 {
            if s.players[p].hum[h] == id {
                s.players[p].hum[h] = NO_HUM;
            }
        }
    }
}

/// Every hummingbird back in the deck: empty spaces, empty garden.
fn clear_hums(s: &mut GameState) {
    for id in 0..HUMMINGBIRDS.len() as u8 {
        hum_detach(s, id);
        s.hum_deck |= 1 << id;
    }
}

fn set_hum(s: &mut GameState, p: u8, h: Habitat, name: &str) {
    let id = hid(name);
    hum_detach(s, id);
    s.players[p as usize].hum[h as usize] = id;
}

/// Garden space `k` holds `names`, bottom to top.
fn set_garden(s: &mut GameState, k: usize, names: &[&str]) {
    for (i, n) in names.iter().enumerate() {
        let id = hid(n);
        hum_detach(s, id);
        s.garden[k] |= 1 << id;
        s.hum_h[id as usize] = i as u8 + 1;
    }
}

fn has_hum(s: &GameState, p: u8, h: Habitat) -> Option<&'static str> {
    let x = s.players[p as usize].hum[h as usize];
    (x != NO_HUM).then(|| HUMMINGBIRDS[x as usize].name)
}

fn is_hum(s: &GameState) -> bool {
    matches!(top(s), Frame::Hum(_))
}

// Hummingbirds used below, by group and benefit (hummingbirds.json):
// bee: Amethyst Woodstar (nectar), Bee Hummingbird (egg), Blue-Tufted
// Starthroat (advance); brilliant: Sword-Billed Hummingbird (card), Long-Tailed
// Sylph (row); emerald: Cinnamon Hummingbird (row), Snowcap (card); mango:
// Black-Eared Fairy (nectar), Sparkling Violetear (egg); topaz: Crimson Topaz
// (egg), Saw-Billed Hermit (nectar).

// ---------------------------------------------------------------------------
// §AM-6.1 hummingbirds
// ---------------------------------------------------------------------------

/// §AM-6.1 Blue-Grey Tanager: attract 1 hummingbird, to any row; Altamira
/// Oriole: to another row than its own. The benefit follows (§AM-2.3).
#[test]
fn attract_powers() {
    let (mut s, p, _) = at_offer("Blue-Grey Tanager", 1);
    set_garden(&mut s, 0, &["Amethyst Woodstar"]);
    activate(&mut s, Habitat::Forest);
    assert!(matches!(top(&s), Frame::Hum(HFrame::Pick { .. })), "{:?}", top(&s));
    assert_eq!(steps(&s), vec![Step::Habitat(Habitat::Forest), Step::Habitat(Habitat::Grassland), Step::Habitat(Habitat::Wetland)]);
    step(&mut s, Step::Habitat(Habitat::Wetland));
    assert_eq!(steps(&s), vec![Step::Garden(0), Step::Deck]);
    let n0 = food(&s, p)[Food::Nectar as usize];
    step(&mut s, Step::Garden(0));
    assert_eq!(has_hum(&s, p, Habitat::Wetland), Some("Amethyst Woodstar"));
    assert_eq!(food(&s, p)[Food::Nectar as usize], n0 + 1, "the nectar benefit");

    let mut s = americas(1);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Altamira Oriole", 0);
    activate(&mut s, Habitat::Grassland);
    assert_eq!(steps(&s), vec![Step::Habitat(Habitat::Forest), Step::Habitat(Habitat::Wetland)], "another row");
    step(&mut s, Step::Habitat(Habitat::Forest));
    step(&mut s, Step::Deck);
    force(&mut s, Outcome::Hum(hid("Bee Hummingbird")));
    assert_eq!(has_hum(&s, p, Habitat::Forest), Some("Bee Hummingbird"));
    // The egg benefit: lay 1 egg on any bird (the Oriole).
    assert!(matches!(top(&s), Frame::Power(PFrame::LayNest { .. })));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(slot(&s, p, Habitat::Grassland, 0).eggs, 1);
}

/// §AM-6.1 Blue-and-Yellow Macaw (tuck to attract), Scarlet Macaw (tuck to
/// return), Strange-Tailed Tyrant (tuck to return this row's hummingbird).
#[test]
fn tuck_for_hummingbirds() {
    let (mut s, p, _) = at_offer("Blue-and-Yellow Macaw", 2);
    set_hand(&mut s, p, &["Mallard"]);
    set_garden(&mut s, 2, &["Snowcap"]);
    activate(&mut s, Habitat::Forest);
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(slot(&s, p, Habitat::Forest, 0).tucked, 1);
    step(&mut s, Step::Habitat(Habitat::Grassland));
    step(&mut s, Step::Garden(2));
    assert_eq!(has_hum(&s, p, Habitat::Grassland), Some("Snowcap"));
    assert!(matches!(top(&s), Frame::DrawCards { .. }), "the card benefit");

    let (mut s, p, _) = at_offer("Scarlet Macaw", 2);
    set_hand(&mut s, p, &["Mallard"]);
    assert!(!offered(&mut s, Habitat::Forest), "nothing to return");
    let (mut s, p, _) = at_offer("Scarlet Macaw", 2);
    set_hand(&mut s, p, &["Mallard"]);
    set_hum(&mut s, p, Habitat::Wetland, "Crimson Topaz");
    activate(&mut s, Habitat::Forest);
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(steps(&s), vec![Step::Habitat(Habitat::Wetland)]);
    step(&mut s, Step::Habitat(Habitat::Wetland));
    assert!(matches!(top(&s), Frame::Hum(HFrame::Return { .. })), "{:?}", top(&s));
    // An empty garden: only its first space is offered ([DECISION] M8).
    assert_eq!(steps(&s), vec![Step::Garden(0)]);
    step(&mut s, Step::Garden(0));
    assert_eq!(has_hum(&s, p, Habitat::Wetland), None);
    assert_eq!(s.players[p as usize].track[4], 1, "topaz moved up");

    let mut s = americas(2);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Strange-Tailed Tyrant", 0);
    set_hand(&mut s, p, &["Mallard"]);
    set_hum(&mut s, p, Habitat::Grassland, "Crimson Topaz");
    assert!(!offered(&mut s, Habitat::Wetland), "no hummingbird in its row");
    let mut s = americas(2);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Strange-Tailed Tyrant", 0);
    set_hand(&mut s, p, &["Mallard"]);
    set_hum(&mut s, p, Habitat::Wetland, "Sparkling Violetear");
    activate(&mut s, Habitat::Wetland);
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Habitat(Habitat::Wetland));
    step(&mut s, Step::Garden(0));
    assert_eq!(s.players[p as usize].track[3], 1, "mango");
}

/// §AM-6.1 Bananaquit ([forest]), Clay-Colored Thrush ([wetland]): return it.
#[test]
fn return_if_there() {
    for (name, h) in [("Bananaquit", Habitat::Forest), ("Clay-Colored Thrush", Habitat::Wetland)] {
        let (mut s, p, bh) = at_offer(name, 3);
        set_hum(&mut s, p, h, "Long-Tailed Sylph");
        activate(&mut s, bh);
        assert_eq!(steps(&s), vec![Step::Habitat(h)], "{name}");
        step(&mut s, Step::Habitat(h));
        assert!(matches!(top(&s), Frame::Hum(HFrame::Return { h: x, .. }) if x == h), "{name}: {:?}", top(&s));
        step(&mut s, Step::Garden(0));
        assert_eq!(s.players[p as usize].track[1], 1, "{name}: brilliant");
    }
}

/// §AM-6.1 the group powers: Golden-Headed Manakin, Orange-Breasted Bunting,
/// Resplendent Quetzal, Tropical Parula, Vermilion Flycatcher. Attract from
/// the garden only ([DECISION] M9), or return, a hummingbird of the groups.
#[test]
fn group_powers() {
    for (name, ok, bad, others) in [
        ("Golden-Headed Manakin", "Snowcap", "Amethyst Woodstar", ["Amethyst Woodstar", "Sword-Billed Hummingbird", "Crimson Topaz"]),
        ("Orange-Breasted Bunting", "Black-Eared Fairy", "Snowcap", ["Amethyst Woodstar", "Sword-Billed Hummingbird", "Snowcap"]),
        ("Resplendent Quetzal", "Sword-Billed Hummingbird", "Crimson Topaz", ["Amethyst Woodstar", "Black-Eared Fairy", "Crimson Topaz"]),
        ("Tropical Parula", "Crimson Topaz", "Snowcap", ["Sword-Billed Hummingbird", "Snowcap", "Black-Eared Fairy"]),
        ("Vermilion Flycatcher", "Amethyst Woodstar", "Black-Eared Fairy", ["Snowcap", "Black-Eared Fairy", "Crimson Topaz"]),
    ] {
        // Full spaces with other groups: nothing to attract into or return.
        let (mut s, p, h) = at_offer(name, 4);
        for (k, x) in HABITATS.iter().zip(others) {
            set_hum(&mut s, p, *k, x);
        }
        assert!(!offered(&mut s, h), "{name}: nothing of its groups");
        // Empty spaces: only the top of its groups, never the deck.
        let (mut s, p, h) = at_offer(name, 4);
        set_garden(&mut s, 0, &[bad]);
        set_garden(&mut s, 1, &[ok]);
        activate(&mut s, h);
        step(&mut s, Step::Habitat(Habitat::Wetland));
        assert_eq!(steps(&s), vec![Step::Garden(1)], "{name}");
        step(&mut s, Step::Garden(1));
        assert_eq!(has_hum(&s, p, Habitat::Wetland), Some(ok));
    }
}

/// §AM-6.1 Common Pauraque (white, offered), Screaming Piha, Turquoise-Browed
/// Motmot: all players, from the player of the owner's choice; each may decline.
#[test]
fn all_players_hummingbirds() {
    let mut s = americas(5);
    let p = s.active.0;
    let q = seat_after(&s, p);
    set_garden(&mut s, 0, &["Snowcap", "Crimson Topaz"]);
    play(&mut s, p, "Common Pauraque", Habitat::Forest);
    accept_white(&mut s);
    assert!(matches!(top(&s), Frame::Power(PFrame::ChooseFirst { .. })));
    step(&mut s, Step::Seat(Seat(q)));
    // q first: attract into any of its empty spaces, or decline.
    assert!(matches!(top(&s), Frame::Hum(HFrame::Pick { p: x, decline: true, .. }) if x.0 == q));
    step(&mut s, Step::Habitat(Habitat::Forest));
    step(&mut s, Step::Garden(0));
    assert_eq!(has_hum(&s, q, Habitat::Forest), Some("Crimson Topaz"));
    // The covered Snowcap is now the top for the next player.
    drive_until(&mut s, |s| matches!(top(s), Frame::Hum(HFrame::Pick { p: x, .. }) if x.0 == p));
    step(&mut s, Step::Habitat(Habitat::Forest));
    assert_eq!(steps(&s)[0], Step::Garden(0));

    let (mut s, p, h) = at_offer("Turquoise-Browed Motmot", 5);
    set_hum(&mut s, p, Habitat::Grassland, "Snowcap");
    activate(&mut s, h);
    step(&mut s, Step::Seat(Seat(p)));
    step(&mut s, Step::Habitat(Habitat::Grassland));
    step(&mut s, Step::Garden(0));
    assert_eq!(s.players[p as usize].track[2], 1);

    let (mut s, p, h) = at_offer("Screaming Piha", 5);
    set_hum(&mut s, p, Habitat::Grassland, "Snowcap");
    activate(&mut s, h);
    step(&mut s, Step::Seat(Seat(p)));
    // A hummingbird action: return from the grassland, or attract elsewhere.
    assert_eq!(steps(&s), vec![Step::Habitat(Habitat::Forest), Step::Habitat(Habitat::Grassland), Step::Habitat(Habitat::Wetland), Step::Stop]);
}

/// §AM-6.1 Verdin: discard 1 [invertebrate] for 1 hummingbird action.
#[test]
fn verdin() {
    let (mut s, p, h) = at_offer("Verdin", 6);
    s.players[p as usize].food = [0; N_FOOD];
    assert!(!offered(&mut s, h));
    let (mut s, p, h) = at_offer("Verdin", 6);
    s.players[p as usize].food = [1, 0, 0, 0, 0, 0];
    activate(&mut s, h);
    assert_eq!(food(&s, p)[0], 0);
    assert!(matches!(top(&s), Frame::Hum(HFrame::Pick { decline: false, .. })));
}

/// §AM-6.1 / §AM-3.3 Crested Oropendola: a token down 1 space, then tuck 2
/// from the deck; moving down triggers nothing.
#[test]
fn crested_oropendola() {
    let (mut s, p, h) = at_offer("Crested Oropendola", 7);
    assert!(!offered(&mut s, h), "every token on START");
    let (mut s, p2, h) = at_offer("Crested Oropendola", 7);
    s.players[p2 as usize].track = [0, 2, 0, 0, 0];
    s.players[p2 as usize].track_max = [0, 2, 0, 0, 0];
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Group(1)]);
    step(&mut s, Step::Group(1));
    assert_eq!(s.players[p2 as usize].track[1], 1);
    assert_eq!(s.players[p2 as usize].track_max[1], 2, "the space reached stays reached (fix 17)");
    chances(&mut s);
    assert_eq!(slot(&s, p2, h, 0).tucked, 2);
    let _ = p;
}

/// §AM-6.1 Bat Falcon (predator): look at 2 hummingbirds; tuck 1 if its group
/// is on your mat (automatic, [DECISION] M10); the rest are discarded.
#[test]
fn bat_falcon() {
    let (mut s, p, h) = at_offer("Bat Falcon", 8);
    set_hum(&mut s, p, Habitat::Grassland, "Snowcap"); // emerald
    activate(&mut s, h);
    force(&mut s, Outcome::Hum(hid("Crimson Topaz")));
    force(&mut s, Outcome::Hum(hid("Cinnamon Hummingbird"))); // emerald
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert_eq!(s.hum_tucked, 1 << hid("Cinnamon Hummingbird"));
    assert_eq!(s.hum_discard, 1 << hid("Crimson Topaz"));
    // No match: both discarded.
    let (mut s, p, h) = at_offer("Bat Falcon", 8);
    activate(&mut s, h);
    force(&mut s, Outcome::Hum(hid("Crimson Topaz")));
    force(&mut s, Outcome::Hum(hid("Snowcap")));
    assert_eq!(slot(&s, p, h, 0).tucked, 0);
    assert_eq!(s.hum_discard.count_ones(), 2);
}

/// §AM-6.1 Muscovy Duck (attract up to 2) and Andean Cock-of-the-Rock (return
/// up to 2) at round end; the second is optional ([DECISION] M40).
#[test]
fn teal_hummingbirds() {
    let mut s = americas(9);
    put(&mut s, 0, Habitat::Wetland, "Muscovy Duck", 0);
    put(&mut s, 0, Habitat::Forest, "Andean Cock-of-the-Rock", 0);
    set_garden(&mut s, 0, &["Black-Eared Fairy"]);
    set_garden(&mut s, 1, &["Saw-Billed Hermit"]);
    set_hum(&mut s, 0, Habitat::Grassland, "Amethyst Woodstar");
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Wetland, 0);
    assert!(matches!(top(&s), Frame::Hum(HFrame::Pick { mode: wingspan::hum::HumMode::Attract, decline: false, .. })));
    assert_eq!(steps(&s), vec![Step::Habitat(Habitat::Forest), Step::Habitat(Habitat::Wetland)], "only empty spaces");
    step(&mut s, Step::Habitat(Habitat::Forest));
    step(&mut s, Step::Garden(0));
    assert!(matches!(top(&s), Frame::Hum(HFrame::Pick { decline: true, .. })), "the second is optional");
    step(&mut s, Step::Habitat(Habitat::Wetland));
    step(&mut s, Step::Garden(1));
    assert_eq!(s.players[0].hums(), 3);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    step(&mut s, Step::Habitat(Habitat::Forest));
    step(&mut s, Step::Garden(0));
    assert!(matches!(top(&s), Frame::Hum(HFrame::Pick { decline: true, .. })));
    step(&mut s, Step::Stop);
    assert_eq!(s.players[0].hums(), 2);
    assert_eq!(s.players[0].track[3], 1, "the returned mango");
}

/// §AM-6.1 Antioquia Brushfinch: 1 bonus card per hummingbird; keep 1.
#[test]
fn antioquia_brushfinch() {
    let mut s = americas(10);
    let p = s.active.0;
    set_hum(&mut s, p, Habitat::Forest, "Snowcap");
    set_hum(&mut s, p, Habitat::Wetland, "Crimson Topaz");
    let b0 = s.players[p as usize].bonus.len();
    play(&mut s, p, "Antioquia Brushfinch", Habitat::Grassland);
    chances(&mut s);
    assert_eq!(s.bonus_limbo.len(), 2);
    let b = steps(&s)[0];
    step(&mut s, b);
    assert_eq!(s.players[p as usize].bonus.len(), b0 + 1);
}

// ---------------------------------------------------------------------------
// §AM-6.2 bonus cards
// ---------------------------------------------------------------------------

/// §AM-6.2 Black Rail, Horned Guan, Marsh Seedeater, Sun Parakeet (per nest,
/// star nests count); Brazilian Merganser, White-Browed Tit-Spinetail (per bird
/// in the habitat, hummingbirds count).
#[test]
fn bonus_per_count() {
    for (name, h, extra, expect) in [
        ("Black Rail", Habitat::Wetland, "Mallard", 3), // itself, Mallard, the star Kiskadee
        ("Horned Guan", Habitat::Forest, "Wild Turkey", 2), // itself + star
        ("Marsh Seedeater", Habitat::Grassland, "Blue-Gray Gnatcatcher", 3),
        ("Sun Parakeet", Habitat::Forest, "Mallard", 2),
        ("Brazilian Merganser", Habitat::Wetland, "Mallard", 4), // Mallard, Kiskadee, itself + hummingbird
        ("White-Browed Tit-Spinetail", Habitat::Forest, "Blue-Gray Gnatcatcher", 3), // Gnatcatcher, itself, hummingbird
    ] {
        let mut s = americas(11);
        let p = s.active.0;
        let eh = home(extra);
        put(&mut s, p, eh, extra, 2);
        put(&mut s, p, Habitat::Wetland, "Great Kiskadee", 0); // star nest
        set_hum(&mut s, p, h, "Snowcap");
        play(&mut s, p, name, h);
        chances(&mut s);
        assert_eq!(s.bonus_limbo.len(), expect, "{name}");
    }
}

/// §AM-6.2 Titicaca Grebe: draw players + 1; each player from you keeps 1, you
/// the last; offered, revealed ([DECISION] M18).
#[test]
fn titicaca_grebe() {
    let mut s = americas(12);
    let p = s.active.0;
    let q = seat_after(&s, p);
    let r = seat_before(&s, p);
    let before: Vec<u32> = (0..3).map(|x| s.players[x].bonus.len()).collect();
    play(&mut s, p, "Titicaca Grebe", Habitat::Wetland);
    accept_white(&mut s);
    chances(&mut s);
    assert_eq!(s.bonus_limbo.len(), 4);
    assert!((0..3).all(|x| s.players[x].bonus_seen.0 & s.bonus_limbo.0 == s.bonus_limbo.0), "revealed to all");
    for &x in &[p, q, r] {
        assert!(matches!(top(&s), Frame::Power(PFrame::BonusDraft { .. })));
        assert_eq!(engine::node(&s), Node::Decision(Seat(x)));
        let b = steps(&s)[0];
        step(&mut s, b);
    }
    assert!(s.bonus_limbo.is_empty());
    assert_eq!(s.players[p as usize].bonus.len(), before[p as usize] + 2);
    assert_eq!(s.players[q as usize].bonus.len(), before[q as usize] + 1);
}

// ---------------------------------------------------------------------------
// §AM-6.3 cards and tucking
// ---------------------------------------------------------------------------

/// §AM-6.3 Amazonian Parrotlet (teal): draw 2 from the deck; tuck either or both.
#[test]
fn amazonian_parrotlet() {
    let mut s = americas(13);
    put(&mut s, 0, Habitat::Forest, "Amazonian Parrotlet", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    draw_this(&mut s, "Mallard");
    draw_this(&mut s, "Wild Turkey");
    let h0 = s.players[0].hand.len();
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Stop);
    assert_eq!(slot(&s, 0, Habitat::Forest, 0).tucked, 1);
    assert_eq!(s.players[0].hand.len(), h0 + 1, "the other one is kept");
}

/// §AM-6.3 American Flamingo: tuck up to 2 from hand; then 1 [invertebrate].
#[test]
fn american_flamingo() {
    let (mut s, p, h) = at_offer("American Flamingo", 14);
    set_hand(&mut s, p, &["Mallard", "Wild Turkey", "Canvasback"]);
    activate(&mut s, h);
    let inv = food(&s, p)[0];
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Stop);
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert_eq!(food(&s, p)[0], inv + 1);
}

/// §AM-6.3 Hooded Siskin and Blue-Headed Parrot: a revealed card sorted by its
/// food cost ([DECISION] M30).
#[test]
fn deck_sort() {
    // Siskin: [seed] in the cost → tucked; else discarded for 1 [seed].
    let (mut s, p, h) = at_offer("Hooded Siskin", 15);
    activate(&mut s, h);
    draw_this(&mut s, "Wild Turkey"); // seed + fruit
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert!(s.tucked_public.contains(card("Wild Turkey")));
    let (mut s, p, h) = at_offer("Hooded Siskin", 15);
    activate(&mut s, h);
    let sd = food(&s, p)[1];
    draw_this(&mut s, "Belted Kingfisher"); // fish
    assert_eq!(food(&s, p)[1], sd + 1);
    assert!(s.discard.contains(card("Belted Kingfisher")));
    // Parrot: [seed] or [fruit] → discard and gain one (choose when both).
    let (mut s, p, h) = at_offer("Blue-Headed Parrot", 15);
    activate(&mut s, h);
    draw_this(&mut s, "Wild Turkey");
    assert_eq!(steps(&s), vec![Step::Food(Food::Seed), Step::Food(Food::Fruit)]);
    let fr = food(&s, p)[3];
    step(&mut s, Step::Food(Food::Fruit));
    assert_eq!(food(&s, p)[3], fr + 1);
    let (mut s, p, h) = at_offer("Blue-Headed Parrot", 15);
    activate(&mut s, h);
    draw_this(&mut s, "Belted Kingfisher");
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
}

/// §AM-6.3 Brazilian Teal (right) / Chiloé Wigeon (left): a neighbour with 2+ cards.
#[test]
fn neighbour_cards() {
    for (name, left) in [("Brazilian Teal", false), ("Chiloé Wigeon", true)] {
        let (mut s, p, h) = at_offer(name, 16);
        let q = if left { seat_after(&s, p) } else { seat_before(&s, p) };
        set_hand(&mut s, q, &["Mallard"]);
        assert!(!offered(&mut s, h), "{name}: 1 card");
        let (mut s, p, h) = at_offer(name, 16);
        let q = if left { seat_after(&s, p) } else { seat_before(&s, p) };
        let other = if left { seat_before(&s, p) } else { seat_after(&s, p) };
        set_hand(&mut s, other, &["Canvasback"]);
        set_hand(&mut s, q, &["Mallard", "Wild Turkey"]);
        activate(&mut s, h);
        assert!(matches!(top(&s), Frame::DrawCards { left: 1, .. }), "{name}");
    }
}

/// §AM-6.3 Great-Tailed Grackle: 1 from the deck or up to 3 from hand.
#[test]
fn great_tailed_grackle() {
    let (mut s, p, h) = at_offer("Great-Tailed Grackle", 17);
    set_hand(&mut s, p, &["Mallard", "Wild Turkey"]);
    activate(&mut s, h);
    assert!(steps(&s).contains(&Step::Deck));
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Card(card("Wild Turkey")));
    assert_eq!(slot(&s, p, h, 0).tucked, 2);
    let (mut s, p, h) = at_offer("Great-Tailed Grackle", 17);
    activate(&mut s, h);
    step(&mut s, Step::Deck);
    chances(&mut s);
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
}

/// §AM-6.3 Inca Tern: discard up to 3 to draw that many.
#[test]
fn inca_tern() {
    let (mut s, p, h) = at_offer("Inca Tern", 18);
    set_hand(&mut s, p, &["Mallard", "Wild Turkey", "Canvasback", "Wood Duck"]);
    activate(&mut s, h);
    // In ascending id (discards commute).
    step(&mut s, Step::Card(card("Canvasback")));
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Stop);
    assert!(matches!(top(&s), Frame::DrawCards { left: 2, .. }));
    assert!(s.discard.contains(card("Mallard")));
}

/// §AM-6.3 Scarlet Ibis: may reset the tray; tuck 1 from hand to draw 1.
#[test]
fn scarlet_ibis() {
    let (mut s, p, h) = at_offer("Scarlet Ibis", 19);
    set_hand(&mut s, p, &["Mallard"]);
    let tray = s.tray;
    activate(&mut s, h);
    assert!(matches!(top(&s), Frame::Power(PFrame::IbisPrep { .. })));
    step(&mut s, Step::Yes);
    chances(&mut s);
    assert!(tray.iter().all(|&c| c == NO_BIRD || s.discard.contains(CardId(c))), "the old tray is discarded");
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert!(matches!(top(&s), Frame::DrawCards { left: 1, .. }));
}

/// §AM-6.3 Snowy Albatross: the tray card with the largest wingspan.
#[test]
fn snowy_albatross() {
    let (mut s, p, h) = at_offer("Snowy Albatross", 20);
    for (k, n) in ["Mallard", "Wild Turkey", "Blue-Gray Gnatcatcher"].iter().enumerate() {
        let c = card(n);
        detach(&mut s, c);
        s.tray[k] = c.0;
    }
    activate(&mut s, h);
    // Wild Turkey 135 cm > Mallard 89 cm.
    assert_eq!(steps(&s), vec![Step::Card(card("Wild Turkey"))]);
    step(&mut s, Step::Card(card("Wild Turkey")));
    assert!(s.players[p as usize].hand.contains(card("Wild Turkey")));
}

/// §AM-6.3 Southern Rough-Winged Swallow ([invertebrate]), Western Rockhopper
/// Penguin ([fish]): discard 1 to draw 2; tuck either or both.
#[test]
fn food_draw2_tuck() {
    for (name, f) in [("Southern Rough-Winged Swallow", Food::Invertebrate), ("Western Rockhopper Penguin", Food::Fish)] {
        let (mut s, p, h) = at_offer(name, 21);
        s.players[p as usize].food = [0; N_FOOD];
        assert!(!offered(&mut s, h), "{name}");
        let (mut s, p, h) = at_offer(name, 21);
        s.players[p as usize].food = [0; N_FOOD];
        s.players[p as usize].food[f as usize] = 1;
        activate(&mut s, h);
        assert_eq!(food(&s, p)[f as usize], 0);
        step(&mut s, Step::Deck);
        draw_this(&mut s, "Mallard");
        step(&mut s, Step::Deck);
        draw_this(&mut s, "Wild Turkey");
        step(&mut s, Step::Card(card("Mallard")));
        step(&mut s, Step::Card(card("Wild Turkey")));
        assert_eq!(slot(&s, p, h, 0).tucked, 2, "{name}");
    }
}

/// §AM-6.3 Southern Screamer ([DECISION] M16): tuck from hand, or discard a
/// tucked card to draw 3.
#[test]
fn southern_screamer() {
    let (mut s, p, h) = at_offer("Southern Screamer", 22);
    set_hand(&mut s, p, &["Mallard"]);
    let c = card("Canvasback");
    detach(&mut s, c);
    s.tucked.insert(c);
    s.players[p as usize].mat[h as usize][0].tucked = 1;
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Card(card("Mallard")), Step::Yes]);
    step(&mut s, Step::Yes);
    assert_eq!(slot(&s, p, h, 0).tucked, 0);
    assert_eq!(s.tucked_lost, 1);
    assert!(matches!(top(&s), Frame::DrawCards { left: 3, .. }));
}

/// §AM-6.3 Sungrebe: 1 egg for 1 card; 1 more egg for 2 more.
#[test]
fn sungrebe() {
    let (mut s, p, h) = at_offer("Sungrebe", 23);
    s.players[p as usize].mat[h as usize][0].eggs = 2;
    activate(&mut s, h);
    step(&mut s, Step::Slot(h, 0));
    assert!(matches!(top(&s), Frame::DrawCards { left: 1, .. }));
    step(&mut s, Step::Deck);
    chances(&mut s);
    assert!(matches!(top(&s), Frame::Power(PFrame::EggDraw { stage: 1, .. })));
    step(&mut s, Step::Slot(h, 0));
    assert!(matches!(top(&s), Frame::DrawCards { left: 2, .. }));
    assert_eq!(slot(&s, p, h, 0).eggs, 0);
}

/// §AM-6.3 Sunbittern (teal): every player draws 4 and keeps 1; the owner may
/// tuck 1 of the rest.
#[test]
fn sunbittern() {
    let mut s = americas(24);
    put(&mut s, 0, Habitat::Wetland, "Sunbittern", 0);
    let hands: Vec<u32> = (0..3).map(|q| s.players[q].hand.len()).collect();
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Wetland, 0);
    chances(&mut s);
    assert!(matches!(top(&s), Frame::Power(PFrame::DrawnKeepN { .. })));
    let c = steps(&s)[0];
    step(&mut s, c);
    assert!(matches!(top(&s), Frame::Power(PFrame::DrawnTuckOpt { .. })));
    let c = steps(&s)[0];
    step(&mut s, c);
    assert_eq!(slot(&s, 0, Habitat::Wetland, 0).tucked, 1);
    for q in [1usize, 2] {
        chances(&mut s);
        assert_eq!(engine::node(&s), Node::Decision(Seat(q as u8)));
        let c = steps(&s)[0];
        step(&mut s, c);
    }
    for q in 0..3 {
        assert_eq!(s.players[q].hand.len(), hands[q] + 1);
    }
}

/// §AM-6.3 Wattled Jacana: refill the tray; if you do, trade a hand card for
/// a tray card ([DECISION] M32).
#[test]
fn wattled_jacana() {
    let (mut s, p, h) = at_offer("Wattled Jacana", 25);
    assert!(!offered(&mut s, h), "a full tray: nothing to refill");
    let (mut s, p2, h) = at_offer("Wattled Jacana", 25);
    let _ = p;
    let gone = s.tray[0];
    s.tray[0] = NO_BIRD;
    s.discard.insert(CardId(gone));
    set_hand(&mut s, p2, &["Mallard"]);
    activate(&mut s, h);
    draw_this(&mut s, "Wild Turkey");
    assert_eq!(s.tray[0], card("Wild Turkey").0);
    step(&mut s, Step::Card(card("Wild Turkey")));
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(s.tray[0], card("Mallard").0);
    assert!(s.players[p2 as usize].hand.contains(card("Wild Turkey")));
}

/// §AM-6.3 White-Throated Magpie-Jay (teal): tuck behind adjacent birds, draw
/// 1 from the deck per tuck.
#[test]
fn white_throated_magpie_jay() {
    let mut s = americas(26);
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 0);
    put(&mut s, 0, Habitat::Forest, "White-Throated Magpie-Jay", 0);
    put(&mut s, 0, Habitat::Grassland, "Mallard", 0);
    put(&mut s, 0, Habitat::Grassland, "Canvasback", 0); // below the Jay
    set_hand(&mut s, 0, &["Wood Duck", "Belted Kingfisher"]);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 1);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 0), Step::Slot(Habitat::Grassland, 1)]);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    let c = steps(&s)[0];
    step(&mut s, c);
    step(&mut s, Step::Slot(Habitat::Grassland, 1));
    let c = steps(&s)[0];
    step(&mut s, c);
    assert_eq!(slot(&s, 0, Habitat::Forest, 0).tucked + slot(&s, 0, Habitat::Grassland, 1).tucked, 2);
    step(&mut s, Step::Stop);
    assert!(matches!(top(&s), Frame::DrawDeck { dest: DrawDest::Hand(_) }));
}

/// §AM-6.3 Yellow Warbler: others draw 2, keep 1, give 1; you draw 2 and keep 2.
#[test]
fn yellow_warbler() {
    let mut s = americas(27);
    let p = s.active.0;
    let q = seat_after(&s, p);
    let r = seat_before(&s, p);
    let hq = s.players[q as usize].hand.len();
    play(&mut s, p, "Yellow Warbler", Habitat::Wetland);
    let hp = s.players[p as usize].hand.len();
    accept_white(&mut s);
    draw_this(&mut s, "Mallard");
    draw_this(&mut s, "Wild Turkey");
    assert_eq!(engine::node(&s), Node::Decision(Seat(q)));
    step(&mut s, Step::Card(card("Mallard")));
    assert!(s.gift.contains(card("Wild Turkey")));
    assert!(s.players[q as usize].seen.contains(card("Wild Turkey")), "the giver knows it");
    draw_this(&mut s, "Canvasback");
    draw_this(&mut s, "Wood Duck");
    assert_eq!(engine::node(&s), Node::Decision(Seat(r)));
    step(&mut s, Step::Card(card("Canvasback")));
    draw_this(&mut s, "Belted Kingfisher");
    draw_this(&mut s, "Blue-Gray Gnatcatcher");
    // Keep 2 of the 4, in ascending id.
    step(&mut s, Step::Card(card("Belted Kingfisher")));
    step(&mut s, Step::Card(card("Wild Turkey")));
    assert_eq!(s.players[p as usize].hand.len(), hp + 2);
    assert_eq!(s.players[q as usize].hand.len(), hq + 1);
    assert!(s.discard.contains(card("Wood Duck")) && s.discard.contains(card("Blue-Gray Gnatcatcher")));
    assert!(s.gift.is_empty());
}

// ---------------------------------------------------------------------------
// §AM-6.4 food and caching
// ---------------------------------------------------------------------------

/// §AM-6.4 Amazon Kingfisher, Boat-Billed Heron (teal), Roadside Hawk (teal):
/// reset, cache every die of the foods.
#[test]
fn reset_cache_all() {
    let (mut s, p, h) = at_offer("Amazon Kingfisher", 28);
    activate(&mut s, h);
    force(&mut s, Outcome::Dice([0, 1, 3, 0, 1, 0, 0, 0]));
    assert_eq!(cached(&s, p, h, 0, Food::Fish), 3);
    assert_eq!(s.feeder_count(), 2);
    for (name, f, g) in [("Boat-Billed Heron", Food::Invertebrate, Food::Fish), ("Roadside Hawk", Food::Invertebrate, Food::Rodent)] {
        let mut s = americas(28);
        let h = if name == "Boat-Billed Heron" { Habitat::Wetland } else { Habitat::Forest };
        put(&mut s, 0, h, name, 0);
        round_end(&mut s, 0);
        teal_slot(&mut s, 0, h, 0);
        // inv/seed counts as [invertebrate].
        force(&mut s, Outcome::Dice([1, 1, 1, 0, 1, 1, 0, 0]));
        assert_eq!(cached(&s, 0, h, 0, f), 2, "{name}");
        assert_eq!(cached(&s, 0, h, 0, g), 1, "{name}");
    }
}

/// §AM-6.4 Cocoi Heron, Jabiru, Little Blue Heron, Rufescent Tiger-Heron,
/// Spectacled Owl: reset, cache 1 of the foods from the feeder.
#[test]
fn reset_cache_one() {
    for (name, f) in [
        ("Cocoi Heron", Food::Rodent),
        ("Jabiru", Food::Fish),
        ("Little Blue Heron", Food::Invertebrate),
        ("Rufescent Tiger-Heron", Food::Rodent),
        ("Spectacled Owl", Food::Rodent),
    ] {
        let (mut s, p, h) = at_offer(name, 29);
        activate(&mut s, h);
        force(&mut s, Outcome::Dice([1, 1, 1, 0, 1, 1, 0, 0]));
        let face = FACES.into_iter().find(|x| x.foods().0 == f && x.foods().1.is_none()).unwrap();
        assert!(steps(&s).contains(&Step::Die(face, f)), "{name}: {:?}", steps(&s));
        step(&mut s, Step::Die(face, f));
        assert_eq!(cached(&s, p, h, 0, f), 1, "{name}");
    }
}

/// §AM-6.4 Savanna Hawk: cache 1 [invertebrate]/[rodent]; all players gain 1 of it.
#[test]
fn savanna_hawk() {
    let (mut s, p, h) = at_offer("Savanna Hawk", 30);
    activate(&mut s, h);
    force(&mut s, Outcome::Dice([0, 1, 1, 1, 2, 0, 0, 0]));
    let before: Vec<u8> = (0..3).map(|q| s.players[q].food[4]).collect();
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 1);
    for q in 0..3 {
        assert_eq!(s.players[q].food[4], before[q] + 1);
    }
}

/// §AM-6.4 Harpy Eagle: cache 1 [rodent] (a predator success).
#[test]
fn harpy_eagle() {
    let (mut s, p, h) = at_offer("Harpy Eagle", 31);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Black Vulture", 0);
    activate(&mut s, h);
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 1);
    drive_until(&mut s, |s| matches!(top(s), Frame::Power(PFrame::OfferPink { .. })));
}

/// §AM-6.4 Red-Legged Seriema: discard 1 [seed]; reset; gain all [seed],
/// cache all [rodent].
#[test]
fn red_legged_seriema() {
    let (mut s, p, h) = at_offer("Red-Legged Seriema", 32);
    s.players[p as usize].food = [0, 1, 0, 0, 0, 0];
    activate(&mut s, h);
    force(&mut s, Outcome::Dice([1, 1, 0, 0, 2, 1, 0, 0]));
    assert_eq!(food(&s, p)[1], 2, "the seed and the inv/seed die");
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 2);
    assert_eq!(s.feeder_count(), 1);
}

/// §AM-6.4 Great Potoo: may reset first; 1 [invertebrate] die.
#[test]
fn great_potoo() {
    let (mut s, p, h) = at_offer("Great Potoo", 33);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Yes, Step::No]);
    step(&mut s, Step::Yes);
    force(&mut s, Outcome::Dice([1, 1, 1, 1, 1, 0, 0, 0]));
    let inv = food(&s, p)[0];
    step(&mut s, Step::Die(Face::Invertebrate, Food::Invertebrate));
    assert_eq!(food(&s, p)[0], inv + 1);
}

/// §AM-6.4 Spotted Puffbird (1 [invertebrate]) and Squirrel Cuckoo (cache 1
/// food from your supply).
#[test]
fn puffbird_and_cuckoo() {
    let (mut s, p, h) = at_offer("Spotted Puffbird", 34);
    let inv = food(&s, p)[0];
    activate(&mut s, h);
    assert_eq!(food(&s, p)[0], inv + 1);
    let (mut s, p, h) = at_offer("Squirrel Cuckoo", 34);
    s.players[p as usize].food = [0, 0, 1, 0, 0, 0];
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Fish));
    assert_eq!(cached(&s, p, h, 0, Food::Fish), 1);
    assert_eq!(food(&s, p)[2], 0);
}

/// §AM-6.4 Great Curassow (players with fewer gain) and Oilbird (players
/// without it gain).
#[test]
fn curassow_and_oilbird() {
    let (mut s, p, h) = at_offer("Great Curassow", 35);
    let q = seat_after(&s, p);
    let r = seat_before(&s, p);
    s.players[p as usize].food = [0, 0, 1, 0, 0, 0];
    s.players[q as usize].food = [0, 0, 2, 0, 0, 0];
    s.players[r as usize].food = [0, 0, 0, 0, 0, 0];
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Fish));
    assert_eq!([food(&s, p)[2], food(&s, q)[2], food(&s, r)[2]], [2, 2, 1]);
    let (mut s, p, h) = at_offer("Oilbird", 35);
    let q = seat_after(&s, p);
    s.players[p as usize].food = [0; N_FOOD];
    s.players[q as usize].food = [0, 0, 0, 1, 0, 0];
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Fruit));
    assert_eq!(food(&s, p)[3], 1);
    assert_eq!(food(&s, q)[3], 1, "already had one");
}

/// §AM-6.4 Red-Billed Scythebill (a food no die shows, not nectar), Red-Headed
/// Barbet (a food in another player's supply).
#[test]
fn scythebill_and_barbet() {
    let (mut s, _, h) = at_offer("Red-Billed Scythebill", 36);
    set_feeder(&mut s, &[Face::Invertebrate, Face::Seed, Face::Fish, Face::Fish, Face::Fish]);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Fruit), Step::Food(Food::Rodent)]);
    let (mut s, p, h) = at_offer("Red-Headed Barbet", 36);
    for q in 0..3 {
        s.players[q].food = [0; N_FOOD];
    }
    s.players[seat_after(&s, p) as usize].food[Food::Nectar as usize] = 1;
    s.players[seat_before(&s, p) as usize].food[Food::Fish as usize] = 1;
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Food(Food::Fish), Step::Food(Food::Nectar)]);
}

/// §AM-6.4 Tropical Royal Flycatcher: give 1 [invertebrate], gain 2.
#[test]
fn tropical_royal_flycatcher() {
    let (mut s, p, h) = at_offer("Tropical Royal Flycatcher", 37);
    let q = seat_after(&s, p);
    s.players[p as usize].food = [1, 0, 0, 0, 0, 0];
    let qi = food(&s, q)[0];
    activate(&mut s, h);
    step(&mut s, Step::Seat(Seat(q)));
    assert_eq!(food(&s, p)[0], 2);
    assert_eq!(food(&s, q)[0], qi + 1);
}

/// §AM-6.4 Little Tinamou: all players may discard a [forest] egg for 1 food,
/// not [nectar].
#[test]
fn little_tinamou() {
    let (mut s, p, h) = at_offer("Little Tinamou", 38);
    s.players[p as usize].mat[0][0].eggs = 1;
    activate(&mut s, h);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert!(!steps(&s).contains(&Step::Food(Food::Nectar)));
    assert_eq!(steps(&s).len(), 5);
}

/// §AM-6.4 Limpkin (predator): discard a card with [invertebrate] in its cost
/// from the tray or hand; cache 1 [invertebrate].
#[test]
fn limpkin() {
    let (mut s, p, h) = at_offer("Limpkin", 39);
    set_hand(&mut s, p, &["Mallard"]); // inv / seed
    for k in 0..3 {
        let c = s.tray[k];
        if c != NO_BIRD {
            s.discard.insert(CardId(c));
            s.tray[k] = NO_BIRD;
        }
    }
    let wt = card("Wild Turkey");
    detach(&mut s, wt);
    s.tray[0] = wt.0;
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Card(card("Mallard"))]);
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(cached(&s, p, h, 0, Food::Invertebrate), 1);
    assert!(s.discard.contains(card("Mallard")));
}

/// §AM-6.4 Ferruginous Pygmy-Owl (predator): tuck a hand bird under 75 cm;
/// cache 1 [rodent] ([DECISION] M14/M17).
#[test]
fn ferruginous_pygmy_owl() {
    let (mut s, p, h) = at_offer("Ferruginous Pygmy-Owl", 40);
    set_hand(&mut s, p, &["Wild Turkey"]);
    assert!(!offered(&mut s, h));
    let (mut s, p, h) = at_offer("Ferruginous Pygmy-Owl", 40);
    set_hand(&mut s, p, &["Wild Turkey", "Blue-Gray Gnatcatcher"]);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Card(card("Blue-Gray Gnatcatcher"))]);
    step(&mut s, Step::Card(card("Blue-Gray Gnatcatcher")));
    assert_eq!(slot(&s, p, h, 0).tucked, 1);
    assert_eq!(cached(&s, p, h, 0, Food::Rodent), 1);
    assert!(s.tucked_public.contains(card("Blue-Gray Gnatcatcher")));
}

/// §AM-6.4 Keel-Billed Toucan, White-Tipped Dove (teal): 1 on each of up to 3
/// birds with the food in their cost ([DECISION] M13).
#[test]
fn teal_cache_on_cost() {
    let mut s = americas(41);
    put(&mut s, 0, Habitat::Forest, "Keel-Billed Toucan", 0); // fruit
    put(&mut s, 0, Habitat::Forest, "White-Tipped Dove", 0); // seed, fruit
    put(&mut s, 0, Habitat::Grassland, "Wild Turkey", 0); // seed, fruit
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0); // inv / seed
    put(&mut s, 0, Habitat::Wetland, "Belted Kingfisher", 0); // fish
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    let fruit: u8 = [(Habitat::Forest, 0), (Habitat::Forest, 1), (Habitat::Grassland, 0)].iter().map(|&(h, c)| cached(&s, 0, h, c, Food::Fruit)).sum();
    assert_eq!(fruit, 3);
    teal_slot(&mut s, 0, Habitat::Forest, 1);
    let seed: u8 = s.players[0].birds().map(|(_, _, sl)| sl.cached[Food::Seed as usize]).sum();
    assert_eq!(seed, 3, "White-Tipped Dove, Wild Turkey, Mallard");
}

/// §AM-6.4 / §AM-2.7 Rufous-Naped Wren (teal): per empty [forest] space (the
/// hummingbird space included), 1 [invertebrate]; cache any here.
#[test]
fn rufous_naped_wren() {
    let mut s = americas(42);
    put(&mut s, 0, Habitat::Forest, "Rufous-Naped Wren", 0);
    let inv = s.players[0].food[0];
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Forest, 0);
    // 4 empty mat spaces + the empty hummingbird space.
    assert_eq!(s.players[0].food[0], inv + 5);
    step(&mut s, Step::Food(Food::Invertebrate));
    step(&mut s, Step::Stop);
    assert_eq!(cached(&s, 0, Habitat::Forest, 0, Food::Invertebrate), 1);
}

// ---------------------------------------------------------------------------
// §AM-6.5 eggs
// ---------------------------------------------------------------------------

/// §AM-6.5 American Golden-Plover (a bird with no egg), Red-Breasted
/// Meadowlark (a card for an egg on any bird), Elegant Trogon (1
/// [invertebrate] for an egg here), Grassland Sparrow ([seed]s for eggs here),
/// Rufous-Collared Sparrow (a cached food for 2 eggs here).
#[test]
fn egg_powers() {
    let (mut s, p, h) = at_offer("American Golden-Plover", 43);
    put(&mut s, p, Habitat::Wetland, "Mallard", 1);
    put(&mut s, p, Habitat::Wetland, "Canvasback", 0);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0), Step::Slot(Habitat::Wetland, 1)]);

    let (mut s, p, h) = at_offer("Red-Breasted Meadowlark", 43);
    set_hand(&mut s, p, &["Mallard"]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Slot(h, 0));
    assert_eq!(slot(&s, p, h, 0).eggs, 1);

    let (mut s, p, h) = at_offer("Elegant Trogon", 43);
    s.players[p as usize].food = [1, 0, 0, 0, 0, 0];
    activate(&mut s, h);
    assert_eq!(slot(&s, p, h, 0).eggs, 1);
    assert_eq!(food(&s, p)[0], 0);

    let (mut s, p, h) = at_offer("Grassland Sparrow", 43);
    s.players[p as usize].food = [0, 2, 0, 0, 0, 0];
    activate(&mut s, h);
    step(&mut s, Step::Food(Food::Seed));
    step(&mut s, Step::Food(Food::Seed));
    if matches!(top(&s), Frame::Power(PFrame::DiscardEach { .. })) {
        step(&mut s, Step::Stop);
    }
    assert_eq!(slot(&s, p, h, 0).eggs, 2);

    let (mut s, p, h) = at_offer("Rufous-Collared Sparrow", 43);
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 0);
    s.players[p as usize].mat[0][0].cached[Food::Fish as usize] = 1;
    activate(&mut s, h);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!(slot(&s, p, h, 0).eggs, 2);
    assert_eq!(cached(&s, p, Habitat::Forest, 0, Food::Fish), 0);
}

/// §AM-6.5 Variable Seedeater: 1 [seed] for eggs left and right; 1 more for here.
#[test]
fn variable_seedeater() {
    let mut s = americas(44);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 0);
    put(&mut s, p, Habitat::Grassland, "Variable Seedeater", 0);
    put(&mut s, p, Habitat::Grassland, "Mallard", 0);
    s.players[p as usize].food = [0, 2, 0, 0, 0, 0];
    step(&mut s, EGGS);
    drive_until(&mut s, |s| matches!(top(s), Frame::OfferBrown { col: 1, .. }));
    step(&mut s, Step::Yes);
    assert_eq!(slot(&s, p, Habitat::Grassland, 0).eggs + slot(&s, p, Habitat::Grassland, 2).eggs, 2);
    step(&mut s, Step::Yes);
    assert_eq!(slot(&s, p, Habitat::Grassland, 1).eggs, 1);
    assert_eq!(food(&s, p)[1], 0);

    // Review fix 21: no neighbour room. Paying 1 [seed] for nothing and
    // then stopping is dominated by declining the power: using it pays both.
    let mut s = americas(44);
    let p = s.active.0;
    let lim = bird(card("Wild Turkey")).egg_limit;
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", lim);
    put(&mut s, p, Habitat::Grassland, "Variable Seedeater", 0);
    s.players[p as usize].food = [0, 2, 0, 0, 0, 0];
    step(&mut s, EGGS);
    drive_until(&mut s, |s| matches!(top(s), Frame::OfferBrown { col: 1, .. }));
    step(&mut s, Step::Yes);
    assert!(!matches!(top(&s), Frame::Power(PFrame::PayForEgg { .. })), "{:?}", top(&s));
    assert_eq!(slot(&s, p, Habitat::Grassland, 1).eggs, 1);
    assert_eq!(food(&s, p)[1], 0);
}

/// §AM-6.5 Firewood-Gatherer: move up to 3 eggs in or out.
#[test]
fn firewood_gatherer() {
    let (mut s, p, h) = at_offer("Firewood-Gatherer", 45);
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 3);
    activate(&mut s, h);
    // Only "in" is possible: the Gatherer has no egg.
    assert!(matches!(top(&s), Frame::Power(PFrame::FirewoodMove { into: true, .. })));
    let e0 = s.players[p as usize].total_eggs();
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    step(&mut s, Step::Stop);
    assert_eq!(slot(&s, p, h, 0).eggs, 2);
    assert_eq!(s.players[p as usize].total_eggs(), e0, "moved, not laid");
}

/// §AM-6.5 Greater Rhea, Orinoco Goose, Peruvian Sierra-Finch, Smooth-Billed
/// Ani: 1 egg with 1 adjacent bird of the nest, 2 with 3 (star counts).
#[test]
fn adjacent_nests() {
    for (name, n1, n2, n3) in [
        ("Greater Rhea", "Mallard", "Wild Turkey", "Canvasback"),
        ("Orinoco Goose", "Wood Duck", "Great Kiskadee", "Altamira Oriole"),
        ("Peruvian Sierra-Finch", "Blue-Gray Gnatcatcher", "Great Kiskadee", "Altamira Oriole"),
        ("Smooth-Billed Ani", "Great Kiskadee", "Altamira Oriole", "Bald Eagle"),
    ] {
        let mut s = americas(46);
        let p = s.active.0;
        // Forest above, grassland: [n2, bird], wetland below.
        put(&mut s, p, Habitat::Forest, "Blue Jay", 0);
        put(&mut s, p, Habitat::Forest, n1, 0);
        put(&mut s, p, Habitat::Grassland, n2, 0);
        put(&mut s, p, Habitat::Grassland, name, 0);
        put(&mut s, p, Habitat::Wetland, "Belted Kingfisher", 0);
        put(&mut s, p, Habitat::Wetland, n3, 0);
        step(&mut s, EGGS);
        drive_until(&mut s, |s| matches!(top(s), Frame::OfferBrown { col: 1, .. }));
        step(&mut s, Step::Yes);
        assert_eq!(slot(&s, p, Habitat::Grassland, 1).eggs, 2, "{name}");
    }
}

/// §AM-6.5 Monk Parakeet (white): 1 egg on each star-nest bird.
#[test]
fn monk_parakeet() {
    let mut s = americas(47);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Great Kiskadee", 0);
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 0);
    play(&mut s, p, "Monk Parakeet", Habitat::Grassland);
    assert_eq!(slot(&s, p, Habitat::Forest, 0).eggs, 1);
    assert_eq!(slot(&s, p, Habitat::Forest, 1).eggs, 0);
    assert_eq!(slot(&s, p, Habitat::Grassland, 0).eggs, 1, "itself (star)");
}

/// §AM-6.5 Least Seedsnipe (per [wetland] bird, hummingbirds count) and
/// Southern Lapwing (per empty [forest] space: egg or card, mixed).
#[test]
fn teal_eggs() {
    let mut s = americas(48);
    put(&mut s, 0, Habitat::Grassland, "Least Seedsnipe", 0);
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0);
    set_hum(&mut s, 0, Habitat::Wetland, "Snowcap");
    set_hum(&mut s, 0, Habitat::Forest, "Crimson Topaz");
    put(&mut s, 0, Habitat::Wetland, "Southern Lapwing", 0);
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 0);
    put(&mut s, 0, Habitat::Forest, "Blue Jay", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Grassland, 0);
    assert_eq!(slot(&s, 0, Habitat::Grassland, 0).eggs, 3, "Mallard, Lapwing, Snowcap");
    teal_slot(&mut s, 0, Habitat::Wetland, 1);
    // 3 empty mat spaces in the forest, its hummingbird space is full.
    assert!(matches!(top(&s), Frame::Power(PFrame::EggOrCard { left: 3, .. })));
    step(&mut s, Step::Yes);
    step(&mut s, Step::No);
    chances(&mut s);
    step(&mut s, Step::Yes);
    assert_eq!(slot(&s, 0, Habitat::Wetland, 1).eggs, 2);

    // Review fix 18: stopping early (G20200404). With room for a harmless
    // egg, Stop is dominated; with only cards left (they shrink the shared
    // deck, Q11), it is offered.
    let mut s = americas(48);
    put(&mut s, 0, Habitat::Wetland, "Southern Lapwing", 0);
    round_end(&mut s, 0);
    teal_slot(&mut s, 0, Habitat::Wetland, 0);
    assert!(matches!(top(&s), Frame::Power(PFrame::EggOrCard { .. })), "{:?}", top(&s));
    assert_eq!(steps(&s), vec![Step::Yes, Step::No]);
    let lim = bird(card("Southern Lapwing")).egg_limit;
    s.players[0].mat[Habitat::Wetland as usize][0].eggs = lim;
    assert_eq!(steps(&s), vec![Step::No, Step::Stop]);
    let hand = s.players[0].hand.len();
    step(&mut s, Step::Stop);
    assert!(!matches!(top(&s), Frame::Power(PFrame::EggOrCard { .. })));
    assert_eq!(s.players[0].hand.len(), hand);
}

/// §AM-6.5 game end: King Vulture ([rodent] in cost), Long-Wattled
/// Umbrellabird ([bowl]), Ocellated Turkey (no brown power), Spotted Nothura
/// (egg limit ≥ 5), Vampire Ground-Finch ([wild] in cost).
#[test]
fn game_end_eggs() {
    for (name, h, yes, no) in [
        ("King Vulture", Habitat::Forest, "Barn Owl", "Mallard"),
        ("Long-Wattled Umbrellabird", Habitat::Forest, "Blue-Gray Gnatcatcher", "Mallard"),
        ("Ocellated Turkey", Habitat::Forest, "Wild Turkey", "Blue Jay"),
        ("Spotted Nothura", Habitat::Grassland, "Wild Turkey", "Blue-Gray Gnatcatcher"),
        ("Vampire Ground-Finch", Habitat::Grassland, "Great Kiskadee", "Mallard"),
    ] {
        let mut s = americas(49);
        put(&mut s, 0, h, name, 0);
        put(&mut s, 0, Habitat::Wetland, yes, 0);
        put(&mut s, 0, Habitat::Wetland, no, 0);
        game_end(&mut s, 0);
        teal_slot(&mut s, 0, h, 0);
        assert_eq!(slot(&s, 0, Habitat::Wetland, 0).eggs, 1, "{name}");
        assert_eq!(slot(&s, 0, Habitat::Wetland, 1).eggs, 0, "{name}");
    }
}

// ---------------------------------------------------------------------------
// §AM-6.6–6.9 moving with the cube, copies, Hornero, column plays
// ---------------------------------------------------------------------------

/// §AM-6.6 Great Kiskadee, Lineated Woodpecker, Tropical Kingbird: move with
/// the cube; the new row's brown powers left of it activate; the cube moves;
/// the hummingbird action is taken in the new row ([DECISION] M19).
#[test]
fn move_with_cube() {
    for name in ["Great Kiskadee", "Lineated Woodpecker", "Tropical Kingbird"] {
        let mut s = americas(50);
        let p = s.active.0;
        put(&mut s, p, Habitat::Forest, "Blue Jay", 0); // not activated afterwards
        put(&mut s, p, Habitat::Forest, name, 0);
        put(&mut s, p, Habitat::Wetland, "Spotted Puffbird", 0); // brown (forest bird, test only)
        step(&mut s, FOOD);
        drive_until(&mut s, |s| matches!(top(s), Frame::OfferBrown { col: 1, .. }));
        step(&mut s, Step::Yes);
        step(&mut s, Step::Habitat(Habitat::Wetland));
        assert_eq!(slot(&s, p, Habitat::Wetland, 1).bird, card(name).0, "{name}");
        assert_eq!(s.players[p as usize].cubes_on, [0, 0, 0, 1], "{name}: the cube moved");
        // Puffbird (left of it in the wetland) is offered next, not Blue Jay.
        assert!(matches!(top(&s), Frame::OfferBrown { h: Habitat::Wetland, col: 0, .. }), "{name}: {:?}", top(&s));
        step(&mut s, Step::No);
        assert!(matches!(top(&s), Frame::Hum(HFrame::Attract { h: Habitat::Wetland, .. })), "{name}: {:?}", top(&s));
    }
}

/// §AM-6.7 Blue-Black Grassquit (another player's [grassland]), Nanday
/// Parakeet (tuck, then the right player's mat), Toco Toucan (white: any or all
/// browns of its row).
#[test]
fn copies() {
    let (mut s, p, h) = at_offer("Blue-Black Grassquit", 51);
    let q = seat_before(&s, p);
    put(&mut s, q, Habitat::Grassland, "Spotted Puffbird", 0);
    activate(&mut s, h);
    assert_eq!(steps(&s), vec![Step::Seat(Seat(q))]);
    step(&mut s, Step::Seat(Seat(q)));
    let inv = food(&s, p)[0];
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(food(&s, p)[0], inv + 1);

    let (mut s, p, h) = at_offer("Nanday Parakeet", 51);
    let r = seat_before(&s, p);
    put(&mut s, r, Habitat::Wetland, "Spotted Puffbird", 0);
    set_hand(&mut s, p, &["Mallard"]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Mallard")));
    let inv = food(&s, p)[0];
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    assert_eq!(food(&s, p)[0], inv + 1);

    let mut s = americas(51);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Spotted Puffbird", 1);
    put(&mut s, p, Habitat::Forest, "Harpy Eagle", 0);
    play(&mut s, p, "Toco Toucan", Habitat::Forest);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 0), Step::Slot(Habitat::Forest, 1), Step::Stop]);
    step(&mut s, Step::Slot(Habitat::Forest, 1));
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Forest, 0), Step::Stop]);
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!(cached(&s, p, Habitat::Forest, 1, Food::Rodent), 1);
}

/// §AM-6.8 Rufous Hornero: placeholder eggs on the first empty space of each
/// habitat, paid toward the next bird's egg cost there.
#[test]
fn rufous_hornero() {
    let mut s = americas(52);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 0);
    put(&mut s, p, Habitat::Wetland, "Mallard", 0);
    play(&mut s, p, "Rufous Hornero", Habitat::Grassland);
    let pl = &s.players[p as usize];
    assert_eq!(pl.hornero_at(Habitat::Forest), Some((1, 1)));
    assert_eq!(pl.hornero_at(Habitat::Grassland), Some((1, 1)));
    assert_eq!(pl.hornero_at(Habitat::Wetland), Some((1, 1)));
    assert_eq!(pl.total_eggs(), 0, "placeholders are not eggs");
    // A later turn: Blue Jay into the forest's column 1 costs no egg.
    while s.stack.pop().is_some() {}
    s.active = Seat(p);
    s.stack.push(Frame::TurnStart);
    engine::settle(&mut s);
    let jay = give(&mut s, p, "Blue Jay");
    afford(&mut s, p, "Blue Jay");
    step(&mut s, Step::Card(jay));
    step(&mut s, Step::Habitat(Habitat::Forest));
    assert!(matches!(top(&s), Frame::PlayFood { .. }), "no egg to pay: {:?}", top(&s));
    pay_through(&mut s, Habitat::Forest);
    assert_eq!(s.players[p as usize].hornero_at(Habitat::Forest), None);
}

/// §AM-6.9 Correndera Pipit, Red-Crested Cardinal, Ultramarine Grosbeak: play
/// another bird in this column, with no empty space to its left.
#[test]
fn play_in_column() {
    for name in ["Correndera Pipit", "Red-Crested Cardinal", "Ultramarine Grosbeak"] {
        let mut s = americas(53);
        let p = s.active.0;
        let h = home(name); // grassland or forest
        put(&mut s, p, h, "Wild Turkey", 2);
        put(&mut s, p, Habitat::Wetland, "Mallard", 0); // its next space is column 1
        play(&mut s, p, name, h);
        assert!(matches!(top(&s), Frame::PlayPick { src: PlaySrc::Column(1), .. }), "{name}: {:?}", top(&s));
        let c = give(&mut s, p, "Canvasback"); // wetland only
        afford(&mut s, p, "Canvasback");
        let w = give(&mut s, p, "Blue Jay"); // forest only: its forest is at column 0 or 2
        afford(&mut s, p, "Blue Jay");
        let ls = steps(&s);
        assert!(ls.contains(&Step::Card(c)), "{name}: {ls:?}");
        assert!(!ls.contains(&Step::Card(w)), "{name}: {ls:?}");
        step(&mut s, Step::Card(c));
        assert_eq!(steps(&s), vec![Step::Habitat(Habitat::Wetland)], "{name}");
    }
}

// ---------------------------------------------------------------------------
// §AM-6.10 pink powers
// ---------------------------------------------------------------------------

fn pink_offer(s: &GameState) -> bool {
    matches!(top(s), Frame::Power(PFrame::OfferPink { .. }))
}

/// §AM-6.10 resets: Ruddy Ground Dove, Barred Antshrike, Paradise Tanager,
/// Plain Chachalaca, Yellow-Headed Caracara (the foods right after the roll).
#[test]
fn reset_pinks() {
    let mut s = americas(54);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Grassland, "Ruddy Ground Dove", 0);
    put(&mut s, q, Habitat::Forest, "Barred Antshrike", 0);
    put(&mut s, q, Habitat::Forest, "Paradise Tanager", 0);
    put(&mut s, q, Habitat::Forest, "Plain Chachalaca", 0);
    put(&mut s, q, Habitat::Grassland, "Yellow-Headed Caracara", 0);
    set_feeder(&mut s, &[Face::Fish]);
    let f0 = food(&s, q);
    step(&mut s, FOOD);
    // The single die is uniform: reset first.
    step(&mut s, Step::Reset);
    force(&mut s, Outcome::Dice([0, 0, 1, 1, 1, 2, 0, 0])); // inv/seed x2, fish, fruit, rodent
    step(&mut s, Step::Die(Face::Fish, Food::Fish));
    drive_until(&mut s, |s| pink_offer(s));
    // Gains and the egg are automatic (Q11); the Caracara is offered.
    let f1 = food(&s, q);
    assert_eq!(f1[0], f0[0] + 1, "Antshrike: inv/seed shows [invertebrate]");
    assert_eq!(f1[1], f0[1] + 1, "Chachalaca");
    assert_eq!(f1[3], f0[3] + 1, "Paradise Tanager");
    assert_eq!(slot(&s, q, Habitat::Grassland, 0).eggs, 1, "Ruddy Ground Dove");
    let Frame::Power(PFrame::OfferPink { slot: sl, .. }) = top(&s) else { unreachable!() };
    let (h, c) = wingspan::power::slot_of(sl);
    assert_eq!(bird(CardId(s.players[q as usize].slot(h, c).bird)).name, "Yellow-Headed Caracara");
    step(&mut s, Step::Yes);
    assert_eq!(cached(&s, q, h, c, Food::Rodent), 1, "[rodent] preferred");
}

/// §AM-6.10 Andean Condor: another player tucks on their turn: draw 1 from the
/// deck at the end of that turn.
#[test]
fn andean_condor() {
    let (mut s, p, h) = at_offer("American Flamingo", 55);
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Grassland, "Andean Condor", 0);
    set_hand(&mut s, p, &["Mallard"]);
    let hq = s.players[q as usize].hand.len();
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Mallard")));
    step(&mut s, Step::Stop);
    assert_ne!(s.players[q as usize].eot_pink, 0, "used now, drawn at the end of the turn");
    drive_until(&mut s, |s| matches!(top(s), Frame::ChooseAction));
    assert_eq!(s.players[q as usize].hand.len(), hq + 1);
}

/// §AM-6.10 Blue-Footed Booby, Neotropic Cormorant, Shiny Cowbird: another
/// player's lay-eggs action.
#[test]
fn lay_action_pinks() {
    let mut s = americas(56);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Wetland, "Blue-Footed Booby", 0);
    put(&mut s, q, Habitat::Wetland, "Neotropic Cormorant", 0);
    put(&mut s, q, Habitat::Grassland, "Shiny Cowbird", 0);
    put(&mut s, q, Habitat::Grassland, "Wild Turkey", 0);
    set_hand(&mut s, q, &["Mallard"]);
    let fp = food(&s, p)[2];
    let fq = food(&s, q)[2];
    step(&mut s, EGGS);
    let mut n = 0;
    while {
        drive_until(&mut s, |s| pink_offer(s) || is_hum(s) || turn_over(s));
        pink_offer(&s)
    } {
        step(&mut s, Step::Yes);
        n += 1;
        if let Frame::Power(PFrame::TuckHand { .. }) = top(&s) {
            step(&mut s, Step::Card(card("Mallard")));
        } else if let Frame::Power(PFrame::LayWhere { .. }) = top(&s) {
            assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 1)]);
            step(&mut s, Step::Slot(Habitat::Grassland, 1));
        }
    }
    assert_eq!(n, 3);
    assert_eq!(slot(&s, q, Habitat::Wetland, 0).tucked, 1);
    assert_eq!(food(&s, p)[2], fp + 1, "the active player gains too");
    assert_eq!(food(&s, q)[2], fq + 2);
    assert_eq!(slot(&s, q, Habitat::Grassland, 1).eggs, 1);
}

/// §AM-6.10 Magnificent Frigatebird (draw-cards action: you both draw 1) and
/// Hoatzin (a bird with no brown power played: draw 1 at the end of the turn).
#[test]
fn frigatebird_and_hoatzin() {
    let mut s = americas(57);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Wetland, "Magnificent Frigatebird", 0);
    let (hp, hq) = (s.players[p as usize].hand.len(), s.players[q as usize].hand.len());
    step(&mut s, DRAW);
    drive_until(&mut s, |s| pink_offer(s));
    step(&mut s, Step::Yes);
    chances(&mut s);
    assert_eq!(s.players[q as usize].hand.len(), hq + 1);
    assert!(s.players[p as usize].hand.len() >= hp + 1);

    let mut s = americas(57);
    let p = s.active.0;
    let q = seat_after(&s, p);
    put(&mut s, q, Habitat::Forest, "Hoatzin", 0);
    let hq = s.players[q as usize].hand.len();
    play(&mut s, p, "Monk Parakeet", Habitat::Grassland); // white
    // Its draw comes at the end of the turn (the play ended it).
    drive_until(&mut s, |s| matches!(top(s), Frame::DrawCards { p: x, .. } if x.0 == q));
    step(&mut s, Step::Deck);
    chances(&mut s);
    assert_eq!(s.players[q as usize].hand.len(), hq + 1);
}

/// §AM-2.2 a hummingbird action follows every row action; §AM-2.4 returning
/// covers a garden hummingbird and moves up either column.
#[test]
fn row_action_hummingbird() {
    let mut s = americas(58);
    let p = s.active.0;
    set_hum(&mut s, p, Habitat::Grassland, "Snowcap");
    set_garden(&mut s, 0, &["Crimson Topaz"]);
    step(&mut s, EGGS);
    drive_until(&mut s, is_hum);
    // Mandatory ([DECISION] M4, revised).
    assert!(matches!(top(&s), Frame::Hum(HFrame::Return { h: Habitat::Grassland, decline: false, .. })));
    assert!(!steps(&s).contains(&Step::Stop));
    step(&mut s, Step::Garden(0));
    assert_eq!(steps(&s), vec![Step::Group(2), Step::Group(4)]);
    step(&mut s, Step::Group(4));
    assert_eq!(s.players[p as usize].track, [0, 0, 0, 0, 1]);
    let _ = HumDest::Garden(0);
}

/// [DECISION] O17/M26 loop guard: a Nanday Parakeet copied by a copy power
/// (here Blue-Black Grassquit) copies at the copier's depth, so its copy may
/// not copy another copy power (review fix 15).
#[test]
fn copied_nanday_cannot_copy_a_copy_power() {
    let (mut s, p, h) = at_offer("Blue-Black Grassquit", 53);
    let r = seat_before(&s, p);
    put(&mut s, r, Habitat::Grassland, "Nanday Parakeet", 0);
    put(&mut s, r, Habitat::Wetland, "Superb Lyrebird", 0);
    put(&mut s, r, Habitat::Wetland, "Spotted Puffbird", 0);
    set_hand(&mut s, p, &["Mallard"]);
    activate(&mut s, h);
    let seats = steps(&s);
    assert!(seats.contains(&Step::Seat(Seat(r))), "{seats:?}");
    step(&mut s, Step::Seat(Seat(r)));
    step(&mut s, Step::Slot(Habitat::Grassland, 0)); // the Parakeet
    assert!(matches!(top(&s), Frame::Power(PFrame::TuckHand { depth: 1, .. })), "{:?}", top(&s));
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Wetland, 1)], "not the Lyrebird");

    // Uncopied, the Parakeet may copy a copy power (O17: only copies of copies are barred).
    let (mut s, p, h) = at_offer("Nanday Parakeet", 53);
    let r = seat_before(&s, p);
    put(&mut s, r, Habitat::Wetland, "Superb Lyrebird", 0);
    put(&mut s, r, Habitat::Wetland, "Spotted Puffbird", 0);
    put(&mut s, r, Habitat::Forest, "Acorn Woodpecker", 0); // for the Lyrebird to copy
    set_hand(&mut s, p, &["Mallard"]);
    activate(&mut s, h);
    step(&mut s, Step::Card(card("Mallard")));
    assert!(steps(&s).contains(&Step::Slot(Habitat::Wetland, 0)), "{:?}", steps(&s));
}

/// Review fix 20, [DECISION] M42: Great Curassow / Oilbird give other players
/// food; with [nectar] in play and another player's unused Spangled Drongo,
/// the power may be declined (Q11, as O28). Otherwise as before.
#[test]
fn curassow_declinable_with_drongo() {
    for name in ["Great Curassow", "Oilbird"] {
        let (mut s, p, h) = at_offer(name, 35);
        assert!(s.cfg.foods().contains(&Food::Nectar), "Americas plays with nectar");
        activate(&mut s, h);
        assert!(!steps(&s).contains(&Step::Stop), "{name}: no Drongo, no decline");
        let (mut s, p2, h) = at_offer(name, 35);
        let q = seat_after(&s, p2);
        put(&mut s, q, Habitat::Forest, "Spangled Drongo", 0);
        activate(&mut s, h);
        assert!(steps(&s).contains(&Step::Stop), "{name}");
        let f = food(&s, q);
        step(&mut s, Step::Stop);
        assert_eq!(food(&s, q), f);
        let _ = p;
    }
}

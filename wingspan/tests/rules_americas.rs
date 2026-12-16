//! Rule-by-rule tests for the Americas expansion. Each test cites the
//! RULES-AMERICAS.md rule it checks as §AM-x.y; tools/status.py counts those
//! citations for the coverage bar.

mod common;
use common::*;
use rand::rngs::SmallRng;
use rand::SeedableRng;
use wingspan::data::{bird, track_icon, BonusFlag, Goal, PowerColor, Set, BIRDS, BONUS_CARDS, GOAL_TILES, HUMMINGBIRDS};
use wingspan::engine::{self, Node};
use wingspan::frame::{Frame, HumDest, Outcome, Step, N_STEP_IDS};
use wingspan::hum::HFrame;
use wingspan::ids::*;
use wingspan::power::{self, PFrame};
use wingspan::score;
use wingspan::state::*;
use wingspan::Config;

fn americas_cfg(sets: &[Set]) -> GameState {
    let mut v = vec![Set::Americas];
    v.extend_from_slice(sets);
    let mut s = to_first_turn_cfg(Config::with_sets(3, &v), 3);
    s.goals = [Goal::TotalBirds; 4];
    clear_hums(&mut s);
    s
}

fn americas(_seed: u64) -> GameState {
    americas_cfg(&[])
}

fn hid(name: &str) -> u8 {
    HUMMINGBIRDS.iter().position(|h| h.name == name).unwrap() as u8
}

fn bonus_id(name: &str) -> BonusId {
    BonusId(BONUS_CARDS.iter().position(|b| b.name == name).unwrap() as u8)
}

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

fn set_garden(s: &mut GameState, k: usize, names: &[&str]) {
    for (i, n) in names.iter().enumerate() {
        let id = hid(n);
        hum_detach(s, id);
        s.garden[k] |= 1 << id;
        s.hum_h[id as usize] = i as u8 + 1;
    }
}

#[allow(dead_code)]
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

fn is_hum(s: &GameState) -> bool {
    matches!(top(s), Frame::Hum(_))
}

fn round_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.first = Seat(first);
    s.active = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
}

// ---------------------------------------------------------------------------
// §AM-1 components and setup
// ---------------------------------------------------------------------------

/// §AM-1.1 a game option: the 111 birds and the hummingbirds join only with
/// the Americas bit. §AM-7.2 a game without it has no hummingbird at all.
#[test]
fn am_set_is_an_option() {
    let cfg = Config::with_sets(3, &[Set::Americas]);
    assert_eq!(GameState::all_birds_in_game(&cfg).len(), 291);
    let core = engine::new_game(Config::core(3));
    assert_eq!(core.hum_deck, 0);
    assert!(core.players.iter().all(|p| p.hum == [NO_HUM; 3] && p.track == [0; 5]));
    assert!(core.bonus_deck.iter().all(|b| BONUS_CARDS[b.0 as usize].set == Set::Core));
    let s = to_first_turn_cfg(cfg, 1);
    assert!(s.deck.iter().any(|c| bird(c).set == Set::Americas));
    let all: u64 = s.hum_deck | s.hum_discard | s.garden.iter().fold(0, |m, &g| m | g)
        | s.players.iter().flat_map(|p| p.hum).filter(|&x| x != NO_HUM).fold(0, |m, x| m | 1 << x);
    assert_eq!(all.count_ones(), 40);
}

/// §AM-1.2 left out: the Automa bonus card; nothing else in the box changes the rules.
#[test]
fn am_left_out() {
    assert!(!BONUS_CARDS.iter().any(|b| b.name.contains("Charm Champion")));
    assert_eq!(BONUS_CARDS.iter().filter(|b| b.set == Set::Americas).count(), 8);
}

/// §AM-1.3 setup: 5 garden hummingbirds, one on each player's grassland, a
/// track with every token on START. §AM-1.5 the mats are unchanged.
#[test]
fn am_setup() {
    let mut c = Config::with_sets(4, &[Set::Americas]);
    c.auto_forced = false;
    let mut s = engine::new_game(c);
    let mut r = SmallRng::seed_from_u64(1);
    let mut saw_track = 0;
    while !matches!(s.stack.top(), Some(Frame::SetupKeepBonus { .. } | Frame::SetupDiscardBird { .. })) {
        if let Some(Frame::PickTrack { .. }) = s.stack.top() {
            saw_track += 1;
            assert_eq!(engine::chance_outcomes(&s).len(), 2, "two known sides");
        }
        let o = engine::sample_chance(&s, &mut r);
        engine::apply_chance(&mut s, o);
    }
    assert_eq!(saw_track, 4);
    assert!(s.garden.iter().all(|g| g.count_ones() == 1));
    for p in 0..4 {
        let pl = &s.players[p];
        assert!(pl.has_hum(Habitat::Grassland) && !pl.has_hum(Habitat::Forest) && !pl.has_hum(Habitat::Wetland));
        assert_eq!(pl.track, [0; 5]);
    }
    assert_eq!(s.hum_deck.count_ones(), 40 - 5 - 4);
    // Core mat (§AM-1.5): the forest still gives 1 die at column 0.
    assert_eq!(Config::with_sets(3, &[Set::Americas]).die_faces(), &CORE_DIE);
}

/// §AM-1.4 the track: START -3, then 0, 1, 2, 3, 4, 6, 8, 10; each known side
/// gives every column two [hummingbird] spaces.
#[test]
fn am_track_sides() {
    assert_eq!(wingspan::data::TRACK_VALUE, [-3, 0, 1, 2, 3, 4, 6, 8, 10]);
    for side in 0..2u8 {
        let mut pairs = vec![];
        for g in 0..5u8 {
            let icons: Vec<u8> = (0..9).filter(|&x| track_icon(side, g, x)).collect();
            assert_eq!(icons.len(), 2, "side {side} column {g}");
            pairs.push(icons.iter().map(|&x| wingspan::data::TRACK_VALUE[x as usize]).collect::<Vec<_>>());
        }
        pairs.sort();
        assert_eq!(pairs, vec![vec![0, 4], vec![1, 6], vec![2, 8], vec![3, 10], vec![3, 10]]);
    }
    // AE p.2: bee 0/4; AE p.5: bee 3/10.
    assert!(track_icon(0, 0, 1) && track_icon(0, 0, 5));
    assert!(track_icon(1, 0, 4) && track_icon(1, 0, 8));
}

/// §AM-1.6 nectar without Oceania: wild for costs, no spent-nectar space,
/// kept at round end; with Oceania it is discarded.
#[test]
fn am_nectar() {
    let c = Config::with_sets(3, &[Set::Americas]);
    assert_eq!(c.food_mask(), 0b111111);
    let mut s = americas(1);
    let p = s.active.0;
    s.players[p as usize].food = [0, 0, 0, 0, 0, 1];
    let c = give(&mut s, p, "Blue Jay"); // seed + wild
    s.players[p as usize].food[1] = 1;
    step(&mut s, Step::Card(c));
    step(&mut s, Step::Habitat(Habitat::Forest));
    while matches!(top(&s), Frame::PlayFood { .. }) {
        let st = steps(&s)[0];
        step(&mut s, st);
    }
    assert_eq!(s.players[p as usize].food, [0; N_FOOD]);
    assert_eq!(s.players[p as usize].spent_nectar, [0; 3], "no spent-nectar space");
    let mut s = americas(1);
    s.players[0].food[Food::Nectar as usize] = 2;
    round_end(&mut s, 0);
    decline_until(&mut s, |s| s.round == 1);
    assert_eq!(s.players[0].food[Food::Nectar as usize], 2, "kept without Oceania");
    let mut s = americas_cfg(&[Set::Oceania]);
    s.players[0].food[Food::Nectar as usize] = 2;
    round_end(&mut s, 0);
    decline_until(&mut s, |s| s.round == 1);
    assert_eq!(s.players[0].food[Food::Nectar as usize], 0);
}

/// §AM-1.7 / §AM-1.8 the bonus deck gains the 8 cards; the 5 goal tiles join.
#[test]
fn am_bonus_cards_and_goals() {
    let mut c = Config::with_sets(3, &[Set::Americas]);
    c.auto_forced = false;
    let s = engine::new_game(c);
    assert_eq!(s.bonus_deck.len(), 34);
    assert_eq!(GOAL_TILES.iter().filter(|t| t.0 == Set::Americas).count(), 5);
    assert_eq!(engine::chance_outcomes(&s).len(), 26, "13 tiles, 2 sides");
}

/// §AM-1.9 the "X" costs are one-of costs; keyword corrections.
#[test]
fn am_card_data() {
    for name in [
        "Ferruginous Pygmy-Owl",
        "Firewood-Gatherer",
        "Grassland Sparrow",
        "Inca Tern",
        "Red-Breasted Meadowlark",
        "Red-Crested Cardinal",
        "Rufous-Collared Sparrow",
    ] {
        assert!(bird(card(name)).cost.either, "{name}");
    }
    assert!(!bird(card("Firewood-Gatherer")).has_bonus_flag(BonusFlag::Photographer));
    assert!(bird(card("Horned Guan")).has_bonus_flag(BonusFlag::Anatomist));
}

/// §AM-1.10 power colours of the 111 birds.
#[test]
fn am_power_colours() {
    let am: Vec<_> = BIRDS.iter().filter(|b| b.set == Set::Americas).collect();
    assert_eq!(am.len(), 111);
    let n = |c: PowerColor| am.iter().filter(|b| b.color == c).count();
    assert_eq!([n(PowerColor::Brown), n(PowerColor::White), n(PowerColor::Pink), n(PowerColor::Teal), n(PowerColor::Yellow)], [67, 16, 11, 12, 5]);
    assert!(Config::with_sets(3, &[Set::Americas]).game_end_powers());
}

// ---------------------------------------------------------------------------
// §AM-2 hummingbirds and the garden
// ---------------------------------------------------------------------------

/// §AM-2.1 40 hummingbird cards, 8 per group.
#[test]
fn am_hummingbird_cards() {
    assert_eq!(HUMMINGBIRDS.len(), 40);
    for g in 0..5 {
        assert_eq!(HUMMINGBIRDS.iter().filter(|h| h.group == g).count(), 8);
    }
}

/// §AM-2.2 a hummingbird action ends the three row actions (after the browns)
/// but not play a bird; it is taken whenever possible ([DECISION] M4, revised).
#[test]
fn am_row_action() {
    for a in [FOOD, EGGS, DRAW] {
        let mut s = americas(2);
        step(&mut s, a);
        decline_until(&mut s, |s| is_hum(s) || matches!(top(s), Frame::ChooseAction));
        assert!(matches!(top(&s), Frame::Hum(HFrame::Attract { decline: false, .. })), "{a:?}");
        assert!(!steps(&s).contains(&Step::Stop));
    }
    let mut s = americas(2);
    let p = s.active.0;
    let c = give(&mut s, p, "Spotted Puffbird");
    s.players[p as usize].food[0] += 2;
    step(&mut s, Step::Card(c));
    decline_until(&mut s, |s| matches!(top(s), Frame::ChooseAction) || is_hum(s));
    assert!(!is_hum(&s), "no hummingbird action after playing a bird");
}

/// §AM-2.3 attract: a garden top or the deck; the benefit follows; only into
/// an empty space.
#[test]
fn am_attract() {
    let mut s = americas(3);
    let p = s.active.0;
    set_garden(&mut s, 0, &["Snowcap", "Amethyst Woodstar"]);
    step(&mut s, DRAW);
    decline_until(&mut s, is_hum);
    assert_eq!(steps(&s), vec![Step::Garden(0), Step::Deck], "mandatory (M4)");
    let n = s.players[p as usize].food[Food::Nectar as usize];
    step(&mut s, Step::Garden(0));
    assert_eq!(s.players[p as usize].hum[Habitat::Wetland as usize], hid("Amethyst Woodstar"));
    assert_eq!(s.players[p as usize].food[Food::Nectar as usize], n + 1);
    assert_eq!(wingspan::hum::garden_top(&s, 0), Some(hid("Snowcap")), "the covered one is the new top");
    // Deck: a chance event.
    let mut s = americas(3);
    let p = s.active.0;
    step(&mut s, DRAW);
    decline_until(&mut s, is_hum);
    step(&mut s, Step::Deck);
    assert!(matches!(top(&s), Frame::DrawHum { dest: HumDest::Attract { .. } }));
    force(&mut s, Outcome::Hum(hid("Black-Throated Mango")));
    assert_eq!(s.players[p as usize].hum[2], hid("Black-Throated Mango"));
    // No bumping: a full space returns instead.
    assert!(!wingspan::hum::habitat_ok(&s, Seat(p), Habitat::Wetland, wingspan::hum::HumMode::Attract, wingspan::hum::ALL_GROUPS));
}

/// §AM-2.4 return: cover a garden hummingbird, move up either column; the
/// garden refills at the end of the turn and resets at round end.
#[test]
fn am_return_and_garden() {
    let mut s = americas(4);
    let p = s.active.0;
    set_hum(&mut s, p, Habitat::Wetland, "Snowcap");
    set_garden(&mut s, 2, &["Crimson Topaz"]);
    step(&mut s, DRAW);
    decline_until(&mut s, is_hum);
    // Garden 0, 1, 3, 4 are empty: only the first is offered (M8).
    assert_eq!(steps(&s), vec![Step::Garden(0), Step::Garden(2)], "mandatory (M4)");
    step(&mut s, Step::Garden(2));
    assert_eq!(steps(&s), vec![Step::Group(2), Step::Group(4)]);
    step(&mut s, Step::Group(2));
    assert_eq!(s.players[p as usize].track[2], 1);
    assert_eq!(wingspan::hum::garden_top(&s, 2), Some(hid("Snowcap")));
    // End of the turn: the 4 empty spaces are refilled.
    decline_until(&mut s, |s| matches!(top(s), Frame::ChooseAction));
    assert!(s.garden.iter().all(|&g| g != 0));
    assert_eq!(s.garden[2].count_ones(), 2);
    // Round end: discarded and refilled.
    round_end(&mut s, 0);
    decline_until(&mut s, |s| s.round == 1 && matches!(top(s), Frame::ChooseAction));
    assert!(s.garden.iter().all(|&g| g.count_ones() == 1));
    assert!(s.hum_discard.count_ones() >= 6);
    // The deck reshuffles its discards when it runs out.
    let mut s = americas(4);
    s.hum_discard = s.hum_deck & !(1 << 3);
    s.hum_deck = 1 << 3;
    s.stack.push(Frame::DrawHum { dest: HumDest::Garden(0) });
    force(&mut s, Outcome::Hum(3));
    assert_eq!(s.hum_discard, 0);
    assert_eq!(s.hum_deck.count_ones(), 39);
}

/// §AM-2.5 no takebacks: a hummingbird you returned this turn cannot be
/// attracted again by you this turn.
#[test]
fn am_no_takebacks() {
    let mut s = americas(5);
    let p = s.active.0;
    set_hum(&mut s, p, Habitat::Wetland, "Snowcap");
    s.players[p as usize].track[2] = 3; // emerald 2 → 3 lands on [hummingbird] on side 0 (2/8)? set below
    s.players[p as usize].track_side = 0;
    s.players[p as usize].track[2] = 2; // next space (3) is worth 2: an icon on side 0's emerald (2/8)
    step(&mut s, DRAW);
    decline_until(&mut s, is_hum);
    step(&mut s, Step::Garden(0));
    // Landed on an icon: another action; the Snowcap may not come back.
    assert!(matches!(top(&s), Frame::Hum(HFrame::Pick { .. })), "{:?}", top(&s));
    step(&mut s, Step::Habitat(Habitat::Wetland));
    assert_eq!(steps(&s), vec![Step::Deck], "Garden 0's top is the Snowcap: not offered");
}

/// §AM-2.6 hummingbird spaces hold only hummingbirds: no egg on them.
#[test]
fn am_spaces_hold_only_hummingbirds() {
    let mut s = americas(6);
    let p = s.active.0;
    set_hum(&mut s, p, Habitat::Grassland, "Snowcap");
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 0);
    step(&mut s, EGGS);
    assert_eq!(steps(&s), vec![Step::Slot(Habitat::Grassland, 0), Step::Stop]);
    assert_eq!(s.players[p as usize].count_in(Habitat::Grassland), 2);
    assert_eq!(s.players[p as usize].spaces_in(Habitat::Grassland), 1, "the bird is still in column 0");
}

/// §AM-2.7 hummingbirds are birds for counts; an empty hummingbird space is
/// an empty space.
#[test]
fn am_hummingbirds_are_birds() {
    let mut s = americas(7);
    set_hum(&mut s, 0, Habitat::Forest, "Snowcap");
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 0);
    let pl = &s.players[0];
    assert_eq!(score::goal_count(pl, Goal::BirdsIn(Habitat::Forest)), 2);
    assert_eq!(score::goal_count(pl, Goal::TotalBirds), 2);
    assert_eq!(pl.empty_in(Habitat::Forest, true), 4);
    assert_eq!(pl.empty_in(Habitat::Grassland, true), 6);
    assert_eq!(pl.empty_in(Habitat::Grassland, false), 5, "without Americas: the mat only");
    // Ecologist: the fewest birds, hummingbirds included.
    s.players[0].bonus.insert(bonus_id("Ecologist"));
    set_hum(&mut s, 0, Habitat::Grassland, "Crimson Topaz");
    set_hum(&mut s, 0, Habitat::Wetland, "Bee Hummingbird");
    assert_eq!(score::bonus_count(&s.players[0], bonus_id("Ecologist")), 1);
    // Fire-Fronted Serin counts the hummingbird to its left (M12).
    let mut t = to_first_turn_cfg(Config::with_sets(3, &[Set::Americas, Set::Asia]), 7);
    clear_hums(&mut t);
    set_hum(&mut t, 0, Habitat::Forest, "Snowcap");
    put(&mut t, 0, Habitat::Forest, "Fire-Fronted Serin", 0);
    round_end(&mut t, 0);
    decline_until(&mut t, |s| matches!(top(s), Frame::TealPick { p: Seat(0), .. }));
    step(&mut t, Step::Slot(Habitat::Forest, 0));
    assert_eq!(t.players[0].mat[0][0].eggs, 1);
}

// ---------------------------------------------------------------------------
// §AM-3 the track
// ---------------------------------------------------------------------------

/// §AM-3.1 / §AM-3.2 moving up; a finished column moves another token.
#[test]
fn am_track_off_end() {
    let mut s = americas(8);
    let p = s.active.0;
    set_hum(&mut s, p, Habitat::Wetland, "Snowcap");
    s.players[p as usize].track = [0, 0, 8, 0, 0];
    step(&mut s, DRAW);
    decline_until(&mut s, is_hum);
    step(&mut s, Step::Garden(0));
    assert!(matches!(top(&s), Frame::Hum(HFrame::Advance { .. })));
    assert_eq!(steps(&s), vec![Step::Group(0), Step::Group(1), Step::Group(3), Step::Group(4)]);
    step(&mut s, Step::Group(1));
    assert_eq!(s.players[p as usize].track, [0, 1, 8, 0, 0]);
}

/// §AM-3.3 a [hummingbird] space gives another hummingbird action, in any habitat.
#[test]
fn am_track_icon() {
    let mut s = americas(9);
    let p = s.active.0;
    s.players[p as usize].track_side = 1; // bee: 3/10 = spaces 4 and 8
    s.players[p as usize].track = [3, 0, 0, 0, 0];
    wingspan::hum::advance(&mut s, Seat(p), 0);
    assert_eq!(s.players[p as usize].track[0], 4);
    assert!(matches!(top(&s), Frame::Hum(HFrame::Pick { decline: true, habs: 0b111, .. })));
    // Moving down never triggers (B:Crested Oropendola 20260713).
    s.players[p as usize].track = [0; 5];
    wingspan::hum::advance(&mut s, Seat(p), 1); // brilliant 1/6: space 1 is worth 0, no icon
    assert_eq!(s.players[p as usize].track[1], 1);
}

/// §AM-3.4 the track scores the sum of the token values (START -3).
#[test]
fn am_track_scoring() {
    let mut s = americas(10);
    s.players[0].track = [2, 3, 4, 0, 2];
    assert_eq!(score::breakdown(&s, Seat(0)).hum, 1 + 2 + 3 - 3 + 1);
    s.players[1].track = [0; 5];
    assert_eq!(score::breakdown(&s, Seat(1)).hum, -15);
}

// ---------------------------------------------------------------------------
// §AM-4 end of round and goals
// ---------------------------------------------------------------------------

/// §AM-4.1 round end: teal powers, (nectar with Oceania), goal, cubes, tray
/// and garden, then game-end powers or the first-player token.
#[test]
fn am_round_end_order() {
    let mut s = americas(11);
    put(&mut s, 0, Habitat::Wetland, "Amazonian Parrotlet", 0);
    let g0 = s.garden;
    round_end(&mut s, 0);
    assert!(matches!(top(&s), Frame::TealPick { .. }), "round-end powers first");
    assert_eq!(s.garden, g0);
    decline_until(&mut s, |s| s.round == 1);
    assert_eq!(s.first, Seat(1));
    // After round 4: game-end powers (yellow) with Americas alone.
    let mut s = americas(11);
    put(&mut s, 0, Habitat::Grassland, "Spotted Nothura", 0);
    while s.stack.pop().is_some() {}
    s.round = 3;
    s.stack.push(Frame::RoundEnd);
    engine::settle(&mut s);
    decline_until(&mut s, |s| matches!(s.stack.top(), Some(Frame::YellowPick { .. })));
}

/// §AM-4.2 hummingbirds in the other sets' bird goals.
#[test]
fn am_counting_goals() {
    let mut s = americas(12);
    set_hum(&mut s, 0, Habitat::Forest, "Snowcap"); // beak right
    set_hum(&mut s, 0, Habitat::Grassland, "Crimson Topaz"); // left
    set_hum(&mut s, 0, Habitat::Wetland, "Bee Hummingbird"); // left
    let pl = &s.players[0];
    assert_eq!(score::goal_count(pl, Goal::BirdsNoEggs), 3);
    assert_eq!(score::goal_count(pl, Goal::FilledColumns), 1);
    assert_eq!(score::goal_count(pl, Goal::BirdsWorthAtMost3), 3);
    assert_eq!(score::goal_count(pl, Goal::WhiteOrNoPower), 3);
    assert_eq!(score::goal_count(pl, Goal::BeakLeft), 2);
    assert_eq!(score::goal_count(pl, Goal::BeakRight), 1);
    assert_eq!(score::goal_count(pl, Goal::BirdsInOneRow), 1);
}

/// §AM-4.3 the new goals, green and blue.
#[test]
fn am_new_goals() {
    let mut s = americas(13);
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 0); // 8 pts, limit 5
    put(&mut s, 0, Habitat::Forest, "Blue Jay", 0); // 3, limit 2
    put(&mut s, 0, Habitat::Wetland, "Mallard", 0); // 0, limit 4
    set_hum(&mut s, 0, Habitat::Grassland, "Snowcap");
    let pl = &s.players[0];
    assert_eq!(score::goal_count(pl, Goal::EvenPoints), 3, "Turkey, Mallard, hummingbird");
    assert_eq!(score::goal_count(pl, Goal::OddPoints), 1);
    assert_eq!(score::goal_count(pl, Goal::DistinctPoints), 3, "8, 3, 0");
    assert_eq!(score::goal_count(pl, Goal::EggLimits), 11);
    assert_eq!(score::goal_blue(pl, Goal::EggLimits), 2);
    s.players[0].track = [5, 0, 0, 0, 1];
    let pl = &s.players[0];
    assert_eq!(score::goal_value(pl, Goal::HumPoints), 4 - 3 - 3 - 3 + 0);
    assert_eq!(score::goal_blue(pl, Goal::HumPoints), 4, "the best token");
    assert_eq!(score::goal_value(pl, Goal::HumGroup(0)), 5, "spaces advanced");
    assert_eq!(score::goal_blue(pl, Goal::HumGroup(0)), 4, "its point value");
    assert_eq!(score::goal_blue(pl, Goal::HumGroup(4)), 0);
}

/// §AM-4.4 eligibility: moved at least once, even at 0 or fewer points.
#[test]
fn am_goal_eligibility() {
    let mut s = americas(14);
    s.goals[0] = Goal::HumPoints;
    s.players[0].track = [1, 0, 0, 0, 0]; // -12
    s.players[1].track = [0; 5]; // never moved: -15, not eligible
    s.players[2].track = [2, 0, 0, 0, 0]; // -11
    let pts = score::goal_points(&s, 0);
    assert_eq!(&pts[..3], &[1, 0, 4]);
    s.goals[0] = Goal::HumGroup(0);
    let pts = score::goal_points(&s, 0);
    assert_eq!(&pts[..3], &[1, 0, 4]);
}

// ---------------------------------------------------------------------------
// §AM-5 bonus cards
// ---------------------------------------------------------------------------

/// §AM-5 the 8 cards; §AM-5.1 the other cards count hummingbirds.
#[test]
fn am_bonus_cards() {
    let mut s = americas(15);
    s.players[0].track_side = 0;
    s.players[0].track = [5, 8, 7, 6, 4]; // 4, 10, 8, 6, 3
    s.players[0].track_max = s.players[0].track;
    let pl = &s.players[0];
    let pts = |name: &str| BONUS_CARDS[bonus_id(name).0 as usize].vp.score(score::bonus_count(pl, bonus_id(name)));
    assert_eq!(pts("Apiarist"), 3);
    assert_eq!(pts("Brilliant Specialist"), 6);
    assert_eq!(pts("Emerald Specialist"), 4);
    assert_eq!(pts("Mango Specialist"), 4);
    assert_eq!(pts("Topaz Specialist"), 3);
    assert_eq!(pts("Ecolodge Owner"), 0, "10 - 3");
    assert_eq!(pts("Hummingbird Gardener"), 2 * 4);
    // Side 0: bee 0/4 (spaces 1, 5), brilliant 3/10 (4, 8), emerald 2/8 (3, 7),
    // mango 3/10 (4, 8), topaz 1/6 (2, 6).
    assert_eq!(pts("Hummingbird Counter"), 2 + 2 + 2 + 1 + 1);
    // "Reached or exceeded": a token moved back down keeps what it reached
    // (review fix 17; Crested Oropendola).
    let mut t = s;
    t.players[0].track = [0, 3, 7, 6, 4];
    assert_eq!(score::bonus_count(&t.players[0], bonus_id("Hummingbird Counter")), 8);
    s.players[0].track = [6, 6, 6, 5, 6];
    assert_eq!(BONUS_CARDS[bonus_id("Ecolodge Owner").0 as usize].vp.score(score::bonus_count(&s.players[0], bonus_id("Ecolodge Owner"))), 6);
    // §AM-5.1 flags of the hummingbird cards.
    set_hum(&mut s, 0, Habitat::Forest, "Crimson Topaz"); // Photographer
    assert_eq!(score::bonus_count(&s.players[0], bonus_id("Photographer")), 1);
    assert_eq!(score::bonus_count(&s.players[0], bonus_id("Passerine Specialist")), 1);
}

// ---------------------------------------------------------------------------
// §AM-6 / §AM-7 engine
// ---------------------------------------------------------------------------

/// §AM-6.10 a reset by the active player opens the other players' reset
/// windows, with the foods shown right after the roll.
#[test]
fn am_reset_windows() {
    let mut s = americas(16);
    let p = s.active.0;
    let q = (p + 1) % 3;
    put(&mut s, q, Habitat::Forest, "Plain Chachalaca", 0);
    set_feeder(&mut s, &[Face::Fish]);
    let sd = s.players[q as usize].food[1];
    step(&mut s, FOOD);
    step(&mut s, Step::Reset);
    force(&mut s, Outcome::Dice([0, 5, 0, 0, 0, 0, 0, 0]));
    assert_eq!(s.pending_reset, 1 << p);
    step(&mut s, Step::Die(Face::Seed, Food::Seed));
    assert_eq!(s.players[q as usize].food[1], sd + 1);
    let _ = power::slot_of(0);
}

/// §AM-7.1 the step space: garden spaces and track groups have their own ids.
#[test]
fn am_engine_state() {
    let mut ids: Vec<u16> = (0..5).flat_map(|k| [Step::Garden(k).index(), Step::Group(k).index()]).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 10);
    assert!(ids.iter().all(|&i| (i as usize) < N_STEP_IDS));
    assert!(Step::Stop.index() < Step::Garden(0).index());
    let _ = PFrame::BonusDraft { owner: Seat(0), k: 0 };
}

/// Review fix 19: a "row" hummingbird attracted in the forest gives a die
/// from the shared feeder, which may be declined (Q11; the hummingbird
/// action itself is mandatory, [DECISION] M4).
#[test]
fn am_forest_row_benefit_is_declinable() {
    let mut s = americas(3);
    let p = s.active.0;
    set_garden(&mut s, 0, &["Cinnamon Hummingbird"]);
    step(&mut s, FOOD);
    decline_until(&mut s, is_hum);
    assert!(matches!(top(&s), Frame::Hum(HFrame::Attract { h: Habitat::Forest, decline: false, .. })), "{:?}", top(&s));
    step(&mut s, Step::Garden(0));
    assert!(matches!(top(&s), Frame::Power(wingspan::power::PFrame::FeederGain { decline: true, .. })), "{:?}", top(&s));
    assert!(steps(&s).contains(&Step::Stop));
    let f = s.players[p as usize].total_food();
    step(&mut s, Step::Stop);
    assert_eq!(s.players[p as usize].total_food(), f);
}

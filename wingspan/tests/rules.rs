//! Rule-by-rule tests. Each test cites the RULES-CORE.md rule it checks as §x.y;
//! tools/status.py counts those citations for the coverage bar.

mod common;
use common::*;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::data::{bird, Goal, Nest, BONUS_CARDS, MAT_GAIN};
use wingspan::engine::{self, Node};
use wingspan::frame::{DrawDest, Frame, Outcome, Step};
use wingspan::ids::*;
use wingspan::score;
use wingspan::state::*;
use wingspan::Config;

fn run_setup_chance(seed: u64, n: u8) -> GameState {
    let mut rng = SmallRng::seed_from_u64(seed);
    let mut cfg = Config::core(n);
    cfg.auto_forced = false;
    let mut s = engine::new_game(cfg);
    while engine::node(&s) == Node::Chance {
        let o = engine::sample_chance(&s, &mut rng);
        engine::apply_chance(&mut s, o);
    }
    s
}

/// §2.4 deal: 5 birds, 2 bonus cards, 1 of each food; §2.1 tray of 3 and a
/// full feeder; §2.3 / §1.5 4 distinct goal tiles; §1.2 tray slots.
#[test]
fn setup_deal() {
    let s = run_setup_chance(7, 4);
    for p in 0..4 {
        let pl = &s.players[p];
        assert_eq!(pl.hand.len(), 5);
        assert_eq!(pl.bonus.len(), 2);
        assert_eq!(pl.food, [1, 1, 1, 1, 1, 0]);
        assert!(pl.hand_public.is_empty(), "dealt cards are private");
    }
    assert_eq!(s.tray_cards().count(), 3);
    assert_eq!(s.feeder_count(), 5);
    assert_eq!(s.goal_tiles_used.count_ones(), 4);
}

/// §2.6 (Q4) the first player is known before keeping, and keep decisions run
/// in seat order from the first player.
#[test]
fn setup_first_player_then_keeps_in_order() {
    let s = run_setup_chance(11, 3);
    match engine::node(&s) {
        Node::Decision(p) => assert_eq!(p, s.first),
        n => panic!("{n:?}"),
    }
}

/// §2.5 keep k birds, discard k food, keep 1 bonus. The choices are
/// simultaneous: nothing visible changes (hand size, food, bonus count) until
/// every player has chosen; then all discards go to the public piles at once.
#[test]
fn setup_keep_and_reveal() {
    let mut s = run_setup_chance(3, 2);
    let first = s.first;
    let hand: Vec<CardId> = s.player(first).hand.iter().collect();
    step(&mut s, Step::Card(hand[0]));
    step(&mut s, Step::Card(hand[3]));
    step(&mut s, Step::Stop);
    // 3 birds kept: exactly 3 food discards are asked for.
    for _ in 0..3 {
        assert!(matches!(top(&s), Frame::SetupDiscardFood { .. }));
        let f = steps(&s)[0];
        step(&mut s, f);
    }
    let b = steps(&s)[0];
    step(&mut s, b);
    // Nothing visible has changed yet.
    let pl = s.player(first);
    assert_eq!((pl.hand.len(), pl.total_food(), pl.bonus.len()), (5, 5, 2));
    assert!(!s.discard.contains(hand[0]));
    // Second player keeps everything (5 food discards).
    step(&mut s, Step::Stop);
    for _ in 0..5 {
        let f = steps(&s)[0];
        step(&mut s, f);
    }
    let b = steps(&s)[0];
    step(&mut s, b);
    let pl = s.player(first);
    assert_eq!((pl.hand.len(), pl.total_food(), pl.bonus.len()), (3, 2, 1));
    assert!(s.discard.contains(hand[0]) && s.discard.contains(hand[3]));
    assert_eq!(s.bonus_discard.len(), 2);
    assert!(matches!(top(&s), Frame::ChooseAction));
}

/// §3.1 8/7/6/5 turns per player; §3.2 clockwise from the round's first player;
/// §3.3 tray swept and first player rotated at round end; §3.4 game ends after round 4.
#[test]
fn round_structure() {
    for seed in 0..10 {
        let n = 2 + (seed % 4) as u8;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::core(n));
        let mut turns = [[0u32; MAX_PLAYERS]; 4];
        let mut firsts = Vec::new();
        let mut last_round = 255;
        loop {
            if matches!(s.stack.top(), Some(Frame::ChooseAction)) {
                let r = s.round as usize;
                if s.round != last_round {
                    firsts.push(s.active);
                    assert_eq!(s.active, s.first);
                    last_round = s.round;
                }
                turns[r][s.active.idx()] += 1;
            }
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
        for r in 0..4 {
            for p in 0..n as usize {
                assert_eq!(turns[r][p], [8, 7, 6, 5][r], "round {r} seat {p}");
            }
        }
        for r in 1..4 {
            assert_eq!(firsts[r], firsts[r - 1].next(n));
        }
        assert!(s.over && s.round == 4);
    }
}

/// §4.1 the cube goes on column = birds in the row; §4.2 / §4.4 gain food:
/// dice by column, card->food bonus on columns 1, 3, 5.
#[test]
fn gain_food_mat_table() {
    for birds in 0..=5usize {
        let mut s = to_first_turn(2, 1);
        let p = s.active.0;
        let forest = ["Blue-Gray Gnatcatcher", "Hooded Warbler", "Blue-Winged Warbler", "Wild Turkey", "American Woodcock"];
        for name in &forest[..birds] {
            put(&mut s, p, Habitat::Forest, name, 0);
        }
        step(&mut s, FOOD);
        match top(&s) {
            Frame::TakeDice { left, .. } => assert_eq!(left, MAT_GAIN[0][birds]),
            f => panic!("{f:?}"),
        }
        let has_bonus = s.stack.iter().any(|f| matches!(f, Frame::FoodBonus { .. }));
        assert_eq!(has_bonus, birds % 2 == 1, "{birds} birds");
    }
}

/// §4.4 the dual face gives one token of either type; §5.3 you may stop early.
#[test]
fn dual_face_one_token() {
    let mut s = to_first_turn(2, 2);
    let p = s.active;
    set_feeder(&mut s, &[Face::InvertebrateSeed, Face::Fish]);
    step(&mut s, FOOD);
    let ls = steps(&s);
    assert!(ls.contains(&Step::Die(Face::InvertebrateSeed, Food::Invertebrate)));
    assert!(ls.contains(&Step::Die(Face::InvertebrateSeed, Food::Seed)));
    assert!(ls.contains(&Step::Stop));
    let before = s.player(p).total_food();
    step(&mut s, Step::Die(Face::InvertebrateSeed, Food::Seed));
    assert_eq!(s.player(p).total_food(), before + 1);
    assert_eq!(s.feeder_count(), 1, "§6.1 taking a food removes its die");
}

/// §6.3 reset only when every die shows the same face (a single die counts,
/// the dual face is its own face); §6.2 an emptied feeder refills at once.
#[test]
fn feeder_reset_and_refill() {
    let mut s = to_first_turn(2, 3);
    set_feeder(&mut s, &[Face::Fish, Face::Fish]);
    step(&mut s, FOOD);
    assert!(steps(&s).contains(&Step::Reset));

    let mut s = to_first_turn(2, 3);
    set_feeder(&mut s, &[Face::Seed, Face::InvertebrateSeed]);
    step(&mut s, FOOD);
    assert!(!steps(&s).contains(&Step::Reset));

    let mut s = to_first_turn(2, 3);
    set_feeder(&mut s, &[Face::Rodent]);
    step(&mut s, FOOD);
    assert!(steps(&s).contains(&Step::Reset), "a single die may be rerolled");
    step(&mut s, Step::Die(Face::Rodent, Food::Rodent));
    assert!(matches!(top(&s), Frame::RollFeeder), "empty feeder refills before anything else");
    engine::apply_chance(&mut s, Outcome::Dice([1, 1, 1, 1, 1, 0, 0, 0]));
    assert_eq!(s.feeder_count(), 5);
}

/// §4.3 egg cost by column, 5-bird row limit, and unaffordable birds can't be played.
#[test]
fn play_egg_cost_and_row_limit() {
    let mut s = to_first_turn(2, 4);
    let p = s.active.0;
    clear_hand(&mut s, p);
    let osprey = give(&mut s, p, "Osprey"); // wetland, 1 fish
    s.players[p as usize].food = [0, 0, 1, 0, 0, 0];
    // Column 0 costs no egg.
    assert!(engine::can_play_into(&s, Seat(p), osprey, Habitat::Wetland));
    // Column 1 costs 1 egg: with no eggs anywhere, not playable.
    put(&mut s, p, Habitat::Wetland, "Mallard", 0);
    assert!(!engine::can_play_into(&s, Seat(p), osprey, Habitat::Wetland));
    put(&mut s, p, Habitat::Forest, "Hooded Warbler", 1);
    assert!(engine::can_play_into(&s, Seat(p), osprey, Habitat::Wetland));
    step(&mut s, Step::Card(osprey));
    step(&mut s, Step::Habitat(Habitat::Wetland));
    // Pay the egg, then the fish.
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    step(&mut s, Step::Food(Food::Fish));
    let pl = s.player(Seat(p));
    assert_eq!(pl.birds_in(Habitat::Wetland), 2);
    assert_eq!(pl.slot(Habitat::Forest, 0).eggs, 0);
    assert_eq!(pl.total_food(), 0);

    // A full row takes no more birds.
    let mut s = to_first_turn(2, 4);
    let p = s.active.0;
    for name in ["Mallard", "Killdeer", "Canada Goose", "American Robin", "Trumpeter Swan"] {
        put(&mut s, p, Habitat::Wetland, name, 2);
    }
    let osprey = give(&mut s, p, "Osprey");
    s.players[p as usize].food = [0, 0, 1, 0, 0, 0];
    assert!(!engine::can_play_into(&s, Seat(p), osprey, Habitat::Wetland));
}

/// §4.3 2-for-1: any 2 tokens pay for 1 missing food.
#[test]
fn play_two_for_one() {
    let mut s = to_first_turn(2, 5);
    let p = s.active.0;
    clear_hand(&mut s, p);
    let osprey = give(&mut s, p, "Osprey");
    s.players[p as usize].food = [0, 2, 0, 0, 0, 0];
    assert!(engine::can_play_into(&s, Seat(p), osprey, Habitat::Wetland));
    step(&mut s, Step::Card(osprey));
    step(&mut s, Step::Habitat(Habitat::Wetland));
    step(&mut s, Step::Food(Food::Seed));
    assert!(matches!(top(&s), Frame::PlayFood { .. }), "one seed is not enough");
    step(&mut s, Step::Food(Food::Seed));
    assert_eq!(s.player(Seat(p)).birds_in(Habitat::Wetland), 1);
    assert_eq!(s.player(Seat(p)).total_food(), 0);
}

/// §4.3 a no-food bird costs nothing.
#[test]
fn play_free_bird() {
    let mut s = to_first_turn(2, 6);
    let p = s.active.0;
    clear_hand(&mut s, p);
    let tv = give(&mut s, p, "Turkey Vulture");
    s.players[p as usize].food = [0; 6];
    step(&mut s, Step::Card(tv));
    step(&mut s, Step::Habitat(Habitat::Forest));
    assert_eq!(s.player(Seat(p)).birds_in(Habitat::Forest), 1);
}

/// §3.2 play-a-bird is offered only if some bird can be played.
#[test]
fn play_action_needs_a_playable_bird() {
    let mut s = to_first_turn(2, 6);
    let p = s.active.0;
    clear_hand(&mut s, p);
    give(&mut s, p, "Osprey");
    s.players[p as usize].food = [0; 6];
    assert!(!steps(&s).iter().any(|st| matches!(st, Step::Card(_))), "no bird can be played");
    assert!(steps(&s).contains(&FOOD) && steps(&s).contains(&EGGS) && steps(&s).contains(&DRAW));
}

/// §4.5 eggs on any combination of birds, including all on one, up to its limit.
#[test]
fn lay_eggs_same_bird_and_limit() {
    let mut s = to_first_turn(2, 8);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Wild Turkey", 0); // limit 5
    put(&mut s, p, Habitat::Wetland, "Osprey", 1); // limit 2
    step(&mut s, EGGS); // grassland empty: 2 eggs
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert!(steps(&s).contains(&Step::Slot(Habitat::Forest, 0)), "same bird again");
    step(&mut s, Step::Slot(Habitat::Forest, 0));
    assert_eq!(s.player(Seat(p)).slot(Habitat::Forest, 0).eggs, 2);

    let mut s = to_first_turn(2, 8);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Osprey", 2); // full
    step(&mut s, EGGS);
    assert_eq!(steps(&s), vec![Step::Stop], "no room: the eggs are lost");
}

/// §4.5 food->egg bonus on grassland column 1.
#[test]
fn egg_bonus() {
    let mut s = to_first_turn(2, 9);
    let p = s.active.0;
    put(&mut s, p, Habitat::Grassland, "Wild Turkey", 0);
    s.players[p as usize].food = [0, 0, 1, 0, 0, 0];
    step(&mut s, EGGS);
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert!(matches!(top(&s), Frame::EggBonus { .. }));
    step(&mut s, Step::Food(Food::Fish));
    step(&mut s, Step::Slot(Habitat::Grassland, 0));
    assert_eq!(s.player(Seat(p)).slot(Habitat::Grassland, 0).eggs, 3);
    assert_eq!(s.player(Seat(p)).total_food(), 0);
}

/// §4.6 tray cards are not replaced until the end of the turn; §4.7 then refilled.
/// §1.8 cards taken from the tray are publicly known.
#[test]
fn draw_tray_refill_at_end_of_turn() {
    let mut s = to_first_turn(2, 10);
    let p = s.active;
    let t0 = s.tray_cards().next().unwrap();
    step(&mut s, DRAW);
    step(&mut s, Step::Card(t0));
    assert_eq!(s.tray_cards().count(), 2);
    assert!(s.player(p).hand_public.contains(t0));
    // Wetland is empty: 1 card, no bonus. The turn ends; refill is a chance draw.
    assert!(matches!(top(&s), Frame::DrawDeck { dest: DrawDest::Tray(_) }));
    let mut rng = SmallRng::seed_from_u64(0);
    let o = engine::sample_chance(&s, &mut rng);
    engine::apply_chance(&mut s, o);
    assert_eq!(s.tray_cards().count(), 3);
}

/// §4.6 egg->card bonus on wetland column 1.
#[test]
fn card_bonus() {
    let mut s = to_first_turn(2, 12);
    let p = s.active.0;
    put(&mut s, p, Habitat::Wetland, "Osprey", 1);
    step(&mut s, DRAW);
    let t0 = s.tray_cards().next().unwrap();
    step(&mut s, Step::Card(t0));
    assert!(matches!(top(&s), Frame::CardBonus { .. }));
    step(&mut s, Step::Slot(Habitat::Wetland, 0));
    assert!(matches!(top(&s), Frame::DrawCards { left: 1, .. }));
    assert_eq!(s.player(Seat(p)).slot(Habitat::Wetland, 0).eggs, 0);
}

/// §7.2 the discard pile becomes the deck the moment the deck is emptied.
#[test]
fn reshuffle_when_deck_empties() {
    let mut s = to_first_turn(2, 13);
    let deck: Vec<CardId> = s.deck.iter().collect();
    let (last, rest) = deck.split_last().unwrap();
    for &c in rest {
        s.deck.remove(c);
        s.discard.insert(c);
    }
    let discard_before = s.discard;
    step(&mut s, DRAW);
    step(&mut s, Step::Deck);
    assert_eq!(engine::chance_outcomes(&s).len(), 1);
    engine::apply_chance(&mut s, Outcome::Card(*last));
    assert_eq!(s.deck, discard_before, "deck emptied -> discard reshuffled immediately");
    assert!(s.discard.is_empty());
}

fn with_goal(n: u8, g: Goal, side: GoalSide) -> GameState {
    let mut s = to_first_turn(n, 20);
    s.goals[0] = g;
    s.cfg.goal_side = side;
    s
}

/// §9.2 green: ties share and skip the next place, rounded down; 0 items score 0.
#[test]
fn green_goal_ties() {
    // Round 1 (4/1/0): two tied for 1st get (4+1)/2 = 2; next player is 3rd: 0.
    let mut s = with_goal(4, Goal::BirdsIn(Habitat::Forest), GoalSide::Green);
    for (p, k) in [(0u8, 2usize), (1, 2), (2, 1), (3, 0)] {
        // Each seat gets its own distinct forest birds.
        let names = [
            ["Hooded Warbler", "Blue-Winged Warbler"],
            ["Wild Turkey", "American Woodcock"],
            ["Prothonotary Warbler", "Carolina Wren"],
            ["Barn Owl", "Mourning Dove"],
        ];
        for name in names[p as usize].iter().take(k) {
            put(&mut s, p, Habitat::Forest, name, 0);
        }
    }
    let pts = score::goal_points(&s, 0);
    assert_eq!(&pts[..4], &[2, 2, 0, 0]);

    // RB p.11 example on 5/2/1 (round 2): tie for 1st -> 3 each, nobody 2nd,
    // next player takes 3rd = 1; a player with 0 scores 0.
    s.goals[1] = Goal::BirdsIn(Habitat::Forest);
    let pts = score::goal_points(&s, 1);
    assert_eq!(&pts[..4], &[3, 3, 1, 0]);
}

/// §9.3 blue: 1 point per item, max 5 (§2.2 goal side is a game option).
#[test]
fn blue_goal_cap() {
    let mut s = with_goal(2, Goal::EggsIn(Habitat::Forest), GoalSide::Blue);
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 5);
    put(&mut s, 0, Habitat::Forest, "Hooded Warbler", 2);
    put(&mut s, 1, Habitat::Forest, "Blue-Winged Warbler", 2);
    let pts = score::goal_points(&s, 0);
    assert_eq!(&pts[..2], &[5, 2]);
}

/// §9.1 goal counts: star nests count for nest goals; egg sets = min over habitats;
/// "birds with egg" counts birds, not eggs.
#[test]
fn goal_counts() {
    let mut s = to_first_turn(2, 21);
    let star = (0..180u16).map(CardId).find(|&c| bird(c).nest == Nest::Wild && bird(c).lives_in(Habitat::Forest)).unwrap();
    let star_name = bird(star).name;
    put(&mut s, 0, Habitat::Forest, star_name, 1);
    put(&mut s, 0, Habitat::Grassland, "Wild Turkey", 3); // ground
    put(&mut s, 0, Habitat::Wetland, "Osprey", 2); // platform
    let pl = s.player(Seat(0));
    assert_eq!(score::goal_count(pl, Goal::EggsInNest(Nest::Ground)), 3 + 1);
    assert_eq!(score::goal_count(pl, Goal::NestBirdsWithEgg(Nest::Platform)), 2);
    assert_eq!(score::goal_count(pl, Goal::NestBirdsWithEgg(Nest::Cavity)), 1);
    assert_eq!(score::goal_count(pl, Goal::EggSets), 1);
    assert_eq!(score::goal_count(pl, Goal::TotalBirds), 3);
}

/// §8.3 bonus counts: Ecologist = fewest habitat; Breeding Manager = >=4 eggs;
/// Visionary Leader = cards in hand.
#[test]
fn bonus_counts() {
    let mut s = to_first_turn(2, 22);
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 4);
    put(&mut s, 0, Habitat::Forest, "Hooded Warbler", 1);
    put(&mut s, 0, Habitat::Grassland, "Killdeer", 0);
    clear_hand(&mut s, 0);
    give(&mut s, 0, "Osprey");
    give(&mut s, 0, "Mallard");
    let id = |name: &str| BonusId(BONUS_CARDS.iter().position(|b| b.name == name).unwrap() as u8);
    let pl = s.player(Seat(0));
    assert_eq!(score::bonus_count(pl, id("Ecologist")), 0, "empty wetland");
    assert_eq!(score::bonus_count(pl, id("Breeding Manager")), 1);
    assert_eq!(score::bonus_count(pl, id("Oologist")), 2);
    assert_eq!(score::bonus_count(pl, id("Visionary Leader")), 2);
}

/// §10.1 final score parts; §10.2 ties broken by unused food, then shared.
#[test]
fn final_scoring_and_tiebreak() {
    let mut s = to_first_turn(3, 23);
    for p in 0..3 {
        s.players[p].bonus = Default::default();
    }
    let c = put(&mut s, 0, Habitat::Forest, "Wild Turkey", 2); // 8 + 2 eggs
    s.players[0].mat[0][c].cached[Food::Seed as usize] = 1;
    s.players[0].goal_points = [4, 0, 0, 0];
    let b = score::breakdown(&s, Seat(0));
    assert_eq!((b.birds, b.eggs, b.cached, b.goals, b.total()), (8, 2, 1, 4, 15));

    put(&mut s, 1, Habitat::Forest, "Trumpeter Swan", 6 - 4); // 9 + 2 = 11
    s.players[1].goal_points = [4, 0, 0, 0]; // 15
    s.players[0].food = [1, 0, 0, 0, 0, 0];
    s.players[1].food = [1, 1, 0, 0, 0, 0];
    let w = score::win_share(&s);
    assert_eq!(&w[..3], &[0.0, 1.0, 0.0], "more unused food wins the tie");
    s.players[1].food = [0, 1, 0, 0, 0, 0];
    let w = score::win_share(&s);
    assert_eq!(&w[..3], &[0.5, 0.5, 0.0], "still tied: shared (Q10 split)");
}

/// Q13 auto-applied forced moves: with `auto_forced`, no decision the search
/// sees ever has a single legal step, and games still finish with the same
/// invariants.
#[test]
fn forced_moves_are_auto_applied() {
    for seed in 0..20 {
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::core(4));
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    assert!(ls.len() >= 2, "forced decision left visible: {:?}", top(&s));
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
            wingspan::invariants::validate(&s).unwrap();
        }
    }
}

/// §9.4 the round's goal is scored at round end against the mat as it stands;
/// §7.1 the tray is swept to the discard pile and refilled.
#[test]
fn round_end_scores_goal_and_sweeps_tray() {
    let mut s = to_first_turn(2, 30);
    s.goals[0] = Goal::BirdsIn(Habitat::Forest);
    put(&mut s, 0, Habitat::Forest, "Wild Turkey", 0);
    let tray: Vec<CardId> = s.tray_cards().collect();
    // Jump to round end.
    while s.stack.pop().is_some() {}
    s.stack.push(Frame::RoundEnd);
    engine::settle(&mut s);
    assert_eq!(s.players[0].goal_points[0], 4, "only player 0 has a forest bird: 1st place");
    assert_eq!(s.players[1].goal_points[0], 0);
    for c in tray {
        assert!(s.discard.contains(c) || s.deck.contains(c), "swept tray card {c:?}");
    }
    assert!(matches!(top(&s), Frame::DrawDeck { dest: DrawDest::Tray(_) }), "refill");
    assert_eq!(s.round, 1);
}

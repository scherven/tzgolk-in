//! Regressions for decisions with no legal step, found by all-set self-play
//! (MCTS with random playouts reaches rare combinations that uniform random
//! play almost never does). A decision with no legal step panicked the
//! playout ("cannot sample empty range") and took a self-play thread down.
mod common;
mod promo_helpers;
use promo_helpers::*;

fn all_sets(seed: u64) -> GameState {
    let sets: Vec<Set> = wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).filter(|&s| s != Set::Core).collect();
    let mut s = to_first_turn_cfg(wingspan::Config::with_sets(4, &sets), seed);
    s.goals = [wingspan::data::Goal::TotalBirds; 4];
    s
}

/// Step through every decision (first legal step) until `done`, asserting
/// that each decision on the way has a legal step.
fn play_out(s: &mut GameState, done: impl Fn(&GameState) -> bool) {
    let mut r = rng();
    for _ in 0..200 {
        if done(s) {
            return;
        }
        match engine::node(s) {
            Node::Chance => {
                let o = engine::sample_chance(s, &mut r);
                engine::apply_chance(s, o);
            }
            Node::Decision(_) => {
                let ls = steps(s);
                assert!(!ls.is_empty(), "no legal step: {:?}", s.stack);
                step(s, ls[0]);
            }
            Node::Terminal => return,
        }
    }
    panic!("did not finish: {:?}", s.stack);
}

/// §EU-7.2 + §PR-2.6: a Bonelli's Eagle-family bird paying [rodent] with
/// cards, the rest with a Rock Ptarmigan token. Playability counted the token
/// but the card-payment step did not, so the play had no legal step.
#[test]
fn rodent_cards_count_ptarmigan_tokens() {
    for eagle in ["Bonelli's Eagle", "Eastern Imperial Eagle"] {
        let mut s = all_sets(3);
        let p = s.active.0;
        put(&mut s, p, Habitat::Grassland, "Rock Ptarmigan", 0);
        s.players[p as usize].mat[Habitat::Grassland as usize][0].cached[Food::Seed as usize] = 1;
        // 3 [rodent]: 1 card + 1 [rodent] + 1 Ptarmigan token.
        s.players[p as usize].food = [0, 0, 0, 0, 1, 0];
        s.players[p as usize].mat[Habitat::Grassland as usize][0].eggs = 2; // egg cost of column 2 if needed
        let hand = set_hand(&mut s, p, &[eagle, "Mallard"]);
        let e = hand[0];
        assert!(steps(&s).contains(&Step::Card(e)), "{eagle} is playable with the token");
        step(&mut s, Step::Card(e));
        let h = home(eagle);
        if steps(&s).contains(&Step::Habitat(h)) {
            step(&mut s, Step::Habitat(h));
        }
        assert!(matches!(top(&s), Frame::PlayCards { .. }), "{:?}", top(&s));
        assert_eq!(steps(&s), vec![Step::Card(hand[1])], "the card must be paid; the token pays the rest");
        play_out(&mut s, |s| s.players[p as usize].birds().any(|(_, _, sl)| sl.bird == e.0));
        assert_eq!(cached(&s, p, Habitat::Grassland, 0, Food::Seed), 0, "the token paid");
        wingspan::invariants::validate(&s).unwrap();
    }
}

/// §OC-7.9 + §PR-2.1: Southern Cassowary played for free by a game-end
/// power (from `drawn`), replacing a forest bird. The replacement checked
/// the food cost of a normal play, and pushed a payment of a free play.
#[test]
fn free_cassowary_replaces_without_food() {
    for full in [true, false] {
        let mut s = all_sets(5);
        let p = s.active.0;
        let n = if full { 5 } else { 2 };
        for name in ["Wild Turkey", "Mourning Dove", "Spotted Towhee", "Hooded Warbler", "Blue Jay"].iter().take(n) {
            put(&mut s, p, Habitat::Forest, name, 0);
        }
        s.players[p as usize].food = [0; N_FOOD];
        let c = card("Southern Cassowary");
        detach(&mut s, c);
        s.drawn.insert(c);
        s.drawn_owner = Seat(p);
        s.stack.push(Frame::PlayPick { p: Seat(p), src: PlaySrc::Drawn(0, false) });
        assert!(steps(&s).contains(&Step::Card(c)), "a free play needs no food");
        step(&mut s, Step::Card(c));
        assert!(matches!(top(&s), Frame::PlayHabitat { .. }), "{:?}", top(&s));
        let ls = steps(&s);
        assert!(ls.contains(&Step::Slot(Habitat::Forest, 1)), "replacing is free too: {ls:?}");
        assert_eq!(ls.contains(&Step::Habitat(Habitat::Forest)), !full);
        step(&mut s, Step::Slot(Habitat::Forest, 1));
        assert!(!matches!(top(&s), Frame::PlayFood { .. }), "no payment for a free play");
        play_out(&mut s, |s| matches!(s.stack.top(), Some(Frame::ChooseAction)));
        assert_eq!(slot(&s, p, Habitat::Forest, 1).bird, c.0);
        assert_eq!(s.players[p as usize].birds_in(Habitat::Forest), n);
    }
}

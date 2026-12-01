//! Scenario helpers for rules tests.
#![allow(dead_code)]

use rand::rngs::SmallRng;
use rand::SeedableRng;
use wingspan::data::bird_by_name;
use wingspan::engine::{self, Node};
use wingspan::frame::{Frame, Step};
use wingspan::ids::*;
use wingspan::state::*;
use wingspan::Config;

pub fn card(name: &str) -> CardId {
    bird_by_name(name).unwrap_or_else(|| panic!("no bird named {name}"))
}

/// Play setup with a fixed policy (keep every bird, discard the lowest foods,
/// keep the first bonus card) until the first player's first ChooseAction.
pub fn to_first_turn(n: u8, seed: u64) -> GameState {
    to_first_turn_cfg(Config::core(n), seed)
}

/// `to_first_turn` with the European expansion in the game.
pub fn to_first_turn_eu(n: u8, seed: u64) -> GameState {
    to_first_turn_cfg(Config::with_sets(n, &[wingspan::data::Set::European]), seed)
}

/// `to_first_turn` with the Oceania expansion in the game.
pub fn to_first_turn_oc(n: u8, seed: u64) -> GameState {
    to_first_turn_cfg(Config::with_sets(n, &[wingspan::data::Set::Oceania]), seed)
}

pub fn to_first_turn_cfg(mut cfg: Config, seed: u64) -> GameState {
    let mut rng = SmallRng::seed_from_u64(seed);
    // Scenario tests step through every decision, forced or not.
    cfg.auto_forced = false;
    let mut s = engine::new_game(cfg);
    loop {
        if matches!(s.stack.top(), Some(Frame::ChooseAction)) {
            return s;
        }
        match engine::node(&s) {
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, o);
            }
            Node::Decision(_) => {
                let ls = engine::legal_steps(&s);
                let st = if ls.contains(&Step::Stop) { Step::Stop } else { ls[0] };
                engine::apply_step(&mut s, st);
            }
            Node::Terminal => panic!("game ended during setup"),
        }
    }
}

/// Remove a card from wherever it is (deck, discard, tray, any hand, limbo).
pub fn detach(s: &mut GameState, c: CardId) {
    s.deck.remove(c);
    s.discard.remove(c);
    s.limbo.remove(c);
    for k in 0..3 {
        if s.tray[k] == c.0 {
            s.tray[k] = NO_BIRD;
        }
    }
    for p in 0..MAX_PLAYERS {
        s.players[p].hand.remove(c);
        s.players[p].hand_public.remove(c);
    }
    for p in 0..MAX_PLAYERS {
        for h in 0..3 {
            for col in 0..ROW_LEN {
                assert_ne!(s.players[p].mat[h][col].bird, c.0, "detach of a bird on a mat");
            }
        }
    }
}

/// Put a bird on `p`'s mat at the end of row `h` with `eggs` eggs.
pub fn put(s: &mut GameState, p: u8, h: Habitat, name: &str, eggs: u8) -> usize {
    let c = card(name);
    detach(s, c);
    let pl = &mut s.players[p as usize];
    let col = pl.row_len[h as usize] as usize;
    pl.mat[h as usize][col] = MatSlot { bird: c.0, eggs, ..MatSlot::EMPTY };
    pl.row_len[h as usize] += 1;
    col
}

/// Put a sideways bird on `p`'s mat at the end of row `h` (covers 2 spaces).
pub fn put_wide(s: &mut GameState, p: u8, h: Habitat, name: &str, eggs: u8) -> usize {
    let col = put(s, p, h, name, eggs);
    s.players[p as usize].mat[h as usize][col].wide = true;
    col
}

pub fn give(s: &mut GameState, p: u8, name: &str) -> CardId {
    let c = card(name);
    detach(s, c);
    s.players[p as usize].hand.insert(c);
    c
}

pub fn clear_hand(s: &mut GameState, p: u8) {
    let h = s.players[p as usize].hand;
    for c in h.iter() {
        s.players[p as usize].hand.remove(c);
        s.discard.insert(c);
    }
    s.players[p as usize].hand_public = Default::default();
}

pub fn set_feeder(s: &mut GameState, faces: &[Face]) {
    s.feeder = [0; N_FACES];
    for &f in faces {
        s.feeder[f as usize] += 1;
    }
}

pub fn steps(s: &GameState) -> Vec<Step> {
    engine::legal_steps(s).to_vec()
}

pub fn step(s: &mut GameState, st: Step) {
    engine::apply_step(s, st);
}

pub fn top(s: &GameState) -> Frame {
    *s.stack.top().expect("empty stack")
}

pub const FOOD: Step = Step::Action(1);
pub const EGGS: Step = Step::Action(2);
pub const DRAW: Step = Step::Action(3);

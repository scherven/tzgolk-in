#![allow(dead_code)]
//! Helpers to set up rule scenarios by hand.
use brass::data::*;
use brass::engine::{self, Node, Step};
use brass::state::*;
use brass::Config;
use rand::rngs::SmallRng;
use rand::SeedableRng;

/// A game at its first decision, with every hand and the board emptied and
/// seat 0 to act with `actions` actions in the given era.
pub fn blank(n: u8, era: u8, actions: u8) -> GameState {
    let mut rng = SmallRng::seed_from_u64(0);
    let mut s = engine::new_game(Config::new(n));
    while engine::node(&s) == Node::Chance {
        let o = engine::sample_chance(&s, &mut rng);
        engine::apply_chance(&mut s, o);
    }
    for p in 0..n as usize {
        s.players[p].hand = [0; N_CARD];
        s.players[p].facedown = NONE;
    }
    s.deck = [0; N_CARD];
    s.discards = [0; N_CARD];
    s.era = era;
    s.round = 3;
    for p in 0..n {
        s.order[p as usize] = p;
    }
    s.turn = 0;
    s.actions = actions;
    s.stack = Stack::new();
    s.stack.push(Frame::Act);
    s
}

pub fn loc(name: &str) -> u8 {
    LOC_NAME.iter().position(|n| n.starts_with(name)).unwrap_or_else(|| panic!("no location {name}")) as u8
}

/// The k-th build space (0-based) in a location.
pub fn slot(l: u8, k: usize) -> u8 {
    (0..N_SLOT as u8).filter(|&i| slot_loc(i) == l).nth(k).expect("no such slot")
}

pub fn link(a: u8, b: u8) -> u8 {
    (0..N_LINK as u8)
        .find(|&l| line_locs(l).contains(&a) && line_locs(l).contains(&b))
        .unwrap_or_else(|| panic!("no line {} - {}", LOC_NAME[a as usize], LOC_NAME[b as usize]))
}

/// Put a tile of `ind` at `level` on `slot`.
pub fn put(s: &mut GameState, slot: u8, owner: u8, ind: u8, level: u8, flipped: bool, cubes: u8) {
    let tix = MAT[ind as usize].iter().position(|t| t.level == level).expect("no such level") as u8;
    s.slots[slot as usize] = Slot { owner, ind, tix, flipped, cubes };
}

/// Set seat p's mat so the next tile of `ind` is the first of `level`.
pub fn mat_at(s: &mut GameState, p: u8, ind: u8, level: u8) {
    s.players[p as usize].mat[ind as usize] = MAT[ind as usize].iter().position(|t| t.level == level).unwrap() as u8;
}

pub fn give(s: &mut GameState, p: u8, cards: &[u8]) {
    for &c in cards {
        s.players[p as usize].hand[c as usize] += 1;
    }
}

pub fn has(s: &GameState, st: Step) -> bool {
    engine::legal_steps(s).contains(&st)
}

pub fn builds(s: &GameState) -> Vec<(u8, u8, u8)> {
    engine::legal_steps(s)
        .into_iter()
        .filter_map(|st| match st {
            Step::Build { card, slot, ind } => Some((card, slot, ind)),
            _ => None,
        })
        .collect()
}

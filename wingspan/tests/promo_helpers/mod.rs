//! Shared helpers for the promo-pack tests (RULES-PROMOS). Each test file
//! does `mod common; mod promo_helpers; use promo_helpers::*;`.
#![allow(dead_code, unused_imports)]

pub use crate::common::*;
use rand::rngs::SmallRng;
use rand::SeedableRng;
pub use wingspan::data::{bird, Set};
pub use wingspan::engine::{self, Node};
pub use wingspan::frame::{DrawDest, Frame, Outcome, PlaySrc, RevealKind, Step};
pub use wingspan::ids::*;
pub use wingspan::power::{PFrame, XFrame};
pub use wingspan::state::*;

pub const PROMOS: [Set; 6] = [Set::PromoUs, Set::PromoCa, Set::PromoUk, Set::PromoNz, Set::PromoEurope, Set::PromoAsia];

/// A 3-player game with every promo pack, at the first player's first turn.
/// The goals are all "total birds" (no egg can hurt), and nothing is pending.
pub fn promo(seed: u64) -> GameState {
    promo_n(3, seed)
}

pub fn promo_n(n: u8, seed: u64) -> GameState {
    promo_sets(n, &PROMOS, seed)
}

pub fn promo_sets(n: u8, sets: &[Set], seed: u64) -> GameState {
    let mut s = to_first_turn_cfg(wingspan::Config::with_sets(n, sets), seed);
    s.goals = [wingspan::data::Goal::TotalBirds; 4];
    s
}

/// A habitat the bird can live in (the first: forest, grassland, wetland).
pub fn home(name: &str) -> Habitat {
    let b = bird(card(name));
    *HABITATS.iter().find(|&&h| b.lives_in(h)).unwrap()
}

/// The action that activates row `h`.
pub fn action_for(h: Habitat) -> Step {
    match h {
        Habitat::Forest => FOOD,
        Habitat::Grassland => EGGS,
        Habitat::Wetland => DRAW,
    }
}

pub fn rng() -> SmallRng {
    SmallRng::seed_from_u64(99)
}

/// Resolve chance and decline every optional step until `pred` holds.
pub fn drive_until(s: &mut GameState, pred: impl Fn(&GameState) -> bool) {
    let mut r = rng();
    for _ in 0..800 {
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
                    ls[0]
                };
                step(s, st);
            }
            Node::Terminal => panic!("game over"),
        }
    }
    panic!("condition never reached; top {:?}", top(s));
}

/// Resolve chance events (sampled) until a decision.
pub fn chances(s: &mut GameState) {
    let mut r = rng();
    while engine::node(s) == Node::Chance {
        let o = engine::sample_chance(s, &mut r);
        engine::apply_chance(s, o);
    }
}

/// Apply a chosen chance outcome.
pub fn force(s: &mut GameState, o: Outcome) {
    assert_eq!(engine::node(s), Node::Chance, "{:?}", top(s));
    engine::apply_chance(s, o);
}

/// The pending deck draw draws `name` (put back into the deck first).
pub fn draw_this(s: &mut GameState, name: &str) {
    let c = card(name);
    detach(s, c);
    s.deck.insert(c);
    force(s, Outcome::Card(c));
}

pub fn is_offer(s: &GameState) -> bool {
    matches!(top(s), Frame::OfferBrown { .. })
}

pub fn turn_over(s: &GameState) -> bool {
    matches!(top(s), Frame::ChooseAction | Frame::EndTurn | Frame::DrawDeck { dest: DrawDest::Tray(_) })
}

/// Put `name` as the first bird of its home row of the active player.
pub fn at_offer(name: &str, seed: u64) -> (GameState, u8, Habitat) {
    let mut s = promo(seed);
    let p = s.active.0;
    let h = home(name);
    put(&mut s, p, h, name, 0);
    (s, p, h)
}

/// Take the action of row `h` and accept the brown power offered there.
pub fn activate(s: &mut GameState, h: Habitat) {
    step(s, action_for(h));
    drive_until(s, is_offer);
    step(s, Step::Yes);
}

/// Take the action of row `h`: is a brown power offered?
pub fn offered(s: &mut GameState, h: Habitat) -> bool {
    step(s, action_for(h));
    drive_until(s, |s| is_offer(s) || turn_over(s));
    is_offer(s)
}

pub fn food(s: &GameState, p: u8) -> [u8; N_FOOD] {
    s.players[p as usize].food
}

pub fn slot(s: &GameState, p: u8, h: Habitat, c: usize) -> MatSlot {
    *s.players[p as usize].slot(h, c)
}

pub fn cached(s: &GameState, p: u8, h: Habitat, c: usize, f: Food) -> u8 {
    slot(s, p, h, c).cached[f as usize]
}

pub fn set_hand(s: &mut GameState, p: u8, names: &[&str]) -> Vec<CardId> {
    clear_hand(s, p);
    names.iter().map(|n| give(s, p, n)).collect()
}

/// Give `p` the food to pay `name`'s printed cost (wild paid with [seed]).
pub fn afford(s: &mut GameState, p: u8, name: &str) {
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

/// Pay through the habitat, egg and food choices (first option each).
pub fn pay_through(s: &mut GameState, h: Habitat) {
    loop {
        match top(s) {
            Frame::PlayHabitat { .. } => {
                if steps(s).contains(&Step::Habitat(h)) {
                    step(s, Step::Habitat(h))
                } else {
                    let st = steps(s)[0];
                    step(s, st)
                }
            }
            Frame::PlayEggs { .. } | Frame::PlayFood { .. } => {
                let st = steps(s)[0];
                step(s, st);
            }
            Frame::PlayCards { .. } => step(s, Step::Stop),
            _ => return,
        }
    }
}

/// The active player `p` plays `name` (given and afforded) into `h`.
pub fn play(s: &mut GameState, p: u8, name: &str, h: Habitat) {
    let c = give(s, p, name);
    afford(s, p, name);
    step(s, Step::Card(c));
    pay_through(s, h);
}

pub fn accept_white(s: &mut GameState) {
    assert!(matches!(top(s), Frame::Power(PFrame::OfferWhite { .. })), "{:?}", top(s));
    step(s, Step::Yes);
}

/// Jump to the end of the current round, `first` first; resolves to the
/// first decision.
pub fn round_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.first = Seat(first);
    s.active = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
}

/// Jump to the game end (round 4's end), `first` first.
pub fn game_end(s: &mut GameState, first: u8) {
    while s.stack.pop().is_some() {}
    s.round = 3;
    s.first = Seat(first);
    s.active = Seat(first);
    s.stack.push(Frame::RoundEnd);
    engine::settle(s);
    chances(s);
}

/// Wait for `p`'s round-end / game-end pick and choose the bird at (h, c).
pub fn teal_slot(s: &mut GameState, p: u8, h: Habitat, c: u8) {
    drive_until(s, |s| {
        matches!(top(s), Frame::TealPick { p: q, .. } if q.0 == p) || matches!(top(s), Frame::YellowPick { p: q, .. } if q.0 == p)
    });
    step(s, Step::Slot(h, c));
}

/// Is a promo frame on top?
pub fn top_x(s: &GameState) -> Option<XFrame> {
    match top(s) {
        Frame::Power(PFrame::Promo(x)) => Some(x),
        _ => None,
    }
}

pub fn seat_after(s: &GameState, p: u8) -> u8 {
    (p + 1) % s.n()
}

pub fn seat_before(s: &GameState, p: u8) -> u8 {
    (p + s.n() - 1) % s.n()
}

pub fn bonus_id(name: &str) -> BonusId {
    BonusId(wingspan::data::BONUS_CARDS.iter().position(|b| b.name == name).unwrap_or_else(|| panic!("no bonus {name}")) as u8)
}

/// Take bonus card `b` out of wherever it is.
pub fn bonus_detach(s: &mut GameState, b: BonusId) {
    s.bonus_deck.remove(b);
    s.bonus_discard.remove(b);
    s.bonus_limbo.remove(b);
    s.shared_bonus.remove(b);
    for p in 0..MAX_PLAYERS {
        s.players[p].bonus.remove(b);
    }
}

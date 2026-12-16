//! Strategy plans (`plan=K`, `plank=S` agent options): a round-by-round bias
//! on the searcher's own decisions, as a multiplicative tilt of the priors
//! (`exp(S * level)`, renormalised) wherever its own moves are expanded. The
//! opponent is modelled as usual. Plan 0 = none.
//!
//! Levels are per round (1-4) for: the turn's action (play a bird / gain food
//! / lay eggs / draw cards), playing a brown-power bird, the habitat a bird
//! goes in, the habitat-bonus upgrades (forest card -> food, grassland food
//! -> egg, wetland egg -> card) and using a brown power when offered.
//!
//! Second-order effects: every choice of a bird card (keeping one at setup,
//! taking one from the tray, discarding one for food or at the end of a turn,
//! playing one) is tilted by the bird's *affinity* to the plan: the row it
//! would go in (forest serves a food plan, grassland eggs, wetland cards, plus
//! the habitat levels), a brown power, its food cost (`cheap`) and its points.
//! Cards kept in hand are judged by this round's and the next round's levels,
//! so a food plan keeps a 1-cost forest bird over a high-point one.

use crate::data::{self, PowerColor};
use crate::frame::{ActionKind, Frame, Step};
use crate::ids::Habitat;
use crate::state::GameState;

#[derive(Clone, Copy, Debug, Default)]
pub struct Levels {
    pub bird: f32,
    pub food: f32,
    pub eggs: f32,
    pub cards: f32,
    pub brown_bird: f32,
    pub hab: [f32; 3], // forest, grassland, wetland
    pub up_food: f32,
    pub up_egg: f32,
    pub up_card: f32,
    pub brown_use: f32,
    /// Affinity for cheap birds: + for 0-1 food, - for 3+.
    pub cheap: f32,
    /// Affinity for high-point birds.
    pub points: f32,
}

pub struct Plan {
    pub name: &'static str,
    pub rounds: [Levels; 4],
}

const Z: Levels = Levels {
    bird: 0.0, food: 0.0, eggs: 0.0, cards: 0.0, brown_bird: 0.0, hab: [0.0; 3],
    up_food: 0.0, up_egg: 0.0, up_card: 0.0, brown_use: 0.0, cheap: 0.0, points: 0.0,
};

/// The plans, by `plan=K` (1-based).
pub const PLANS: &[Plan] = &[
    // 1: early cards and food; mid game brown-power birds in the egg row
    //    (grassland); late game eggs.
    Plan { name: "engine", rounds: [
        Levels { cards: 1.0, food: 1.0, brown_use: 1.0, cheap: 1.0, ..Z },
        Levels { bird: 1.0, brown_bird: 1.0, hab: [0.0, 1.0, 0.0], brown_use: 1.0, cheap: 0.5, ..Z },
        Levels { bird: 0.5, brown_bird: 0.5, eggs: 0.5, hab: [0.0, 0.5, 0.0], brown_use: 1.0, ..Z },
        Levels { eggs: 1.5, up_egg: 1.0, brown_use: 1.0, ..Z },
    ] },
    // 2: eggs all game.
    Plan { name: "eggs", rounds: [
        Levels { eggs: 1.0, up_egg: 1.0, hab: [0.0, 0.5, 0.0], ..Z },
        Levels { eggs: 1.0, up_egg: 1.0, hab: [0.0, 0.5, 0.0], ..Z },
        Levels { eggs: 1.0, up_egg: 1.0, hab: [0.0, 0.5, 0.0], ..Z },
        Levels { eggs: 1.0, up_egg: 1.0, hab: [0.0, 0.5, 0.0], ..Z },
    ] },
    // 3: play birds all game.
    Plan { name: "birds", rounds: [
        Levels { bird: 1.0, food: 0.5, points: 1.0, ..Z },
        Levels { bird: 1.0, food: 0.5, points: 1.0, ..Z },
        Levels { bird: 1.0, points: 1.0, ..Z },
        Levels { bird: 1.0, points: 1.0, ..Z },
    ] },
    // 4: brown-power engine all game.
    Plan { name: "brown", rounds: [
        Levels { brown_bird: 1.5, brown_use: 1.5, up_card: 0.5, ..Z },
        Levels { brown_bird: 1.5, brown_use: 1.5, up_card: 0.5, ..Z },
        Levels { brown_bird: 1.5, brown_use: 1.5, up_card: 0.5, ..Z },
        Levels { brown_bird: 1.0, brown_use: 1.5, eggs: 0.5, ..Z },
    ] },
    // 5: their net's habits (xarena profile): little food, decline the
    //    grassland upgrade, take the wetland one, brown powers and birds.
    Plan { name: "theirs", rounds: [
        Levels { food: -1.0, up_egg: -1.0, up_card: 1.0, brown_bird: 1.0, brown_use: 1.0, ..Z },
        Levels { food: -1.0, eggs: 0.5, up_egg: -1.0, up_card: 1.0, brown_bird: 1.0, brown_use: 1.0, ..Z },
        Levels { food: -1.0, eggs: 0.5, up_egg: -1.0, up_card: 1.0, brown_bird: 1.0, brown_use: 1.0, ..Z },
        Levels { food: -1.0, eggs: 0.5, bird: 0.5, up_egg: -1.0, up_card: 1.0, brown_use: 1.0, ..Z },
    ] },
];

const _: () = assert!(crate::encode::OFF_PLAN + PLANS.len() <= crate::encode::D_DENSE, "plans must fit the dense tail");

pub fn plan(k: u8) -> Option<&'static Plan> {
    if k == 0 { None } else { PLANS.get(k as usize - 1) }
}

fn hab_i(h: Habitat) -> usize {
    match h {
        Habitat::Forest => 0,
        Habitat::Grassland => 1,
        _ => 2,
    }
}

/// How well bird `c` serves the plan's levels `l` (0 = neutral).
pub fn affinity(l: &Levels, c: crate::ids::CardId) -> f32 {
    let b = data::bird(c);
    let rows = [l.food + l.hab[0], l.eggs + l.hab[1], l.cards + l.hab[2]];
    let hab = [Habitat::Forest, Habitat::Grassland, Habitat::Wetland]
        .iter()
        .enumerate()
        .filter(|(_, &h)| b.lives_in(h))
        .map(|(i, _)| rows[i])
        .fold(f32::NEG_INFINITY, f32::max);
    let hab = if hab.is_finite() { hab } else { 0.0 };
    let cost: u32 = b.cost.food.iter().map(|&x| x as u32).sum::<u32>() + b.cost.wild as u32;
    let cheap = (2.0 - cost.min(4) as f32) / 2.0;
    let brown = if b.color == PowerColor::Brown { l.brown_bird } else { 0.0 };
    hab + brown + l.cheap * cheap + l.points * (b.points as f32 - 4.0) / 4.0
}

/// This round's and the next round's levels, averaged (for cards kept in hand).
fn ahead(p: &Plan, round: usize) -> Levels {
    let (a, b) = (&p.rounds[round.min(3)], &p.rounds[(round + 1).min(3)]);
    let m = |x: f32, y: f32| (x + y) / 2.0;
    Levels {
        bird: m(a.bird, b.bird), food: m(a.food, b.food), eggs: m(a.eggs, b.eggs), cards: m(a.cards, b.cards),
        brown_bird: m(a.brown_bird, b.brown_bird),
        hab: [m(a.hab[0], b.hab[0]), m(a.hab[1], b.hab[1]), m(a.hab[2], b.hab[2])],
        up_food: m(a.up_food, b.up_food), up_egg: m(a.up_egg, b.up_egg), up_card: m(a.up_card, b.up_card),
        brown_use: m(a.brown_use, b.brown_use), cheap: m(a.cheap, b.cheap), points: m(a.points, b.points),
    }
}

/// The plan's level for taking `step` in `s` (0 = no opinion).
pub fn level(p: &Plan, s: &GameState, step: Step) -> f32 {
    let r = (s.round as usize).min(3);
    let l = &p.rounds[r];
    let keep = || ahead(p, r);
    match (s.stack.top(), step) {
        // Second order: which birds to keep, take, discard.
        (Some(Frame::SetupDiscardBird { .. }), Step::Card(c)) => -affinity(&keep(), c),
        (Some(Frame::DrawCards { .. }), Step::Card(c)) => affinity(&keep(), c),
        (Some(Frame::FoodBonus { .. }), Step::Card(c)) => l.up_food - affinity(&keep(), c),
        (Some(Frame::EndTurnDiscard { .. }), Step::Card(c)) => -affinity(&keep(), c),
        (Some(Frame::ChooseAction), Step::Card(c)) => l.bird + affinity(l, c),
        (Some(Frame::ChooseAction), Step::Action(a)) => {
            if a == ActionKind::GainFood as u8 {
                l.food
            } else if a == ActionKind::LayEggs as u8 {
                l.eggs
            } else if a == ActionKind::DrawCards as u8 {
                l.cards
            } else {
                l.bird
            }
        }
        (Some(Frame::PlayPick { .. }), Step::Card(c)) => affinity(l, c),
        (Some(Frame::PlayHabitat { .. }), Step::Habitat(h)) => l.hab[hab_i(h)],
        (Some(Frame::FoodBonus { .. }), st) if st != Step::Stop => l.up_food,
        (Some(Frame::EggBonus { .. }), st) if st != Step::Stop => l.up_egg,
        (Some(Frame::CardBonus { .. }), st) if st != Step::Stop => l.up_card,
        (Some(Frame::OfferBrown { .. }), Step::Yes) => l.brown_use,
        _ => 0.0,
    }
}

/// Tilt `priors` (aligned with `legal`) by exp(strength * level), renormalised.
pub fn tilt(p: &Plan, strength: f32, s: &GameState, legal: &[Step], priors: &mut [f32]) {
    let mut sum = 0.0;
    for (pr, &st) in priors.iter_mut().zip(legal) {
        let lv = level(p, s, st);
        if lv != 0.0 {
            *pr *= (strength * lv).exp();
        }
        sum += *pr;
    }
    if sum > 0.0 {
        for pr in priors.iter_mut() {
            *pr /= sum;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::CardId;

    fn cost(c: CardId) -> u32 {
        let b = data::bird(c);
        b.cost.food.iter().map(|&x| x as u32).sum::<u32>() + b.cost.wild as u32
    }

    /// The second-order example: under the engine plan's food-and-cards
    /// opening, a 1-cost forest bird is kept over a high-point bird that
    /// cannot go in the forest.
    #[test]
    fn food_plan_keeps_cheap_forest_bird() {
        let ids: Vec<CardId> = (0..data::N_CORE_BIRDS as u16).map(CardId).collect();
        let cheap_forest = *ids
            .iter()
            .find(|&&c| cost(c) == 1 && data::bird(c).lives_in(Habitat::Forest) && data::bird(c).points <= 4 && data::bird(c).color != PowerColor::Brown)
            .unwrap();
        let big = *ids
            .iter()
            .find(|&&c| data::bird(c).points >= 8 && !data::bird(c).lives_in(Habitat::Forest) && data::bird(c).color != PowerColor::Brown)
            .unwrap();
        let p = plan(1).unwrap();
        let keep = ahead(p, 0);
        let (a, b) = (affinity(&keep, cheap_forest), affinity(&keep, big));
        assert!(a > b, "{} {a} vs {} {b}", data::bird(cheap_forest).name, data::bird(big).name);
        // The birds plan prefers the high-point bird.
        let keep3 = ahead(plan(3).unwrap(), 0);
        assert!(affinity(&keep3, big) > affinity(&keep3, cheap_forest));
    }
}

#[cfg(test)]
mod dims {
    #[test]
    fn print_dims() {
        eprintln!("D_USED {} D_DENSE {}", crate::encode::D_USED, crate::encode::D_DENSE);
    }
}

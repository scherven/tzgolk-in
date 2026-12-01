//! End-of-round goals (RULES-CORE §9) and final scoring (§8, §10).

use crate::data::powers::Power;
use crate::data::{self, bird, BonusCount, Goal, PowerColor, BONUS_CARDS, GREEN_POINTS};
use crate::ids::*;
use crate::power;
use crate::state::{GameState, GoalSide, MatSlot, Player, ROW_LEN};

/// Does this bird count double toward bird-counting end-of-round goals
/// (Cetti's Warbler family, RULES-EUROPEAN §EU-5.2)?
fn weight(card: u16) -> u32 {
    let b = bird(CardId(card));
    if b.color == PowerColor::Teal && power::power_of(CardId(card)) == Power::CountsDouble {
        2
    } else {
        1
    }
}

/// The colour a bird shows for Behaviorist / Ethologist: no power counts as
/// white (§EU-6.1, §EU-6.5).
fn colour(card: u16) -> PowerColor {
    match bird(CardId(card)).color {
        PowerColor::NoPower => PowerColor::White,
        c => c,
    }
}

fn colour_bit(card: u16) -> u8 {
    1 << colour(card) as u8
}

/// Birds counted for a goal that counts birds: a bird that counts double
/// counts 2 (§EU-5.2).
fn count_birds(pl: &Player, f: impl Fn(&MatSlot) -> bool) -> u32 {
    pl.birds().filter(|(_, _, s)| f(s)).map(|(_, _, s)| weight(s.bird)).sum()
}

/// A player's count for a goal (RULES-CORE §9.1, RULES-EUROPEAN §EU-5).
pub fn goal_count(pl: &Player, g: Goal) -> u32 {
    match g {
        Goal::BirdsIn(h) => (0..pl.birds_in(h)).map(|c| weight(pl.slot(h, c).bird)).sum(),
        Goal::EggsIn(h) => (0..pl.birds_in(h)).map(|c| pl.slot(h, c).eggs as u32).sum(),
        Goal::EggsInNest(n) => pl
            .birds()
            .filter(|(_, _, s)| bird(CardId(s.bird)).nest.matches(n))
            .map(|(_, _, s)| s.eggs as u32)
            .sum(),
        Goal::NestBirdsWithEgg(n) => count_birds(pl, |s| s.eggs > 0 && bird(CardId(s.bird)).nest.matches(n)),
        Goal::EggSets => HABITATS
            .iter()
            .map(|&h| goal_count(pl, Goal::EggsIn(h)))
            .min()
            .unwrap(),
        Goal::TotalBirds => count_birds(pl, |_| true),
        // ---- European (§EU-5.1) ----
        Goal::FoodInSupply => pl.total_food(),
        Goal::CardsInHand => pl.hand.len(),
        Goal::BirdsWorthOver4 => count_birds(pl, |s| bird(CardId(s.bird)).points > 4),
        Goal::BirdsNoEggs => count_birds(pl, |s| s.eggs == 0),
        Goal::BirdsInOneRow => HABITATS.iter().map(|&h| goal_count(pl, Goal::BirdsIn(h))).max().unwrap(),
        Goal::FilledColumns => HABITATS.iter().map(|&h| pl.spaces_in(h) as u32).min().unwrap(),
        Goal::BrownPowers => count_birds(pl, |s| bird(CardId(s.bird)).color == PowerColor::Brown),
        Goal::WhiteOrNoPower => count_birds(pl, |s| colour(s.bird) == PowerColor::White),
        Goal::BirdsWithTucked => count_birds(pl, |s| s.tucked > 0),
        Goal::FoodCostOfPlayed => pl.birds().map(|(_, _, s)| food_cost_count(&bird(CardId(s.bird)).cost)).sum(),
    }
}

/// Printed food cost as a number of food: "/" costs count 1 (§EU-5.1).
pub fn food_cost_count(c: &data::Cost) -> u32 {
    if c.is_free() {
        0
    } else if c.either {
        1
    } else {
        c.food.iter().map(|&n| n as u32).sum::<u32>() + c.wild as u32
    }
}

/// Points each seat scores for round `round`'s goal (RULES-CORE §9.2–9.3).
pub fn goal_points(s: &GameState, round: usize) -> [u8; MAX_PLAYERS] {
    let g = s.goals[round];
    let n = s.n() as usize;
    let mut counts = [0u32; MAX_PLAYERS];
    for p in 0..n {
        counts[p] = goal_count(&s.players[p], g);
    }
    let mut out = [0u8; MAX_PLAYERS];
    match s.cfg.goal_side {
        GoalSide::Blue => {
            for p in 0..n {
                out[p] = counts[p].min(5) as u8;
            }
        }
        GoalSide::Green => {
            let table = GREEN_POINTS[round];
            let place_pts = |place: usize| -> u32 { table.get(place).copied().unwrap_or(0) as u32 };
            // Rank players with count >= 1; equal counts share places.
            let mut place = 0usize;
            let mut remaining: Vec<usize> = (0..n).filter(|&p| counts[p] >= 1).collect();
            while !remaining.is_empty() {
                let best = remaining.iter().map(|&p| counts[p]).max().unwrap();
                let tied: Vec<usize> = remaining.iter().copied().filter(|&p| counts[p] == best).collect();
                let k = tied.len();
                let sum: u32 = (place..place + k).map(place_pts).sum();
                let each = sum / k as u32; // rounded down (RB p.11)
                for &p in &tied {
                    out[p] = each as u8;
                }
                place += k;
                remaining.retain(|p| counts[*p] != best);
            }
        }
    }
    out
}

/// Count for one bonus card (RULES-CORE §8.3).
pub fn bonus_count(pl: &Player, b: BonusId) -> u32 {
    let def = &BONUS_CARDS[b.0 as usize];
    match def.count {
        BonusCount::Flag(f) => pl.birds().filter(|(_, _, s)| bird(CardId(s.bird)).has_bonus_flag(f)).count() as u32,
        BonusCount::EggsAtLeast(k) => pl.birds().filter(|(_, _, s)| s.eggs >= k).count() as u32,
        BonusCount::FewestHabitat => HABITATS.iter().map(|&h| pl.birds_in(h) as u32).min().unwrap(),
        BonusCount::InHand => pl.hand.len(),
        BonusCount::Tucked => pl.birds().filter(|(_, _, s)| s.tucked > 0).count() as u32,
        BonusCount::ColourColumns => (0..ROW_LEN)
            .filter(|&col| {
                let mut bits = 0u8;
                for h in HABITATS {
                    match pl.bird_at_space(h, col) {
                        Some(c) => bits |= colour_bit(pl.slot(h, c).bird),
                        None => return false,
                    }
                }
                bits.count_ones() == 3
            })
            .count() as u32,
        BonusCount::ColoursInOneRow => HABITATS
            .iter()
            .map(|&h| (0..pl.birds_in(h)).fold(0u8, |m, c| m | colour_bit(pl.slot(h, c).bird)).count_ones())
            .max()
            .unwrap(),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Breakdown {
    pub birds: u32,
    pub bonus: u32,
    pub goals: u32,
    pub eggs: u32,
    pub cached: u32,
    pub tucked: u32,
}

impl Breakdown {
    pub fn total(&self) -> u32 {
        self.birds + self.bonus + self.goals + self.eggs + self.cached + self.tucked
    }
}

/// Score as it would stand if the game ended now (RULES-CORE §10.1).
pub fn breakdown(s: &GameState, p: Seat) -> Breakdown {
    let pl = s.player(p);
    let mut b = Breakdown::default();
    for (_, _, slot) in pl.birds() {
        b.birds += data::bird(CardId(slot.bird)).points as u32;
        b.eggs += slot.eggs as u32;
        b.cached += slot.cached_total();
        b.tucked += slot.tucked as u32;
    }
    for id in pl.bonus.iter() {
        b.bonus += BONUS_CARDS[id.0 as usize].vp.score(bonus_count(pl, id));
    }
    b.goals = pl.goal_points.iter().map(|&g| g as u32).sum();
    b
}

pub fn scores(s: &GameState) -> [u32; MAX_PLAYERS] {
    let mut out = [0; MAX_PLAYERS];
    for p in s.seats() {
        out[p.idx()] = breakdown(s, p).total();
    }
    out
}

/// Win share per seat at game end (RULES-CORE §10.2, Q10): most points, then
/// most unused food; remaining ties split the win equally.
pub fn win_share(s: &GameState) -> [f32; MAX_PLAYERS] {
    let sc = scores(s);
    let key = |p: usize| (sc[p], s.players[p].total_food());
    let n = s.n() as usize;
    let best = (0..n).map(key).max().unwrap();
    let winners: Vec<usize> = (0..n).filter(|&p| key(p) == best).collect();
    let mut out = [0.0; MAX_PLAYERS];
    for &p in &winners {
        out[p] = 1.0 / winners.len() as f32;
    }
    out
}

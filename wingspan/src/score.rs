//! End-of-round goals (RULES-CORE §9) and final scoring (§8, §10).

use crate::data::{self, bird, BonusCount, Goal, BONUS_CARDS, GREEN_POINTS};
use crate::ids::*;
use crate::state::{GameState, GoalSide, Player};

/// A player's count for a goal (RULES-CORE §9.1).
pub fn goal_count(pl: &Player, g: Goal) -> u32 {
    match g {
        Goal::BirdsIn(h) => pl.birds_in(h) as u32,
        Goal::EggsIn(h) => (0..pl.birds_in(h)).map(|c| pl.slot(h, c).eggs as u32).sum(),
        Goal::EggsInNest(n) => pl
            .birds()
            .filter(|(_, _, s)| bird(CardId(s.bird)).nest.matches(n))
            .map(|(_, _, s)| s.eggs as u32)
            .sum(),
        Goal::NestBirdsWithEgg(n) => pl
            .birds()
            .filter(|(_, _, s)| s.eggs > 0 && bird(CardId(s.bird)).nest.matches(n))
            .count() as u32,
        Goal::EggSets => HABITATS
            .iter()
            .map(|&h| goal_count(pl, Goal::EggsIn(h)))
            .min()
            .unwrap(),
        Goal::TotalBirds => pl.total_birds() as u32,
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

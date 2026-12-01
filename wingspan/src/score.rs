//! End-of-round goals (RULES-CORE §9) and final scoring (§8, §10).

use crate::data::powers::Power;
use crate::data::{self, bird, hum, Beak, BonusCount, Goal, Nest, PowerColor, BONUS_CARDS, GREEN_POINTS};
use crate::hum::{icons_reached, token_value, track_points};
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

/// Hummingbirds on `pl`'s mat (Americas) that `f` admits: they count as
/// birds for goals and bonus cards (RULES-AMERICAS §AM-2.7).
fn hums_where(pl: &Player, f: impl Fn(&data::HumDef) -> bool) -> u32 {
    pl.hum.iter().filter(|&&x| x != crate::state::NO_HUM && f(hum(x))).count() as u32
}

/// A player's count for a goal (RULES-CORE §9.1, RULES-EUROPEAN §EU-5,
/// RULES-AMERICAS §AM-4): the green side's value, at least 0.
pub fn goal_count(pl: &Player, g: Goal) -> u32 {
    goal_value(pl, g).max(0) as u32
}

/// A player's value for a goal; may be negative (hummingbird points).
pub fn goal_value(pl: &Player, g: Goal) -> i32 {
    match g {
        Goal::HumPoints => track_points(pl),
        Goal::HumGroup(k) => pl.track[k as usize] as i32,
        _ => goal_count_birds(pl, g) as i32,
    }
}

/// Does `pl` take part in the green ranking of goal `g` (RULES-CORE §9.2:
/// at least 1 of the item; hummingbird goals: moved up the track at least
/// once, even with 0 or fewer points, AE p.8)?
pub fn goal_eligible(pl: &Player, g: Goal) -> bool {
    match g {
        Goal::HumPoints => pl.track.iter().any(|&x| x > 0),
        Goal::HumGroup(k) => pl.track[k as usize] > 0,
        _ => goal_value(pl, g) >= 1,
    }
}

/// Blue-side points for goal `g`: 1 per item, max 5 (RULES-CORE §9.3); egg
/// limits count per 5; hummingbird goals count token points (AE p.8).
pub fn goal_blue(pl: &Player, g: Goal) -> u32 {
    let v = match g {
        Goal::EggLimits => goal_value(pl, g) / 5,
        Goal::HumGroup(k) => {
            if pl.track[k as usize] > 0 {
                token_value(pl.track[k as usize])
            } else {
                0
            }
        }
        Goal::HumPoints => {
            if pl.track.iter().any(|&x| x > 0) {
                pl.track.iter().map(|&x| token_value(x)).max().unwrap()
            } else {
                0
            }
        }
        _ => goal_value(pl, g),
    };
    v.clamp(0, 5) as u32
}

fn goal_count_birds(pl: &Player, g: Goal) -> u32 {
    match g {
        Goal::BirdsIn(h) => (0..pl.birds_in(h)).map(|c| weight(pl.slot(h, c).bird)).sum::<u32>() + pl.has_hum(h) as u32,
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
        Goal::TotalBirds => count_birds(pl, |_| true) + pl.hums() as u32,
        // ---- European (§EU-5.1) ----
        Goal::FoodInSupply => pl.total_food(),
        Goal::CardsInHand => pl.hand.len(),
        Goal::BirdsWorthOver4 => count_birds(pl, |s| bird(CardId(s.bird)).points > 4),
        // A hummingbird has no eggs ([DECISION] M6).
        Goal::BirdsNoEggs => count_birds(pl, |s| s.eggs == 0) + pl.hums() as u32,
        Goal::BirdsInOneRow => HABITATS.iter().map(|&h| goal_count(pl, Goal::BirdsIn(h))).max().unwrap(),
        // The 3 hummingbird spaces are a column of the mat ([DECISION] M6).
        Goal::FilledColumns => HABITATS.iter().map(|&h| pl.spaces_in(h) as u32).min().unwrap() + (pl.hums() == 3) as u32,
        Goal::BrownPowers => count_birds(pl, |s| bird(CardId(s.bird)).color == PowerColor::Brown),
        // Hummingbirds are white with no power (AE p.6).
        Goal::WhiteOrNoPower => count_birds(pl, |s| colour(s.bird) == PowerColor::White) + pl.hums() as u32,
        Goal::BirdsWithTucked => count_birds(pl, |s| s.tucked > 0),
        Goal::FoodCostOfPlayed => pl.birds().map(|(_, _, s)| food_cost_count(&bird(CardId(s.bird)).cost)).sum(),
        // ---- Oceania (§OC-5) ----
        Goal::CubesOnPlayBird => pl.cubes_on[0] as u32,
        Goal::BirdsWorthAtMost3 => count_birds(pl, |s| bird(CardId(s.bird)).points <= 3) + pl.hums() as u32,
        Goal::BeakLeft => {
            count_birds(pl, |s| matches!(bird(CardId(s.bird)).beak, Beak::Left | Beak::LeftLeft | Beak::Both))
                + hums_where(pl, |d| matches!(d.beak, Beak::Left | Beak::LeftLeft | Beak::Both))
        }
        Goal::BeakRight => {
            count_birds(pl, |s| matches!(bird(CardId(s.bird)).beak, Beak::Right | Beak::Both))
                + hums_where(pl, |d| matches!(d.beak, Beak::Right | Beak::Both))
        }
        Goal::FoodInCost(mask) => pl.birds().map(|(_, _, s)| food_icons(&bird(CardId(s.bird)).cost, mask)).sum(),
        Goal::NoGoal => 0,
        // ---- Americas (§AM-4) ----
        Goal::EvenPoints => count_birds(pl, |s| bird(CardId(s.bird)).points % 2 == 0) + pl.hums() as u32,
        Goal::OddPoints => count_birds(pl, |s| bird(CardId(s.bird)).points % 2 == 1),
        Goal::DistinctPoints => {
            let mut seen = 0u32;
            for (_, _, s) in pl.birds() {
                seen |= 1 << bird(CardId(s.bird)).points;
            }
            if pl.hums() > 0 {
                seen |= 1; // a hummingbird may count as 0 (AE p.8)
            }
            seen.count_ones()
        }
        Goal::EggLimits => pl.birds().map(|(_, _, s)| bird(CardId(s.bird)).egg_limit as u32).sum(),
        Goal::HumPoints | Goal::HumGroup(_) => goal_value(pl, g).max(0) as u32,
    }
}

/// Icons of the foods in `mask` in a printed cost; a "/" cost counts at most
/// 1; wild and nectar icons never count (RULES-OCEANIA §OC-5.1, OE p.11).
pub fn food_icons(c: &data::Cost, mask: u8) -> u32 {
    let n: u32 = (0..5).filter(|&i| mask >> i & 1 == 1).map(|i| c.food[i] as u32).sum();
    if c.either {
        n.min(1)
    } else {
        n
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
    if g == Goal::NoGoal {
        return [0; MAX_PLAYERS]; // nobody scores (§OC-5.1)
    }
    let mut counts = [0i32; MAX_PLAYERS];
    for p in 0..n {
        counts[p] = goal_value(&s.players[p], g);
    }
    let mut out = [0u8; MAX_PLAYERS];
    match s.cfg.goal_side {
        GoalSide::Blue => {
            for p in 0..n {
                out[p] = goal_blue(&s.players[p], g) as u8;
            }
        }
        GoalSide::Green => {
            let table = GREEN_POINTS[round];
            let place_pts = |place: usize| -> u32 { table.get(place).copied().unwrap_or(0) as u32 };
            // Rank eligible players (count >= 1, or moved on the track);
            // equal counts share places.
            let mut place = 0usize;
            let mut remaining: Vec<usize> = (0..n).filter(|&p| goal_eligible(&s.players[p], g)).collect();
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

/// `bonus_count` in game `s`: with the promo packs, Coppersmith Barbet
/// qualifies for Photographer when Additional Asian Avians is in play, and at
/// game end (`fin`) a Western Yellow Wagtail counts double for the cards that
/// count birds it qualifies for (RULES-PROMOS §PR-3.2, [DECISION] P10).
pub fn bonus_count_in(s: &GameState, pl: &Player, b: BonusId, fin: bool) -> u32 {
    let mut n = bonus_count(pl, b);
    if !s.cfg.promos() {
        return n;
    }
    let def = &BONUS_CARDS[b.0 as usize];
    if s.cfg.has_set(data::Set::PromoAsia) && def.count == BonusCount::Flag(data::BonusFlag::Photographer) {
        n += pl.birds().filter(|(_, _, sl)| data::bird(CardId(sl.bird)).name == "Coppersmith Barbet").count() as u32;
    }
    if fin {
        for (h, _, sl) in pl.birds() {
            let bd = data::bird(CardId(sl.bird));
            if bd.name != "Western Yellow Wagtail" {
                continue;
            }
            let extra = match def.count {
                BonusCount::Flag(f) => bd.has_bonus_flag(f),
                BonusCount::EggsAtLeast(k) => sl.eggs >= k,
                BonusCount::Tucked => sl.tucked > 0,
                BonusCount::FullNests => bd.egg_limit > 0 && sl.eggs >= bd.egg_limit,
                // Its habitat holds 1 more bird (B:Western Yellow Wagtail 20260716).
                BonusCount::FewestHabitat => {
                    let others = HABITATS.iter().filter(|&&r| r != h).map(|&r| pl.count_in(r) as u32).min().unwrap();
                    n = (pl.count_in(h) as u32 + 1).min(others);
                    false
                }
                _ => false,
            };
            n += extra as u32;
        }
    }
    n
}

/// Count for one bonus card (RULES-CORE §8.3).
pub fn bonus_count(pl: &Player, b: BonusId) -> u32 {
    let def = &BONUS_CARDS[b.0 as usize];
    match def.count {
        BonusCount::Flag(f) => {
            pl.birds().filter(|(_, _, s)| bird(CardId(s.bird)).has_bonus_flag(f)).count() as u32
                + hums_where(pl, |d| d.has_bonus_flag(f))
        }
        BonusCount::EggsAtLeast(k) => pl.birds().filter(|(_, _, s)| s.eggs >= k).count() as u32,
        BonusCount::FewestHabitat => HABITATS.iter().map(|&h| pl.count_in(h) as u32).min().unwrap(),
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
            .map(|&h| {
                let hum_white = if pl.has_hum(h) { 1 << PowerColor::White as u8 } else { 0 };
                (0..pl.birds_in(h)).fold(hum_white, |m, c| m | colour_bit(pl.slot(h, c).bird)).count_ones()
            })
            .max()
            .unwrap(),
        // ---- Oceania (§OC-6) ----
        BonusCount::WingspanRun(h) => {
            // A hummingbird, left of the row, is smaller than any bird (AE
            // p.6): 1 cm (0 is a star, wild).
            let hm = pl.has_hum(h).then_some(1u16);
            let ws: Vec<u16> =
                hm.into_iter().chain((0..pl.birds_in(h)).map(|c| bird(CardId(pl.slot(h, c).bird)).wingspan)).collect();
            longest_monotone_run(&ws)
        }
        BonusCount::NestSets => {
            let mut counts = [0u32; 4];
            let mut stars = 0u32;
            for (_, _, sl) in pl.birds() {
                match bird(CardId(sl.bird)).nest {
                    Nest::Platform => counts[0] += 1,
                    Nest::Bowl => counts[1] += 1,
                    Nest::Cavity => counts[2] += 1,
                    Nest::Ground => counts[3] += 1,
                    Nest::Wild => stars += 1,
                    Nest::NoNest => {}
                }
            }
            // k sets need, per type, max(0, k - count) stars.
            (0..=15u32).take_while(|&k| counts.iter().map(|&c| k.saturating_sub(c)).sum::<u32>() <= stars).last().unwrap_or(0)
        }
        BonusCount::MatchingNestColumns => (0..ROW_LEN)
            .map(|col| {
                let mut counts = [0u32; 4];
                let mut stars = 0u32;
                for h in HABITATS {
                    if let Some(c) = pl.bird_at_space(h, col) {
                        match bird(CardId(pl.slot(h, c).bird)).nest {
                            Nest::Platform => counts[0] += 1,
                            Nest::Bowl => counts[1] += 1,
                            Nest::Cavity => counts[2] += 1,
                            Nest::Ground => counts[3] += 1,
                            Nest::Wild => stars += 1,
                            Nest::NoNest => {}
                        }
                    }
                }
                // A star counts once, as the best type (B:Site Selection Expert).
                match counts.iter().max().unwrap() + stars {
                    3.. => 3,
                    2 => 1,
                    _ => 0,
                }
            })
            .sum(),
        // ---- Asia (RULES-ASIA §AS-4) ----
        BonusCount::FullNests => {
            pl.birds().filter(|(_, _, s)| bird(CardId(s.bird)).egg_limit > 0 && s.eggs >= bird(CardId(s.bird)).egg_limit).count() as u32
        }
        BonusCount::NestTypesIn(h) => {
            let mut types = 0u8;
            let mut stars = 0u32;
            for c in 0..pl.birds_in(h) {
                match bird(CardId(pl.slot(h, c).bird)).nest {
                    Nest::Wild => stars += 1,
                    Nest::NoNest => {}
                    n => types |= 1 << n as u8,
                }
            }
            // Each star nest is any missing type or a fifth type.
            (types.count_ones() + stars).min(5)
        }
        BonusCount::PointsRun(h) => {
            let hm = pl.has_hum(h).then_some(0u8); // worth 0 points (AE p.6)
            let pts: Vec<u8> = hm.into_iter().chain((0..pl.birds_in(h)).map(|c| bird(CardId(pl.slot(h, c).bird)).points)).collect();
            longest_strict_run(&pts)
        }
        BonusCount::CachedFood(mask) => pl
            .birds()
            .map(|(_, _, s)| (0..N_FOOD).filter(|&i| mask >> i & 1 == 1).map(|i| s.cached[i] as u32).sum::<u32>())
            .sum(),
        BonusCount::FoodInSupply => pl.total_food(),
        // ---- Americas (§AM-5) ----
        BonusCount::TrackValue(g) => token_value(pl.track[g as usize]).max(0) as u32,
        BonusCount::TrackSpread => {
            let v: Vec<i32> = pl.track.iter().map(|&x| token_value(x)).collect();
            (v.iter().max().unwrap() - v.iter().min().unwrap()) as u32
        }
        BonusCount::TrackIcons => icons_reached(pl),
        BonusCount::TokensWorth(k) => pl.track.iter().filter(|&&x| token_value(x) >= k as i32).count() as u32,
    }
}

/// The longest run of consecutive values that is strictly ascending or
/// strictly descending (Rangers: equal points break a run, B:Forest Ranger
/// 20230615, B:Grassland Ranger 20221106a).
pub fn longest_strict_run(v: &[u8]) -> u32 {
    if v.is_empty() {
        return 0;
    }
    let (mut best, mut up, mut down) = (1u32, 1u32, 1u32);
    for w in v.windows(2) {
        up = if w[1] > w[0] { up + 1 } else { 1 };
        down = if w[1] < w[0] { down + 1 } else { 1 };
        best = best.max(up).max(down);
    }
    best
}

/// Points of the bonus cards `p` copies from a neighbour, scored on `p`'s own
/// birds (Greater Adjutant, Indian Vulture, RULES-ASIA §AS-3.8).
pub fn copied_bonus_points(pl: &Player) -> u32 {
    copied_bonus_points_hand(pl, pl.hand.len())
}

/// `copied_bonus_points` with the hand size given (an observer's view of `pl`
/// holds only the visible hand cards, but the hand size is public).
pub fn copied_bonus_points_hand(pl: &Player, hand: u32) -> u32 {
    pl.copied
        .iter()
        .filter(|&&b| b != crate::state::NO_COPY)
        .map(|&b| {
            let def = &BONUS_CARDS[b as usize];
            let n = if def.count == BonusCount::InHand { hand } else { bonus_count(pl, BonusId(b)) };
            def.vp.score(n)
        })
        .sum()
}

/// The longest run of consecutive wingspans that is non-decreasing or
/// non-increasing; 0 (a star wingspan) is wild (RULES-OCEANIA §OC-6.1).
pub fn longest_monotone_run(ws: &[u16]) -> u32 {
    let mono = |run: &[u16], up: bool| {
        let fixed: Vec<u16> = run.iter().copied().filter(|&w| w > 0).collect();
        fixed.windows(2).all(|p| if up { p[0] <= p[1] } else { p[0] >= p[1] })
    };
    let mut best = 0;
    for i in 0..ws.len() {
        for j in i + 1..=ws.len() {
            let run = &ws[i..j];
            if mono(run, true) || mono(run, false) {
                best = best.max(j - i);
            }
        }
    }
    best as u32
}

/// Game-end points for spent nectar in each habitat: most 5, second 2;
/// ties share the places' points, rounded down; at least 1 nectar needed
/// (RULES-OCEANIA §OC-2.4).
pub fn nectar_points(s: &GameState) -> [u32; MAX_PLAYERS] {
    let mut out = [0u32; MAX_PLAYERS];
    if !s.cfg.oceania() {
        return out;
    }
    let n = s.n() as usize;
    for h in 0..3 {
        let counts: Vec<u32> = (0..n).map(|p| s.players[p].spent_nectar[h] as u32).collect();
        let table = [5u32, 2];
        let mut place = 0usize;
        let mut remaining: Vec<usize> = (0..n).filter(|&p| counts[p] >= 1).collect();
        while !remaining.is_empty() && place < table.len() {
            let best = remaining.iter().map(|&p| counts[p]).max().unwrap();
            let tied: Vec<usize> = remaining.iter().copied().filter(|&p| counts[p] == best).collect();
            let k = tied.len();
            let sum: u32 = (place..place + k).map(|i| table.get(i).copied().unwrap_or(0)).sum();
            for &p in &tied {
                out[p] += sum / k as u32;
            }
            place += k;
            remaining.retain(|p| counts[*p] != best);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Breakdown {
    pub birds: u32,
    pub bonus: u32,
    pub goals: u32,
    pub eggs: u32,
    pub cached: u32,
    pub tucked: u32,
    /// Spent-nectar majorities (Oceania, §OC-2.4).
    pub nectar: u32,
    /// Hummingbird track (Americas, §AM-3.4): may be negative (START is -3).
    pub hum: i32,
}

impl Breakdown {
    /// The total; a negative total (only possible very early with the
    /// hummingbird track) counts as 0.
    pub fn total(&self) -> u32 {
        let pos = self.birds + self.bonus + self.goals + self.eggs + self.cached + self.tucked + self.nectar;
        (pos as i64 + self.hum as i64).max(0) as u32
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
        // A cached goal tile scores as 1 cached food (Daurian Jackdaw, §PR-3.3).
        b.cached += slot.goal_tile as u32;
    }
    for id in pl.bonus.iter() {
        b.bonus += BONUS_CARDS[id.0 as usize].vp.score(bonus_count_in(s, pl, id, true));
    }
    // Bonus cards every player scores (Lesser Prairie-Chicken, §PR-3.1).
    for id in s.shared_bonus.iter() {
        b.bonus += BONUS_CARDS[id.0 as usize].vp.score(bonus_count_in(s, pl, id, true));
    }
    b.bonus += copied_bonus_points(pl);
    b.goals = pl.goal_points.iter().map(|&g| g as u32).sum();
    if s.cfg.oceania() {
        b.nectar = nectar_points(s)[p.idx()];
    }
    if s.cfg.americas() {
        b.hum = track_points(pl);
    }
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

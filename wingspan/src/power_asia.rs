//! Asia bird powers at run time (RULES-ASIA §AS-3, §AS-5). A child module of
//! `power`, so it shares that module's helpers and conventions (offers,
//! declines, canonical orders: see `power`).

use super::*;
use crate::data::{BONUS_CARDS, Nest};
use crate::frame::{HuntTest, RollUse};
use crate::score;
use rand::Rng;

/// Does card `c` pass a "look at a card" test (RULES-OCEANIA §OC-7.5;
/// Little Egret family, §AS-5.4)? Star wingspans are wild (§OC-1.6).
pub fn hunt_pass(c: CardId, test: HuntTest) -> bool {
    let b = bird(c);
    match test {
        HuntTest::Below(x) => b.wingspan == 0 || b.wingspan < x,
        HuntTest::Over(x) => b.wingspan == 0 || b.wingspan > x,
        HuntTest::LivesIn(h) => b.lives_in(h),
        HuntTest::CostHas(mask) => (0..N_FOOD).any(|i| mask >> i & 1 == 1 && b.cost.food[i] > 0),
    }
}

// ---------------------------------------------------------------------------
// Rolling "any" dice (§AS-3.1, §AS-3.2)
// ---------------------------------------------------------------------------

/// The foods of `mask` (cut to those in play) that a die showing `face` shows.
fn face_hits(s: &GameState, face: Face, mask: u8) -> u8 {
    let m = mask & s.cfg.food_mask();
    let (a, b) = face.foods();
    let mut x = 0u8;
    for f in [Some(a), b].into_iter().flatten() {
        if m >> f as u8 & 1 == 1 {
            x |= 1 << f as u8;
        }
    }
    x
}

/// The exact distribution of a `Frame::RollDice` outcome.
pub fn roll_distribution(s: &GameState, n: u8, mask: u8, use_: RollUse) -> Vec<(Outcome, f64)> {
    if matches!(use_, RollUse::Opposite | RollUse::Plover | RollUse::CacheEach | RollUse::Puffin) {
        return super::promos::promo_roll_distribution(s, n, mask, use_);
    }
    if use_ == RollUse::Rodents {
        // How many of n dice show [rodent]: binomial(n, k/6).
        let k6 = s.cfg.die_faces().iter().filter(|f| f.gives(Food::Rodent)).count() as f64 / 6.0;
        let choose = |k: u8| (1..=k).fold(1.0f64, |a, i| a * (n - k + i) as f64 / i as f64);
        return (0..=n).map(|k| (Outcome::Count(k), choose(k) * k6.powi(k as i32) * (1.0 - k6).powi((n - k) as i32))).collect();
    }
    let mut acc: Vec<(u8, f64)> = Vec::new();
    for (o, pr) in crate::engine::dice_distribution_for(n, s.cfg.die_faces()) {
        let Outcome::Dice(d) = o else { unreachable!() };
        let x = FACES.iter().filter(|f| d[**f as usize] > 0).fold(0u8, |m, &f| m | face_hits(s, f, mask));
        match acc.iter_mut().find(|(m, _)| *m == x) {
            Some(e) => e.1 += pr,
            None => acc.push((x, pr)),
        }
    }
    acc.sort_by_key(|e| e.0);
    acc.into_iter().map(|(x, pr)| (Outcome::Count(x), pr)).collect()
}

/// Sample a `Frame::RollDice` outcome.
pub fn roll_sample<R: Rng>(s: &GameState, n: u8, mask: u8, use_: RollUse, rng: &mut R) -> Outcome {
    if matches!(use_, RollUse::Opposite | RollUse::Plover | RollUse::CacheEach | RollUse::Puffin) {
        return super::promos::promo_roll_sample(s, n, mask, use_, rng);
    }
    let faces = s.cfg.die_faces();
    if use_ == RollUse::Rodents {
        return Outcome::Count((0..n).filter(|_| faces[rng.gen_range(0..6)].gives(Food::Rodent)).count() as u8);
    }
    let mut x = 0u8;
    for _ in 0..n {
        x |= face_hits(s, faces[rng.gen_range(0..6)], mask);
    }
    Outcome::Count(x)
}

/// The food a push-your-luck hit caches when several show ([DECISION] A3:
/// [rodent] / [fish] first, which Pellet Dissector counts; nothing else reads
/// the type of food cached on these birds).
fn preferred(x: u8) -> Food {
    [Food::Rodent, Food::Fish, Food::Invertebrate, Food::Seed, Food::Fruit, Food::Nectar]
        .into_iter()
        .find(|&f| x >> f as u8 & 1 == 1)
        .expect("a hit")
}

fn single(mask: u8) -> Food {
    Food::from_index(mask.trailing_zeros() as usize)
}

/// Apply a `Frame::RollDice` outcome `x` (a food mask, or a [rodent] count).
#[allow(clippy::too_many_arguments)]
pub fn roll_result(s: &mut GameState, p: Seat, slot: u8, n: u8, mask: u8, use_: RollUse, k: u8, got: u16, x: u8) {
    let cache = |s: &mut GameState, f: Food, d: i8| {
        let (h, c) = slot_of(slot);
        let sl = s.player_mut(p).slot_mut(h, c);
        sl.cached[f as usize] = (sl.cached[f as usize] as i8 + d) as u8;
        if d > 0 {
            super::note_cache(s, p);
        }
    };
    match use_ {
        RollUse::PushLuck => {
            if x != 0 {
                let f = preferred(x);
                cache(s, f, 1);
                let got = got | (f as u16 + 1) << (3 * k);
                if k + 1 >= 3 {
                    predator_succeeded_by(s, p);
                } else {
                    push(s, PFrame::LuckMore { p, slot, n, mask, k: k + 1, got });
                }
            } else {
                // A miss: everything cached by this activation goes back
                // (appendix p.10; [DECISION] A3).
                for i in 0..k {
                    let f = Food::from_index(((got >> (3 * i)) & 7) as usize - 1);
                    cache(s, f, -1);
                }
            }
        }
        RollUse::Cache1 => {
            if x != 0 {
                cache(s, single(mask), 1);
                predator_succeeded_by(s, p);
            }
        }
        RollUse::GainMayCache => {
            if x != 0 {
                let f = single(mask);
                predator_succeeded_by(s, p);
                gain(s, p, f, 1);
                push(s, PFrame::CacheChoice { p, slot, food: f });
            }
        }
        RollUse::GainShown => {
            if x.count_ones() == 1 {
                gain(s, p, single(x), 1);
            } else if x != 0 {
                push(s, PFrame::GainChoice { p, left: 1, mask: x, min: 0 });
            }
        }
        RollUse::Opposite | RollUse::Plover | RollUse::CacheEach | RollUse::Puffin => {
            let _ = n;
            super::promos::promo_roll_result(s, p, slot, mask, use_, x)
        }
        RollUse::Rodents => {
            let total = got as u8 + x;
            if total >= 3 {
                // Draw 2 bonus cards, keep 1, then reset the feeder (§AS-5.5).
                s.stack.push(Frame::RollFeeder);
                push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
                predator_succeeded_by(s, p);
            } else if k + 1 < 3 {
                // Rerolling every die not showing [rodent] is never worse
                // ([DECISION] A16).
                s.stack.push(Frame::RollDice { p, slot, n: 5 - total, mask, use_, k: k + 1, got: total as u16 });
            } else {
                s.stack.push(Frame::RollFeeder);
            }
        }
    }
}

/// Start a "roll any `k` dice" power: choose them, then roll `n` of them.
pub(super) fn dice_pick(s: &mut GameState, p: Seat, slot: u8, k: u8, n: u8, mask: u8, use_: RollUse, decline: bool) {
    push(s, PFrame::DicePick { p, slot, k, picked: 0, min: 0, n, mask, use_, decline });
}

/// The dice are chosen: roll them. A feeder emptied by the choice refills
/// at once; the dice rolled for the power are independent of it, so this is
/// the same as refilling after the roll (B:Forest Owlet 20221216).
fn dice_rolled(s: &mut GameState, p: Seat, slot: u8, n: u8, mask: u8, use_: RollUse) {
    s.stack.push(Frame::RollDice { p, slot, n, mask, use_, k: 0, got: 0 });
    if s.feeder_count() == 0 {
        s.stack.push(Frame::RollFeeder);
    }
}

// ---------------------------------------------------------------------------
// Mat geometry
// ---------------------------------------------------------------------------

/// The other birds covering the mat column(s) of (h, c) (RULES-EUROPEAN §EU-4.2).
pub(super) fn column_others(pl: &Player, h: Habitat, c: usize) -> SmallVec<[(Habitat, usize); 4]> {
    let mut out = SmallVec::new();
    let sp = pl.space_of(h, c);
    let w = 1 + pl.slot(h, c).wide as usize;
    for r in HABITATS {
        if r == h {
            continue;
        }
        for col in sp..sp + w {
            if let Some(b) = pl.bird_at_space(r, col) {
                if !out.contains(&(r, b)) {
                    out.push((r, b));
                }
            }
        }
    }
    out
}

/// May a "go over the egg limit" pink lay on this bird (§AS-3.5)? It needs a
/// nest (B:Violet Cuckoo 20221230: a 0 limit with a nest is fine).
pub fn over_ok(sl: &MatSlot, nests: u8, below: u16, over: u8) -> bool {
    let b = bird(CardId(sl.bird));
    b.nest != Nest::NoNest
        && nest_ok(b.nest, nests)
        && (below == 0 || small(sl.bird, below))
        && sl.eggs < b.egg_limit + over
}

pub(super) fn asia_pink_lay_ok(s: &GameState, q: Seat, nests: u8, below: u16, over: u8, me: u8) -> bool {
    s.player(q).birds().any(|(h, c, sl)| slot_index(h, c) != me && over_ok(sl, nests, below, over))
}

fn eggs_in_row(pl: &Player, h: Habitat) -> u32 {
    (0..pl.birds_in(h)).map(|b| pl.slot(h, b).eggs as u32).sum()
}

fn birds_with_eggs_in(pl: &Player, h: Habitat) -> u8 {
    (0..pl.birds_in(h)).filter(|&b| pl.slot(h, b).eggs > 0).count() as u8
}

fn all_actions(pl: &Player) -> bool {
    pl.cubes_on.iter().all(|&k| k > 0)
}

fn supply_any(s: &GameState, p: Seat) -> bool {
    s.cfg.foods().iter().any(|&f| s.player(p).food[f as usize] > 0)
}

fn bonus_pool_nonempty(s: &GameState) -> bool {
    !s.bonus_deck.is_empty() || !s.bonus_discard.is_empty()
}

/// Neighbours of `p`: left then right, once each (B:Eurasian Hoopoe 20240714).
fn neighbors(s: &GameState, p: Seat) -> SmallVec<[Seat; 2]> {
    let mut out: SmallVec<[Seat; 2]> = SmallVec::new();
    for left in [true, false] {
        let q = neighbor(s, p, left);
        if q != p && !out.contains(&q) {
            out.push(q);
        }
    }
    out
}

/// Where a food cached "on any bird" / "on each bird" goes ([DECISION] A10):
/// cached food is worth 1 point wherever it is, except [seed] on a
/// spendable-cache bird (Coal Tit, §EU-3.2) and [fish] on Great Cormorant
/// (it may move it back to the supply), which are worth more.
pub(super) fn special(sl: &MatSlot) -> Option<Food> {
    match power_of(CardId(sl.bird)) {
        Power::CacheSpendable => Some(Food::Seed),
        Power::MoveFishRoll => Some(Food::Fish),
        _ => None,
    }
}

/// Does the bird keep its cached food for good? Blue Rock-Thrush and Spotted
/// Dove may later move to a neighbour's mat, discarding it (§AS-3.6).
pub(super) fn keeps_cache(sl: &MatSlot) -> bool {
    !matches!(power_of(CardId(sl.bird)), Power::MoveToNeighbor { .. })
}

/// The bird among `slots` (bit = slot) that a cached `f` goes on: one that
/// wants it, else a plain one that keeps it, else any that keeps it, else
/// any ([DECISION] A10).
fn cache_target(pl: &Player, slots: u16, f: Food) -> u8 {
    let cands: SmallVec<[u8; 15]> = (0..15u8).filter(|i| slots >> i & 1 == 1).collect();
    let sl = |i: u8| {
        let (h, c) = slot_of(i);
        pl.slot(h, c)
    };
    cands
        .iter()
        .copied()
        .find(|&i| special(sl(i)) == Some(f))
        .or_else(|| cands.iter().copied().find(|&i| special(sl(i)).is_none() && keeps_cache(sl(i))))
        .or_else(|| cands.iter().copied().find(|&i| keeps_cache(sl(i))))
        .unwrap_or(cands[0])
}

fn all_slots(pl: &Player) -> u16 {
    slots_where(pl, |_, _, _| true)
}

// ---------------------------------------------------------------------------
// Common Tailorbird (§AS-5.3)
// ---------------------------------------------------------------------------

const STD_NESTS: [Nest; 4] = [Nest::Platform, Nest::Bowl, Nest::Cavity, Nest::Ground];

/// The groups Common Tailorbird may choose: (nest type, first slot, birds
/// with room in the group). A group is a maximal set of orthogonally
/// adjacent birds of one nest type (star nests match every type); a smaller
/// group or one whose birds with room are a subset of another's is never
/// better at the game end ([DECISION] A14) and is left out.
fn tailor_groups(pl: &Player) -> SmallVec<[(u8, u8, u16); 8]> {
    let mut all: SmallVec<[(u8, u8, u16); 16]> = SmallVec::new();
    for (t, &nest) in STD_NESTS.iter().enumerate() {
        let members = slots_where(pl, |_, _, sl| bird(CardId(sl.bird)).nest.matches(nest));
        let mut left = members;
        while left != 0 {
            let start = left.trailing_zeros() as u8;
            let mut comp = 1u16 << start;
            let mut todo: SmallVec<[u8; 15]> = SmallVec::new();
            todo.push(start);
            while let Some(i) = todo.pop() {
                let (h, c) = slot_of(i);
                for (bh, bc) in adjacent(pl, h, c) {
                    let j = slot_index(bh, bc);
                    if members >> j & 1 == 1 && comp >> j & 1 == 0 {
                        comp |= 1 << j;
                        todo.push(j);
                    }
                }
            }
            left &= !comp;
            let room = (0..15u8)
                .filter(|&i| comp >> i & 1 == 1)
                .filter(|&i| {
                    let (h, c) = slot_of(i);
                    room_at(pl, h, c) > 0
                })
                .fold(0u16, |m, i| m | 1 << i);
            if room != 0 {
                all.push((t as u8, start, room));
            }
        }
    }
    let mut out: SmallVec<[(u8, u8, u16); 8]> = SmallVec::new();
    for (i, &(t, first, room)) in all.iter().enumerate() {
        let dominated = all.iter().enumerate().any(|(j, &(_, _, r2))| {
            j != i && room & r2 == room && (r2 != room || j < i)
        });
        if !dominated {
            out.push((t, first, room));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Copying (§AS-3.8, §AS-3.9)
// ---------------------------------------------------------------------------

/// Can Rose-Ringed Parakeet at (p, h) copy this WHEN PLAYED power? Not a
/// copy power (loop guard, as [DECISION] O17), not an alternative cost (it
/// does nothing for the copier: B:Bonelli's Eagle 20250514; [DECISION] A6);
/// a sideways placement only where the copied bird could have been placed
/// (appendix p.12: not Grey Heron's wetland).
fn white_copyable(card: CardId, h: Habitat) -> bool {
    let b = bird(card);
    if b.color != PowerColor::White {
        return false;
    }
    match power_of(card) {
        Power::CopyWhite | Power::PlayOnTop | Power::PayRodentsWithCards | Power::ReplaceForest => false,
        Power::Sideways => b.lives_in(h),
        _ => true,
    }
}

pub fn white_targets(s: &GameState, q: Seat, h: Habitat) -> SmallVec<[(Habitat, u8); 15]> {
    s.player(q)
        .birds()
        .filter(|(_, _, sl)| white_copyable(CardId(sl.bird), h))
        .map(|(bh, bc, _)| (bh, bc as u8))
        .collect()
}

/// Predators the Oriental Bay-Owl at `me` can activate now (§AS-5.5).
fn bay_owl_targets(s: &GameState, p: Seat, me: u8, done: u16) -> SmallVec<[(Habitat, usize); 15]> {
    let pl = s.player(p);
    pl.birds()
        .filter(|&(h, c, sl)| {
            let i = slot_index(h, c);
            i != me && done >> i & 1 == 0 && bird(CardId(sl.bird)).predator && brown_usable(s, p, h, c)
        })
        .map(|(h, c, _)| (h, c))
        .collect()
}

// ---------------------------------------------------------------------------
// Usability
// ---------------------------------------------------------------------------

pub(super) fn asia_brown_usable(s: &GameState, p: Seat, h: Habitat, c: usize, pw: Power, _depth: u8) -> bool {
    let pl = s.player(p);
    let me = slot_index(h, c);
    let room = room_at(pl, h, c) > 0;
    match pw {
        Power::GainSupplyOf { .. } | Power::AllGainLay { .. } | Power::AllLayN { .. } | Power::AllRollGain => true,
        Power::TuckUpTo { .. } => !pl.hand.is_empty(),
        Power::TrayDiscardLay { .. } => s.tray_cards().next().is_some(),
        Power::MoveToNeighbor { left } => {
            let q = neighbor(s, p, left);
            q != p && c + 1 == pl.birds_in(h) && HABITATS.iter().any(|&o| s.player(q).spaces_in(o) < ROW_LEN)
        }
        Power::PushLuck { .. } | Power::RollAnyCache { .. } | Power::MoveFishRoll => true,
        // Hummingbirds are birds (RULES-AMERICAS §AM-2.7).
        Power::RollPerBird { h: rh } => pl.count_in(rh) > 0,
        Power::RollGainShown { h: rh } => birds_with_eggs_in(pl, rh) > 0,
        Power::DrawWingspanLuck => deck_nonempty(s),
        Power::DrawPerEggKeep1 { h: rh } => draw_per_egg(pl, h, c, rh) > 0 && any_card_to_draw(s),
        Power::CacheFromFeeder { mask } => feeder_offers(s, mask) || s.feeder_uniform(),
        // From the supply, not a cache (N:Crested Lark, [DECISION] A13).
        Power::DiscardForLay1 { food } => s.player(p).food[food as usize] > 0 && room,
        Power::CardForLay => !pl.hand.is_empty() && room,
        Power::EggForFood { .. } => pl.total_eggs() > 0,
        Power::TuckIfLaidHere => p == s.active && s.laid_turn >> me & 1 == 1 && deck_nonempty(s),
        Power::AllTuckCache { h: th, food } => s.seats().any(|q| {
            let ql = s.player(q);
            ql.birds_in(th) > 0 && (!ql.hand.is_empty() || ql.food[food as usize] > 0)
        }),
        Power::AllCacheFromSupply { h: th, food } => {
            s.seats().any(|q| s.player(q).birds_in(th) > 0 && s.player(q).food[food as usize] > 0)
        }
        Power::TrayTuckCost { mask } => s.tray_cards().any(|cd| hunt_pass(cd, HuntTest::CostHas(mask))),
        Power::CacheThenMayTuck => supply_any(s, p),
        Power::DrawOthersKeepIf { .. } => deck_nonempty(s),
        Power::GiveCardThen { .. } => !pl.hand.is_empty(),
        Power::LayIfFewEggs { n } => pl.total_eggs() < n as u32 && room,
        Power::LayIfHas { food } => pl.food[food as usize] > 0 && room,
        Power::CacheOrTuckThenTuck => supply_any(s, p) || !pl.hand.is_empty(),
        Power::AllEggForCard => deck_nonempty(s) && s.seats().any(|q| s.player(q).total_eggs() > 0),
        Power::SeedOrDeckTuck => true,
        Power::GainIfFeederGained { .. } => p == s.active && !s.round_end && s.verditer == 0,
        Power::DrawTraySlot { k } => s.tray[k as usize] != NO_BIRD,
        Power::AllDiscardForLay { food } => s.seats().any(|q| s.player(q).food[food as usize] > 0 && has_room(s.player(q), 0, NOSLOT)),
        Power::LayInColumn => column_others(pl, h, c).iter().any(|&(bh, bc)| room_at(pl, bh, bc) > 0),
        _ => false,
    }
}

fn draw_per_egg(pl: &Player, h: Habitat, c: usize, rh: Option<Habitat>) -> u8 {
    match rh {
        Some(r) => birds_with_eggs_in(pl, r),
        None => {
            let me = (pl.slot(h, c).eggs > 0) as u8;
            me + column_others(pl, h, c).iter().filter(|&&(bh, bc)| pl.slot(bh, bc).eggs > 0).count() as u8
        }
    }
}

pub(super) fn asia_teal_usable(s: &GameState, p: Seat, h: Habitat, c: usize, pw: Power) -> bool {
    let pl = s.player(p);
    let me = slot_index(h, c);
    let room = room_at(pl, h, c) > 0;
    match pw {
        Power::TealLayPerColumnEggs => room && column_others(pl, h, c).iter().any(|&(bh, bc)| pl.slot(bh, bc).eggs > 0),
        Power::TealLayNeighbors => [c.wrapping_sub(1), c + 1].iter().any(|&b| b < pl.birds_in(h) && room_at(pl, h, b) > 0),
        Power::TealAllActionsBundle | Power::TealGainIfAllActions { .. } => all_actions(pl),
        Power::TealDrawTuck { .. } => deck_nonempty(s) || !pl.hand.is_empty(),
        Power::TealDrawPer3Eggs { h: rh } => (eggs_in_row(pl, rh) >= 3 && deck_nonempty(s)) || !pl.hand.is_empty(),
        Power::TealGainPer3Eggs { h: rh, .. } => eggs_in_row(pl, rh) >= 3,
        // A hummingbird is left of every bird in its row ([DECISION] M12).
        Power::TealLayPerLeft => room && c + pl.has_hum(h) as usize > 0,
        Power::TealCacheEach { row } => {
            let slots = cache_each_slots(pl, h, c, row);
            slots != 0 && supply_any(s, p)
        }
        Power::TealDraw5 { .. } => deck_nonempty(s),
        Power::TealPredators => !bay_owl_targets(s, p, me, 0).is_empty(),
        Power::TealRodentRoll => true,
        pw => super::americas::americas_teal_usable(s, p, h, c, pw),
    }
}

fn cache_each_slots(pl: &Player, h: Habitat, c: usize, row: bool) -> u16 {
    let me = slot_index(h, c);
    if row {
        slots_where(pl, |bh, _, _| bh == h)
    } else {
        all_slots(pl) & !(1 << me)
    }
}

pub fn asia_yellow_usable(s: &GameState, p: Seat, _h: Habitat, _c: usize, pw: Power) -> bool {
    match pw {
        Power::LayNestGroup => !tailor_groups(s.player(p)).is_empty(),
        Power::CopyBonus { left } => {
            let q = neighbor(s, p, left);
            q != p && !s.player(q).bonus.is_empty()
        }
        pw => super::americas::americas_yellow_usable(s, p, _h, _c, pw),
    }
}

// ---------------------------------------------------------------------------
// Starting powers
// ---------------------------------------------------------------------------

pub(super) fn push_asia_brown(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power, _depth: u8) {
    let me = slot_index(h, c);
    match pw {
        Power::GainSupplyOf { mask } => push(s, PFrame::GainChoice { p, left: 1, mask, min: 0 }),
        Power::TuckUpTo { max, then } => push(s, PFrame::TuckUpTo { p, slot: me, left: max, min_id: 0, n: 0, need: 1, then }),
        Power::TrayDiscardLay { predator } => {
            push(s, PFrame::TrayDiscard { p, slot: me, predator, min_id: 0, n: 0, hit: false })
        }
        Power::MoveToNeighbor { left } => push(s, PFrame::NeighborHabitat { p, h, c: c as u8, left }),
        Power::PushLuck { dice, mask } => dice_pick(s, p, me, dice, dice, mask, RollUse::PushLuck, false),
        Power::RollAnyCache { dice, food, all_card } => {
            if all_card {
                // Independent of the roll; every player in turn order from
                // you (G20260605; appendix p.10: you are always included).
                let order: SmallVec<[Frame; 5]> =
                    s.seats_from(p).map(|q| Frame::Power(PFrame::CardForFood { p: q, food })).collect();
                push_in_order(s, &order);
            }
            dice_pick(s, p, me, dice, dice, 1 << food as u8, RollUse::Cache1, false);
        }
        Power::MoveFishRoll => {
            dice_pick(s, p, me, 2, 2, 1 << Food::Fish as u8, RollUse::Cache1, false);
            if s.player(p).slot(h, c).cached[Food::Fish as usize] > 0 {
                push(s, PFrame::MoveFish { p, slot: me });
            }
        }
        Power::RollPerBird { h: rh } => {
            let n = s.player(p).count_in(rh) as u8;
            dice_pick(s, p, me, 1, n, 1 << Food::Fish as u8, RollUse::GainMayCache, false);
        }
        Power::RollGainShown { h: rh } => {
            let k = birds_with_eggs_in(s.player(p), rh);
            dice_pick(s, p, NOSLOT, k, k, ANY_FOOD, RollUse::GainShown, false);
        }
        Power::AllRollGain => {
            let order: SmallVec<[Frame; 5]> = s
                .seats_from(p)
                .map(|q| {
                    Frame::Power(PFrame::DicePick {
                        p: q,
                        slot: NOSLOT,
                        k: 1,
                        picked: 0,
                        min: 0,
                        n: 1,
                        mask: ANY_FOOD,
                        use_: RollUse::GainShown,
                        decline: true,
                    })
                })
                .collect();
            push_in_order(s, &order);
        }
        Power::DrawWingspanLuck => {
            s.drawn_owner = p;
            push(s, PFrame::OwlCheck { p, slot: me });
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Owl { p, slot: me } });
        }
        Power::DrawPerEggKeep1 { h: rh } => {
            let n = draw_per_egg(s.player(p), h, c, rh);
            s.drawn_owner = p;
            push(s, PFrame::DrawnPick { p, slot: me, tuck: false });
            s.stack.push(Frame::DrawCards { p, left: n, min_id: 0, eot: false, stop: false, to: DrawTo::Drawn });
        }
        Power::CacheFromFeeder { mask } => {
            push(s, PFrame::FeederGain { p, mask, slot: me, mode: GainMode::CacheNoGain, decline: false, pred: false })
        }
        Power::DiscardForLay1 { food } => {
            offer_lay(s, p, me, 1, false);
            // From the supply only (N:Crested Lark, [DECISION] A13).
            s.player_mut(p).food[food as usize] -= 1;
        }
        Power::CardForLay => push(s, PFrame::CardForLay { p, slot: me }),
        Power::EggForFood { food } => push(s, PFrame::PickEgg { p, exclude: NOSLOT, then: EggThen::Gain(food) }),
        Power::TuckIfLaidHere => s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot: me } }),
        Power::AllTuckCache { h: th, food } => {
            let order: SmallVec<[Frame; 5]> =
                s.seats_from(p).map(|q| Frame::Power(PFrame::HornbillTuck { p: q, h: th, food })).collect();
            push_in_order(s, &order);
        }
        Power::AllCacheFromSupply { h: th, food } => {
            let order: SmallVec<[Frame; 5]> =
                s.seats_from(p).map(|q| Frame::Power(PFrame::CacheOpt { p: q, h: th, food })).collect();
            push_in_order(s, &order);
        }
        Power::TrayTuckCost { mask } => push(s, PFrame::TrayTuck { p, slot: me, kind: TrayKind::CostHas(mask) }),
        Power::AllLayN { all, extra } => all_lay_n(s, p, all, extra),
        Power::AllGainLay { food } => {
            // The owner's egg may be declined while an egg can hurt (E17).
            push(s, PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false, decline: Decline::IfHurt });
            for q in s.seats_from(p).collect::<SmallVec<[Seat; 5]>>() {
                gain(s, q, food, 1);
            }
        }
        Power::CacheThenMayTuck => push(s, PFrame::CrowCache { p, slot: me }),
        Power::DrawOthersKeepIf { test } => {
            let mut order: SmallVec<[Frame; 5]> = SmallVec::new();
            order.push(Frame::DrawDeck { dest: DrawDest::Hand(p) });
            for q in s.seats_from(p).skip(1) {
                order.push(Frame::DrawDeck { dest: DrawDest::KeepIf { p: q, test } });
            }
            push_in_order(s, &order);
        }
        Power::GiveCardThen { lay } => push(s, PFrame::GiveSeat { p, slot: me, lay }),
        Power::LayIfFewEggs { .. } | Power::LayIfHas { .. } => lay_this(s, p, me),
        Power::CacheOrTuckThenTuck => push(s, PFrame::RookPick { p, slot: me }),
        Power::AllEggForCard => {
            let order: SmallVec<[Frame; 5]> = s.seats_from(p).map(|q| Frame::Power(PFrame::EggForCard { p: q })).collect();
            push_in_order(s, &order);
        }
        Power::SeedOrDeckTuck => push(s, PFrame::MuniaPick { p, slot: me }),
        Power::GainIfFeederGained { had, get } => {
            if s.fed_turn >> had as u8 & 1 == 1 {
                s.verditer = 2;
                gain(s, p, get, 1);
            } else {
                // Waits for a [invertebrate] from the feeder later this turn
                // (appendix p.5; `power::fed`).
                s.verditer = 1;
            }
        }
        Power::DrawTraySlot { k } => {
            let cd = CardId(s.tray[k as usize]);
            s.tray[k as usize] = NO_BIRD;
            let pl = s.player_mut(p);
            pl.hand.insert(cd);
            pl.hand_public.insert(cd);
        }
        Power::AllDiscardForLay { food } => {
            let order: SmallVec<[Frame; 5]> =
                s.seats_from(p).map(|q| Frame::Power(PFrame::DiscardForEgg { p: q, food })).collect();
            push_in_order(s, &order);
        }
        Power::LayInColumn => push(s, PFrame::LayWhere { p, cond: EggCond::Column(me) }),
        pw => super::americas::push_americas_brown(s, p, h, c, pw, _depth),
    }
}

/// "All players lay `all` eggs; you lay `extra` more": in turn order from
/// `p`, each lays on any birds (slot order, they commute); laid without
/// asking unless an egg can hurt (Q11, [DECISION] E17).
fn all_lay_n(s: &mut GameState, p: Seat, all: u8, extra: u8) {
    let order: SmallVec<[Frame; 5]> = s
        .seats_from(p)
        .map(|q| {
            let left = all + if q == p { extra } else { 0 };
            Frame::LayEggs { p: q, left, min_slot: 0, stop: egg_can_hurt(s, q) }
        })
        .collect();
    push_in_order(s, &order);
}

pub(super) fn push_asia_white(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power, copied: bool) {
    let me = slot_index(h, c);
    match pw {
        Power::LayColumnEach { n } => {
            let pl = s.player(p);
            let others = column_others(pl, h, c);
            let hurt = egg_can_hurt(s, p);
            for (bh, bc) in others {
                let left = room_at(s.player(p), bh, bc).min(n);
                if left == 0 {
                    continue;
                }
                if hurt {
                    push(s, PFrame::LaySome { p, slot: slot_index(bh, bc), left, n: 0, zero_ok: true });
                } else {
                    add_egg(s, p, bh, bc, left);
                }
            }
        }
        // These change what other players get: offered (Q11, [DECISION] A23).
        Power::BonusDraw2OthersPay | Power::AllLayN { .. } | Power::AllDrawGainPlus { .. } | Power::AllDraw2Plus1 => {
            if copied {
                asia_white_yes(s, p, h, c, pw);
            } else {
                push(s, PFrame::OfferWhite { p, h, c: c as u8 });
            }
        }
        Power::LayPerOtherIn { h: rh } => {
            let pl = s.player(p);
            let n = pl.count_in(rh) as u8 - (rh == h) as u8;
            offer_lay(s, p, me, n, true);
        }
        Power::StealNeighbors { food } => {
            if neighbors(s, p).iter().any(|&q| s.player(q).food[food as usize] > 0) {
                // Stealing affects the neighbours: offered (Q11, [DECISION] A24).
                if copied {
                    asia_white_yes(s, p, h, c, pw);
                } else {
                    push(s, PFrame::OfferWhite { p, h, c: c as u8 });
                }
            }
        }
        Power::ScoreBonusNow { swap } => {
            if !s.player(p).bonus.is_empty() {
                push(s, PFrame::ScoreBonus { p, slot: me, swap });
            }
        }
        Power::CopyWhite => {
            if neighbors(s, p).iter().any(|&q| !white_targets(s, q, h).is_empty()) {
                push(s, PFrame::CopyWhiteSeat { p, h, c: c as u8 });
            }
        }
        Power::PlayIgnore { h: ph, food } => s.stack.push(Frame::PlayPick { p, src: PlaySrc::Ignore(ph, food) }),
        Power::Draw4Tuck2 => {
            s.drawn_owner = p;
            push(s, PFrame::DrawnTuckN { p, slot: me, left: 2, min_id: 0 });
            s.stack.push(Frame::DrawCards { p, left: 4, min_id: 0, eot: false, stop: false, to: DrawTo::Drawn });
        }
        Power::BonusDrawNKeep1 { n } => {
            push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
            for _ in 0..n {
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
            }
        }
        pw => super::americas::push_americas_white(s, p, h, c, pw, copied),
    }
}

/// An offered Asia WHEN PLAYED power, accepted (or copied).
pub(super) fn asia_white_yes(s: &mut GameState, p: Seat, _h: Habitat, _c: usize, pw: Power) {
    match pw {
        Power::BonusDraw2OthersPay => {
            let mut order: SmallVec<[Frame; 8]> = SmallVec::new();
            order.push(Frame::DrawBonus { p, to_limbo: true });
            order.push(Frame::DrawBonus { p, to_limbo: true });
            order.push(Frame::Power(PFrame::BonusKeepN { p, left: 1, min: 0 }));
            for q in s.seats_from(p).skip(1) {
                order.push(Frame::Power(PFrame::ResourcePay { p: q, left: 2, min_key: 0 }));
            }
            push_in_order(s, &order);
        }
        Power::AllLayN { all, extra } => all_lay_n(s, p, all, extra),
        Power::AllDrawGainPlus { food } => {
            let mut order: SmallVec<[Frame; 8]> = SmallVec::new();
            for q in s.seats_from(p) {
                order.push(Frame::DrawDeck { dest: DrawDest::Hand(q) });
            }
            order.push(Frame::DrawDeck { dest: DrawDest::Hand(p) });
            push_in_order(s, &order);
            for q in s.seats_from(p).collect::<SmallVec<[Seat; 5]>>() {
                gain(s, q, food, 1);
            }
        }
        Power::AllDraw2Plus1 => {
            let mut order: SmallVec<[Frame; 12]> = SmallVec::new();
            for q in s.seats_from(p) {
                order.push(Frame::DrawDeck { dest: DrawDest::Hand(q) });
                order.push(Frame::DrawDeck { dest: DrawDest::Hand(q) });
            }
            // The extra card may come from the tray (B:Indian Peafowl 20221123).
            order.push(draw_cards(p, 1));
            push_in_order(s, &order);
        }
        Power::StealNeighbors { food } => {
            // Stealing is not gaining (§EU-3.3); each victim may then gain 1
            // [wild] (a self-only benefit, so no Stop; the type is a choice).
            let mut order: SmallVec<[Frame; 2]> = SmallVec::new();
            for q in neighbors(s, p) {
                if s.player(q).food[food as usize] > 0 {
                    s.player_mut(q).food[food as usize] -= 1;
                    s.player_mut(p).food[food as usize] += 1;
                    order.push(Frame::Power(PFrame::GainChoice { p: q, left: 1, mask: ANY_FOOD, min: 0 }));
                }
            }
            push_in_order(s, &order);
        }
        pw => super::americas::americas_white_yes(s, p, _h, _c, pw),
    }
}

pub(super) fn push_asia_teal(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power) {
    let me = slot_index(h, c);
    match pw {
        Power::TealLayPerColumnEggs => {
            let pl = s.player(p);
            let n = column_others(pl, h, c).iter().filter(|&&(bh, bc)| pl.slot(bh, bc).eggs > 0).count() as u8;
            offer_lay(s, p, me, n, false);
        }
        Power::TealLayNeighbors => {
            let pl = s.player(p);
            let slots = slots_where(pl, |bh, bc, _| bh == h && (bc + 1 == c || bc == c + 1));
            lay_each(s, p, slots, false);
        }
        Power::TealAllActionsBundle => {
            // In the order printed (appendix p.12).
            push_in_order(
                s,
                &[
                    Frame::Power(PFrame::GainChoice { p, left: 1, mask: ANY_FOOD, min: 0 }),
                    Frame::Power(PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false, decline: Decline::IfHurt }),
                    Frame::DrawDeck { dest: DrawDest::Hand(p) },
                ],
            );
        }
        Power::TealDrawTuck { draw, tuck, must } => {
            push(s, PFrame::TuckUpTo { p, slot: me, left: tuck, min_id: 0, n: 0, need: if must { tuck } else { 0 }, then: None });
            for _ in 0..draw {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(p) });
            }
        }
        Power::TealDrawPer3Eggs { h: rh } => {
            let k = eggs_in_row(s.player(p), rh) / 3;
            push(s, PFrame::TuckUpTo { p, slot: me, left: 2, min_id: 0, n: 0, need: 0, then: None });
            for _ in 0..k {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(p) });
            }
        }
        Power::TealGainPer3Eggs { h: rh, mask } => {
            let k = (eggs_in_row(s.player(p), rh) / 3).min(255) as u8;
            push(s, PFrame::CacheGain { p, slot: me, left: k, cache_left: 2, min: 0, mask });
        }
        Power::TealLayPerLeft => {
            let n = c + s.player(p).has_hum(h) as usize;
            offer_lay(s, p, me, n as u8, false)
        }
        Power::TealGainIfAllActions { n } => push(s, PFrame::GainChoice { p, left: n, mask: ANY_FOOD, min: 0 }),
        Power::TealCacheEach { row } => {
            let slots = cache_each_slots(s.player(p), h, c, row);
            push(s, PFrame::CacheSpread { p, slots, min: 0, n: 0 });
        }
        Power::TealDraw5 { give } => {
            s.drawn_owner = p;
            push(s, PFrame::DrawnDeal { p, slot: me, stage: 0, give, to: p });
            for _ in 0..5 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
        }
        Power::TealPredators => push(s, PFrame::BayOwlPick { p, slot: me, done: 0 }),
        Power::TealRodentRoll => {
            s.stack.push(Frame::RollDice { p, slot: me, n: 5, mask: 1 << Food::Rodent as u8, use_: RollUse::Rodents, k: 0, got: 0 })
        }
        pw => super::americas::push_americas_teal(s, p, h, c, pw),
    }
}

pub fn push_asia_yellow(s: &mut GameState, p: Seat, _h: Habitat, _c: usize, pw: Power) {
    match pw {
        Power::LayNestGroup => push(s, PFrame::TailorNest { p }),
        Power::CopyBonus { left } => {
            let q = neighbor(s, p, left);
            // The neighbour shows their bonus cards ([DECISION] A8: to all).
            s.bonus_public.0 |= s.player(q).bonus.0;
            let k = (s.player(p).copied[0] != NO_COPY) as u8;
            push(s, PFrame::BonusCopy { p, q, k });
        }
        pw => super::americas::push_americas_yellow(s, p, _h, _c, pw),
    }
}

// ---------------------------------------------------------------------------
// Decisions
// ---------------------------------------------------------------------------

/// Resource keys for `ResourcePay`: every unit `p` could discard, ascending.
fn resource_units(s: &GameState, p: Seat) -> SmallVec<[u16; 48]> {
    let pl = s.player(p);
    let mut out: SmallVec<[u16; 48]> = SmallVec::new();
    for &f in s.cfg.foods() {
        for _ in 0..pl.food[f as usize] {
            out.push(f as u16);
        }
    }
    for (h, c, sl) in pl.birds() {
        for _ in 0..sl.eggs {
            out.push(6 + slot_index(h, c) as u16);
        }
    }
    for cd in pl.hand.iter() {
        out.push(21 + cd.0);
    }
    out
}

fn key_step(k: u16) -> Step {
    if k < 6 {
        Step::Food(Food::from_index(k as usize))
    } else if k < 21 {
        let (h, c) = slot_of((k - 6) as u8);
        Step::Slot(h, c as u8)
    } else {
        Step::Card(CardId(k - 21))
    }
}

fn step_key(st: Step) -> u16 {
    match st {
        Step::Food(f) => f as u16,
        Step::Slot(h, c) => 6 + slot_index(h, c as usize) as u16,
        Step::Card(cd) => 21 + cd.0,
        _ => unreachable!(),
    }
}

pub(super) fn asia_legal(s: &GameState, pf: &PFrame, out: &mut SmallVec<[Step; 32]>) {
    match *pf {
        PFrame::DicePick { k, picked, min, decline, .. } => {
            if picked < k {
                for face in FACES {
                    if face as u8 >= min && s.feeder[face as usize] > 0 {
                        out.push(Step::Die(face, face.foods().0));
                    }
                }
            }
            // The rest from outside the feeder, if there are that many.
            if k as u32 <= 5 - s.feeder_count() as u32 {
                out.push(Step::Stop);
            }
            if decline && picked == 0 {
                out.push(Step::No);
            }
        }
        PFrame::LuckMore { .. } | PFrame::OwlMore { .. } => {
            out.push(Step::Yes);
            out.push(Step::No);
        }
        PFrame::OwlCheck { .. } => {}
        PFrame::DrawnDeal { p, stage, .. } => {
            if stage == 2 {
                for q in s.seats().filter(|&q| q != p) {
                    out.push(Step::Seat(q));
                }
            } else {
                for cd in s.drawn.iter() {
                    out.push(Step::Card(cd));
                }
            }
        }
        PFrame::DrawnTuckN { left, min_id, .. } => {
            let cands: SmallVec<[u16; 8]> = s.drawn.iter().map(|c| c.0).filter(|&c| c >= min_id).collect();
            let need = (left as usize).min(cands.len()).saturating_sub(1);
            for &c in &cands {
                if cands.iter().filter(|&&d| d > c).count() >= need {
                    out.push(Step::Card(CardId(c)));
                }
            }
        }
        PFrame::ResourcePay { p, left, min_key } => {
            if bonus_pool_nonempty(s) {
                let units = resource_units(s, p);
                let mut last = u16::MAX;
                for (i, &k) in units.iter().enumerate() {
                    // Units at or after this one must finish the payment.
                    if k >= min_key && k != last && units.len() - i >= left as usize {
                        out.push(key_step(k));
                        last = k;
                    }
                }
            }
            if left == 2 {
                out.push(Step::Stop);
            }
        }
        PFrame::CopyWhiteSeat { p, h, .. } => {
            for q in neighbors(s, p) {
                if !white_targets(s, q, h).is_empty() {
                    out.push(Step::Seat(q));
                }
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::CopyWhitePick { h, q, .. } => {
            for (bh, bc) in white_targets(s, q, h) {
                out.push(Step::Slot(bh, bc));
            }
        }
        PFrame::BonusCopy { q, .. } => {
            for b in s.player(q).bonus.iter() {
                out.push(Step::Bonus(b));
            }
        }
        PFrame::ScoreBonus { p, swap, .. } => {
            for b in s.player(p).bonus.iter() {
                out.push(Step::Bonus(b));
            }
            // Red-Crowned Crane discards the scored card: declining can be
            // better (a card worth more at game end). Great Indian Bustard
            // keeps it and only caches, never worse: forced ([DECISION] A9).
            if swap {
                out.push(Step::Stop);
            }
        }
        PFrame::TailorNest { p } => {
            let g = tailor_groups(s.player(p));
            for t in 0..4u8 {
                if g.iter().any(|e| e.0 == t) {
                    out.push(Step::Action(t));
                }
            }
        }
        PFrame::TailorGroup { p, nest } => {
            for (t, first, _) in tailor_groups(s.player(p)) {
                if t == nest {
                    let (h, c) = slot_of(first);
                    out.push(Step::Slot(h, c as u8));
                }
            }
        }
        PFrame::TrayDiscard { min_id, n, .. } => {
            for cd in s.tray_cards() {
                if cd.0 >= min_id {
                    out.push(Step::Card(cd));
                }
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::RookPick { p, .. } => {
            for &f in s.cfg.foods() {
                if s.player(p).food[f as usize] > 0 {
                    out.push(Step::Food(f));
                }
            }
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
        }
        PFrame::MuniaPick { .. } => {
            out.push(Step::Food(Food::Seed));
            if deck_nonempty(s) {
                out.push(Step::Deck);
            }
        }
        PFrame::CrowCache { p, .. } => {
            for &f in s.cfg.foods() {
                if s.player(p).food[f as usize] > 0 {
                    out.push(Step::Food(f));
                }
            }
        }
        PFrame::MayTuck { p, .. } => {
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::CardForLay { p, .. } => {
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
        }
        PFrame::GiveSeat { p, .. } => {
            if !s.player(p).hand.is_empty() {
                for q in s.seats().filter(|&q| q != p) {
                    out.push(Step::Seat(q));
                }
            }
        }
        PFrame::GiveHandCard { p, .. } => {
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
        }
        PFrame::EggForCard { p } => {
            if deck_nonempty(s) {
                for (h, c, sl) in s.player(p).birds() {
                    if sl.eggs > 0 {
                        out.push(Step::Slot(h, c as u8));
                    }
                }
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::DiscardForEgg { p, food } => {
            // From the supply only (the card says so; B:Coal Tit 20250524).
            if s.player(p).food[food as usize] > 0 && has_room(s.player(p), 0, NOSLOT) {
                out.push(Step::Food(food));
                out.push(Step::Stop);
            }
        }
        PFrame::CacheOpt { p, h, food } => {
            if s.player(p).food[food as usize] > 0 && s.player(p).birds_in(h) > 0 {
                out.push(Step::Yes);
                out.push(Step::No);
            }
        }
        PFrame::HornbillTuck { p, h, .. } => {
            let pl = s.player(p);
            if !pl.hand.is_empty() {
                for c in 0..pl.birds_in(h) {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::CardForFood { p, .. } => {
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::CacheGain { left, cache_left, min, mask, .. } => {
            if left > 0 && cache_left > 0 {
                for f in foods_in(s, mask) {
                    if f as u8 >= min {
                        out.push(Step::Food(f));
                    }
                }
            }
            out.push(Step::Stop);
        }
        PFrame::CacheSpread { p, slots, min, n } => {
            if slots != 0 {
                for &f in s.cfg.foods() {
                    if f as u8 >= min && s.player(p).food[f as usize] > 0 {
                        out.push(Step::Food(f));
                    }
                }
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::BayOwlPick { p, slot, done } => {
            for (h, c) in bay_owl_targets(s, p, slot, done) {
                out.push(Step::Slot(h, c as u8));
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::MoveFish { p, slot } => {
            let (h, c) = slot_of(slot);
            if s.player(p).slot(h, c).cached[Food::Fish as usize] > 0 {
                out.push(Step::Yes);
                out.push(Step::No);
            }
        }
        PFrame::TuckUpTo { p, left, min_id, n, need, .. } => {
            let cands: SmallVec<[u16; 16]> = s.player(p).hand.iter().map(|c| c.0).filter(|&c| c >= min_id).collect();
            if left > 0 {
                // A "tuck exactly" (Twite) never strands itself: enough
                // higher cards must remain to finish, as far as cards exist.
                let must = (need.saturating_sub(n) as usize).min(cands.len()).saturating_sub(1);
                for &c in &cands {
                    if cands.iter().filter(|&&d| d > c).count() >= must {
                        out.push(Step::Card(CardId(c)));
                    }
                }
            }
            if n >= need || cands.is_empty() || left == 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::NeighborHabitat { p, left, .. } => {
            let q = neighbor(s, p, left);
            for o in HABITATS {
                if s.player(q).spaces_in(o) < ROW_LEN {
                    out.push(Step::Habitat(o));
                }
            }
        }
        _ => super::americas::americas_legal(s, pf, out),
    }
}

/// Tuck every card of `drawn` behind `slot` of `p` (Eurasian Eagle-Owl: they
/// were revealed, so they are public tucks); a predator success.
fn owl_tuck(s: &mut GameState, p: Seat, slot: u8) {
    let cards = s.drawn;
    if cards.is_empty() {
        return;
    }
    let (h, c) = slot_of(slot);
    s.player_mut(p).slot_mut(h, c).tucked += cards.len() as u8;
    s.tucked = s.tucked.union(&cards);
    s.tucked_public = s.tucked_public.union(&cards);
    s.drawn = CardSet::EMPTY;
    s.held_public = s.held_public.minus(&cards);
    tucked_by(s, p);
    predator_succeeded_by(s, p);
}

pub(super) fn discard_drawn(s: &mut GameState) {
    let rest = s.drawn;
    s.drawn = CardSet::EMPTY;
    s.held_public = s.held_public.minus(&rest);
    s.discard_all(rest);
}

/// Move card `cd` of `drawn` to `q`'s hand; `p` (the owner) knows it.
pub(super) fn drawn_to_hand(s: &mut GameState, p: Seat, q: Seat, cd: CardId) {
    let public = s.held_public.contains(cd);
    s.drawn.remove(cd);
    s.held_public.remove(cd);
    s.player_mut(q).hand.insert(cd);
    if public {
        s.player_mut(q).hand_public.insert(cd);
    } else {
        // Known to the chooser and the receiver only (W2).
        s.know_only(cd, 1 << p.0 | 1 << q.0);
    }
}

pub(super) fn drawn_tuck(s: &mut GameState, p: Seat, slot: u8, cd: CardId) {
    let public = s.held_public.contains(cd);
    s.drawn.remove(cd);
    s.held_public.remove(cd);
    let (h, c) = slot_of(slot);
    s.player_mut(p).slot_mut(h, c).tucked += 1;
    s.tucked.insert(cd);
    if public {
        s.tucked_public.insert(cd);
    } else {
        s.know_only(cd, 1 << p.0);
    }
    tucked_by(s, p);
}

fn tuck_up_to_finish(s: &mut GameState, p: Seat, slot: u8, n: u8, then: Option<TuckBenefit>) {
    if n == 0 {
        return;
    }
    match then {
        None => {}
        // The tucks have their own worth: the egg may be declined (E17).
        Some(TuckBenefit::LayThis) => offer_lay(s, p, slot, 1, true),
        Some(TuckBenefit::Gain(mask)) => {
            if mask.count_ones() == 1 {
                gain(s, p, single(mask), 1);
            } else {
                push(s, PFrame::GainChoice { p, left: 1, mask, min: 0 });
            }
        }
        Some(t) => panic!("TuckUpTo then {t:?}"),
    }
}

fn tray_discard_finish(s: &mut GameState, p: Seat, slot: u8, hit: bool) {
    if hit {
        offer_lay(s, p, slot, 1, false);
    }
    // Then refill the tray (B:Red-Wattled Lapwing 20260520: refill, not reset).
    for k in (0..3).rev() {
        if s.tray[k] == NO_BIRD {
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k as u8) });
        }
    }
}

pub(super) fn asia_apply(s: &mut GameState, pf: PFrame, step: Step) {
    match (pf, step) {
        (PFrame::DicePick { p, slot, k, picked, n, mask, use_, decline, .. }, Step::Die(face, _)) => {
            s.feeder[face as usize] -= 1;
            if picked + 1 < k && s.feeder_count() > 0 {
                push(s, PFrame::DicePick { p, slot, k, picked: picked + 1, min: face as u8, n, mask, use_, decline });
            } else {
                dice_rolled(s, p, slot, n, mask, use_);
            }
        }
        (PFrame::DicePick { p, slot, n, mask, use_, .. }, Step::Stop) => dice_rolled(s, p, slot, n, mask, use_),
        (PFrame::DicePick { .. }, Step::No) => {}
        (PFrame::LuckMore { p, slot, n, mask, k, got }, Step::Yes) => {
            s.stack.push(Frame::RollDice { p, slot, n, mask, use_: RollUse::PushLuck, k, got })
        }
        (PFrame::LuckMore { p, .. }, Step::No) => predator_succeeded_by(s, p),
        (PFrame::OwlMore { p, slot }, Step::Yes) => {
            push(s, PFrame::OwlCheck { p, slot });
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Owl { p, slot } });
        }
        (PFrame::OwlMore { p, slot }, Step::No) => owl_tuck(s, p, slot),
        (PFrame::DrawnDeal { p, slot, stage, give, to }, st) => match (stage, st) {
            (0, Step::Card(cd)) => {
                drawn_to_hand(s, p, p, cd);
                if !s.drawn.is_empty() {
                    push(s, PFrame::DrawnDeal { p, slot, stage: 1, give, to });
                }
            }
            (1, Step::Card(cd)) => {
                drawn_tuck(s, p, slot, cd);
                if give && !s.drawn.is_empty() {
                    push(s, PFrame::DrawnDeal { p, slot, stage: 2, give, to });
                } else {
                    discard_drawn(s);
                }
            }
            (2, Step::Seat(q)) => push(s, PFrame::DrawnDeal { p, slot, stage: 3, give, to: q }),
            (3, Step::Card(cd)) => {
                drawn_to_hand(s, p, to, cd);
                discard_drawn(s);
            }
            _ => panic!("DrawnDeal stage {stage} with {st:?}"),
        },
        (PFrame::DrawnTuckN { p, slot, left, .. }, Step::Card(cd)) => {
            drawn_tuck(s, p, slot, cd);
            if left > 1 && s.drawn.iter().any(|d| d.0 > cd.0) {
                push(s, PFrame::DrawnTuckN { p, slot, left: left - 1, min_id: cd.0 + 1 });
            } else {
                for d in s.drawn.iter().collect::<SmallVec<[CardId; 4]>>() {
                    drawn_to_hand(s, p, p, d);
                }
            }
        }
        (PFrame::ResourcePay { p, .. }, Step::Stop) => {
            let _ = p;
        }
        (PFrame::ResourcePay { p, left, .. }, st) => {
            match st {
                Step::Food(f) => {
                    // From the supply (B:Crested Ibis 20221210); spent nectar
                    // goes to the [wetland] space (appendix p.11).
                    // (Only with Oceania's spent-nectar spaces, AE p.7.)
                    let oceania = s.cfg.oceania();
                    let pl = s.player_mut(p);
                    pl.food[f as usize] -= 1;
                    if f == Food::Nectar && oceania {
                        pl.spent_nectar[Habitat::Wetland as usize] += 1;
                    }
                }
                Step::Slot(h, c) => s.player_mut(p).slot_mut(h, c as usize).eggs -= 1,
                Step::Card(cd) => {
                    let pl = s.player_mut(p);
                    pl.hand.remove(cd);
                    pl.hand_public.remove(cd);
                    s.discard_push(cd);
                }
                _ => panic!("bad resource {st:?}"),
            }
            if left > 1 {
                push(s, PFrame::ResourcePay { p, left: left - 1, min_key: step_key(st) });
            } else {
                push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
            }
        }
        (PFrame::CopyWhiteSeat { p, h, c }, Step::Seat(q)) => push(s, PFrame::CopyWhitePick { p, h, c, q }),
        (PFrame::CopyWhiteSeat { .. }, Step::Stop) => {}
        (PFrame::CopyWhitePick { p, h, c, q }, Step::Slot(bh, bc)) => {
            let pw = power_of(CardId(s.player(q).slot(bh, bc as usize).bird));
            push_white_power(s, p, h, c as usize, pw, true);
        }
        (PFrame::BonusCopy { p, k, .. }, Step::Bonus(b)) => s.player_mut(p).copied[k as usize] = b.0,
        (PFrame::ScoreBonus { p, slot, swap }, Step::Bonus(b)) => {
            let pl = s.player(p);
            let def = &BONUS_CARDS[b.0 as usize];
            let pts = def.vp.score(score::bonus_count(pl, b)).min(255) as u8;
            let (h, c) = slot_of(slot);
            // [DECISION] A9: the scored card is shown; Red-Crowned Crane's
            // [wild] are cached as [rodent] (only Pellet Dissector reads the
            // type of cached food, and it counts [rodent]).
            let f = if swap { Food::Rodent } else { Food::Seed };
            super::add_cache(s, p, h, c, f, pts);
            if swap {
                s.player_mut(p).bonus.remove(b);
                s.bonus_left_hand(b);
                s.bonus_public.remove(b);
                s.bonus_discard.insert(b);
                s.stack.push(Frame::DrawBonus { p, to_limbo: false });
            } else {
                s.bonus_public.insert(b);
            }
        }
        (PFrame::ScoreBonus { .. }, Step::Stop) => {}
        (PFrame::TailorNest { p }, Step::Action(t)) => push(s, PFrame::TailorGroup { p, nest: t }),
        (PFrame::TailorGroup { p, nest }, Step::Slot(h, c)) => {
            let first = slot_index(h, c as usize);
            let g = tailor_groups(s.player(p));
            let (_, _, room) = *g.iter().find(|e| e.0 == nest && e.1 == first).expect("group");
            lay_each(s, p, room, false);
        }
        (PFrame::TrayDiscard { p, slot, predator, n, hit, .. }, Step::Card(cd)) => {
            let k = s.tray.iter().position(|&b| b == cd.0).expect("tray card");
            s.tray[k] = NO_BIRD;
            s.discard_push(cd);
            let b = bird(cd);
            let hit = hit || if predator { b.predator } else { b.lives_in(Habitat::Grassland) };
            push(s, PFrame::TrayDiscard { p, slot, predator, min_id: cd.0 + 1, n: n + 1, hit });
        }
        (PFrame::TrayDiscard { p, slot, hit, .. }, Step::Stop) => tray_discard_finish(s, p, slot, hit),
        (PFrame::RookPick { p, slot }, st) => {
            match st {
                Step::Food(f) => {
                    let (h, c) = slot_of(slot);
                    let pl = s.player_mut(p);
                    pl.food[f as usize] -= 1;
                    pl.slot_mut(h, c).cached[f as usize] += 1;
                    super::note_cache(s, p);
                }
                Step::Card(cd) => tuck_from_hand(s, p, slot, cd),
                _ => panic!("bad Rook step {st:?}"),
            }
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot } });
        }
        (PFrame::MuniaPick { p, .. }, Step::Food(f)) => gain(s, p, f, 1),
        (PFrame::MuniaPick { p, slot }, Step::Deck) => s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot } }),
        (PFrame::CrowCache { p, slot }, Step::Food(f)) => {
            let target = cache_target(s.player(p), all_slots(s.player(p)), f);
            // "On any bird" (§AS-5.2, [DECISION] A10): here unless a bird wants it.
            let tgt = if special({
                let (h, c) = slot_of(target);
                s.player(p).slot(h, c)
            }) == Some(f)
            {
                target
            } else {
                slot
            };
            let (h, c) = slot_of(tgt);
            let pl = s.player_mut(p);
            pl.food[f as usize] -= 1;
            pl.slot_mut(h, c).cached[f as usize] += 1;
            super::note_cache(s, p);
            push(s, PFrame::MayTuck { p, slot });
        }
        (PFrame::MayTuck { p, slot }, Step::Card(cd)) => tuck_from_hand(s, p, slot, cd),
        (PFrame::MayTuck { .. }, Step::Stop) => {}
        (PFrame::CardForLay { p, slot }, Step::Card(cd)) => {
            let pl = s.player_mut(p);
            pl.hand.remove(cd);
            pl.hand_public.remove(cd);
            s.discard_push(cd);
            if slot == NOSLOT {
                // On any bird (Red-Breasted Meadowlark, RULES-AMERICAS §AM-6.5).
                push(s, PFrame::LayWhere { p, cond: EggCond::Any });
            } else {
                offer_lay(s, p, slot, 1, false);
            }
        }
        (PFrame::GiveSeat { p, slot, lay }, Step::Seat(q)) => push(s, PFrame::GiveHandCard { p, q, slot, lay }),
        (PFrame::GiveHandCard { p, q, slot, lay }, Step::Card(cd)) => {
            // The giver and the receiver know the card (as [DECISION] O12).
            let public = s.player(p).hand_public.contains(cd);
            let pl = s.player_mut(p);
            pl.hand.remove(cd);
            pl.hand_public.remove(cd);
            s.player_mut(q).hand.insert(cd);
            if public {
                s.player_mut(q).hand_public.insert(cd);
            } else {
                s.know_only(cd, 1 << p.0 | 1 << q.0);
            }
            if lay {
                offer_lay(s, p, slot, 2, false);
            } else {
                s.stack.push(draw_cards(p, 2));
            }
        }
        (PFrame::EggForCard { p }, Step::Slot(h, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs -= 1;
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(p) });
        }
        (PFrame::EggForCard { .. }, Step::Stop) => {}
        (PFrame::DiscardForEgg { p, food }, Step::Food(_)) => {
            s.player_mut(p).food[food as usize] -= 1;
            push(s, PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false, decline: Decline::Never });
        }
        (PFrame::DiscardForEgg { .. }, Step::Stop) => {}
        (PFrame::CacheOpt { p, h, food }, Step::Yes) => {
            // Which bird holds it does not matter ([DECISION] A25), except
            // that a bird that may move away loses it (A10).
            let pl = s.player_mut(p);
            let c = (0..pl.birds_in(h)).find(|&c| keeps_cache(pl.slot(h, c))).unwrap_or(0);
            pl.food[food as usize] -= 1;
            pl.slot_mut(h, c).cached[food as usize] += 1;
            super::note_cache(s, p);
        }
        (PFrame::CacheOpt { .. }, Step::No) => {}
        (PFrame::HornbillTuck { p, h, food }, Step::Slot(_, c)) => {
            push(s, PFrame::CacheOpt { p, h, food });
            push(s, PFrame::TuckCardTo { p, slot: slot_index(h, c as usize), min_id: 0 });
        }
        (PFrame::HornbillTuck { p, h, food }, Step::Stop) => push(s, PFrame::CacheOpt { p, h, food }),
        (PFrame::CardForFood { p, food }, Step::Card(cd)) => {
            let pl = s.player_mut(p);
            pl.hand.remove(cd);
            pl.hand_public.remove(cd);
            s.discard_push(cd);
            gain(s, p, food, 1);
        }
        (PFrame::CardForFood { .. }, Step::Stop) => {}
        (PFrame::CacheGain { p, slot, left, cache_left, mask, .. }, Step::Food(f)) => {
            note_gained(s, p, f);
            let (h, c) = slot_of(slot);
            super::add_cache(s, p, h, c, f, 1);
            if left > 1 && cache_left > 1 {
                push(s, PFrame::CacheGain { p, slot, left: left - 1, cache_left: cache_left - 1, min: f as u8, mask });
            } else if left > 1 {
                push(s, PFrame::GainChoice { p, left: left - 1, mask, min: 0 });
            }
        }
        (PFrame::CacheGain { p, left, mask, .. }, Step::Stop) => {
            if left > 0 {
                push(s, PFrame::GainChoice { p, left, mask, min: 0 });
            }
        }
        (PFrame::CacheSpread { p, slots, n, .. }, Step::Food(f)) => {
            let t = cache_target(s.player(p), slots, f);
            let (h, c) = slot_of(t);
            let pl = s.player_mut(p);
            pl.food[f as usize] -= 1;
            pl.slot_mut(h, c).cached[f as usize] += 1;
            super::note_cache(s, p);
            let rest = slots & !(1 << t);
            if rest != 0 {
                push(s, PFrame::CacheSpread { p, slots: rest, min: f as u8, n: n + 1 });
            }
        }
        (PFrame::CacheSpread { .. }, Step::Stop) => {}
        (PFrame::BayOwlPick { p, slot, done }, Step::Slot(h, c)) => {
            push(s, PFrame::BayOwlPick { p, slot, done: done | 1 << slot_index(h, c as usize) });
            push_brown(s, p, h, c as usize);
        }
        (PFrame::BayOwlPick { .. }, Step::Stop) => {}
        (PFrame::MoveFish { p, slot }, Step::Yes) => {
            // Moved, not gained (as §EU-3.3).
            let (h, c) = slot_of(slot);
            let pl = s.player_mut(p);
            pl.slot_mut(h, c).cached[Food::Fish as usize] -= 1;
            pl.food[Food::Fish as usize] += 1;
        }
        (PFrame::MoveFish { .. }, Step::No) => {}
        (PFrame::TuckUpTo { p, slot, left, n, need, then, .. }, Step::Card(cd)) => {
            tuck_from_hand(s, p, slot, cd);
            if left > 1 {
                push(s, PFrame::TuckUpTo { p, slot, left: left - 1, min_id: cd.0 + 1, n: n + 1, need, then });
            } else {
                tuck_up_to_finish(s, p, slot, n + 1, then);
            }
        }
        (PFrame::TuckUpTo { p, slot, n, then, .. }, Step::Stop) => tuck_up_to_finish(s, p, slot, n, then),
        (PFrame::NeighborHabitat { p, h, c, left }, Step::Habitat(o)) => {
            let q = neighbor(s, p, left);
            // Only the card moves: its eggs and food are discarded, its tucked
            // cards leave play (appendix p.9; [DECISION] A5, as O21).
            let i = slot_index(h, c as usize);
            let pl = s.player_mut(p);
            let moved = *pl.slot(h, c as usize);
            for x in c as usize..pl.birds_in(h) - 1 {
                *pl.slot_mut(h, x) = *pl.slot(h, x + 1);
            }
            let last = pl.birds_in(h) - 1;
            *pl.slot_mut(h, last) = MatSlot::EMPTY;
            pl.row_len[h as usize] -= 1;
            pl.pink_spent &= !(1 << i);
            s.laid_turn &= !(1 << i);
            s.tucked_lost += moved.tucked;
            let ql = s.player_mut(q);
            let col = ql.birds_in(o);
            *ql.slot_mut(o, col) = MatSlot { bird: moved.bird, ..MatSlot::EMPTY };
            ql.row_len[o as usize] += 1;
            super::americas::hornero_moved_onto(ql, o, col);
            s.stack.push(draw_cards(p, 3));
        }
        (pf, st) => super::americas::americas_apply(s, pf, st),
    }
}

/// Automatic Asia frames. None if `pf` is not one handled here.
pub(super) fn asia_settle(s: &mut GameState, pf: PFrame) -> Option<bool> {
    Some(match pf {
        PFrame::OwlCheck { p, slot } => {
            s.stack.pop();
            let cnt = s.drawn.len();
            // A star wingspan is any positive length: as small as possible
            // (appendix p.11), which never changes "< 110" for whole numbers.
            let sum: u32 = s.drawn.iter().map(|c| bird(c).wingspan as u32).sum();
            if cnt == 0 {
            } else if sum >= 110 {
                discard_drawn(s);
            } else if cnt < 3 && deck_nonempty(s) {
                push(s, PFrame::OwlMore { p, slot });
            } else {
                owl_tuck(s, p, slot);
            }
            true
        }
        _ => return super::americas::americas_settle(s, pf),
    })
}

/// A decision frame with no legal step was popped: finish what was done.
pub(super) fn asia_empty(s: &mut GameState, pf: PFrame) {
    match pf {
        PFrame::DrawnDeal { .. } | PFrame::DrawnTuckN { .. } => discard_drawn(s),
        PFrame::TuckUpTo { p, slot, n, then, .. } => tuck_up_to_finish(s, p, slot, n, then),
        PFrame::TrayDiscard { p, slot, hit, n, .. } if n > 0 => tray_discard_finish(s, p, slot, hit),
        // Great Hornbill with an empty hand (or no bird in the row): the
        // "and/or cache 1 [fruit]" part still follows (§AS-5.4).
        PFrame::HornbillTuck { p, h, food } => push(s, PFrame::CacheOpt { p, h, food }),
        pf => super::americas::americas_empty(s, pf),
    }
}

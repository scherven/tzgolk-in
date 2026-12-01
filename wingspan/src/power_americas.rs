//! Americas bird powers at run time (RULES-AMERICAS §AM-6). A child module
//! of `power`, so it shares that module's helpers and conventions.

use super::*;
use crate::data::powers::{EachCond, HumKind};
use crate::hum::{self, HFrame, HumMode, ALL_GROUPS, ALL_HABS};

const CORE_FOODS_MASK: u8 = 0b11111;

fn hum_frame(p: Seat, habs: u8, mode: HumMode, groups: u8, decline: bool, left: u8) -> Frame {
    Frame::Hum(HFrame::Pick { p, habs, mode, groups, decline, left })
}

fn hum_mode(k: HumKind) -> HumMode {
    match k {
        HumKind::Attract => HumMode::Attract,
        HumKind::Return => HumMode::Return,
        HumKind::Any => HumMode::Any,
    }
}

/// One player's turn of an all-players hummingbird power (§AM-6.1): each
/// may decline.
pub(super) fn all_hum_frame(q: Seat, k: HumKind) -> Frame {
    hum_frame(q, ALL_HABS, hum_mode(k), ALL_GROUPS, true, 1)
}

/// A bird moved onto (or now also covers) the space of Rufous Hornero's
/// placeholder eggs in `h`: they move to the next empty space, or are
/// discarded when there is none (AE p.9, [DECISION] M15).
pub(super) fn hornero_moved_onto(pl: &mut Player, h: Habitat, c: usize) {
    let Some((x, n)) = pl.hornero_at(h) else { return };
    let sp = pl.space_of(h, c);
    let covered = x == sp || (pl.slot(h, c).wide && x == sp + 1);
    if !covered {
        return;
    }
    let next = pl.spaces_in(h);
    pl.hornero[h as usize] = if next < ROW_LEN { next as u8 | n << 3 } else { NO_HORNERO };
}

/// Birds adjacent to (h, c) whose nest counts as `nest` (star nests count,
/// B:Orinoco Goose 20260712; no diagonals, AE p.9).
fn adjacent_nests(pl: &Player, h: Habitat, c: usize, nest: Nest) -> usize {
    adjacent(pl, h, c).iter().filter(|&&(bh, bc)| bird(CardId(pl.slot(bh, bc).bird)).nest.matches(nest)).count()
}

/// Can a bird of `p`'s mat be laid on per `cond`?
fn each_slots(pl: &Player, cond: EachCond) -> u16 {
    slots_where(pl, |_, _, sl| {
        let b = bird(CardId(sl.bird));
        match cond {
            EachCond::CostHas(m) => (0..N_FOOD).any(|f| m >> f & 1 == 1 && b.cost.food[f] > 0),
            EachCond::CostWild => b.cost.wild > 0,
            EachCond::NotBrown => b.color != PowerColor::Brown,
            EachCond::LimitAtLeast(k) => b.egg_limit >= k,
        }
    })
}

fn room_in(pl: &Player, slots: u16) -> bool {
    (0..15u8).any(|i| {
        let (h, c) = slot_of(i);
        slots >> i & 1 == 1 && c < pl.birds_in(h) && room_at(pl, h, c) > 0
    })
}

/// Brown birds of `q` (in `row`, 3: any) whose power the bird at (p, h, c)
/// can copy now. A copy made by a copy power may not copy another copy power
/// ([DECISION] O17); the action-cube movers are never copied (they do
/// nothing then, B:Great Kiskadee 20260713b).
fn copy_targets_of(s: &GameState, p: Seat, h: Habitat, c: usize, q: Seat, row: u8, depth: u8) -> SmallVec<[(Habitat, u8); 15]> {
    let ql = s.player(q);
    let mut out = SmallVec::new();
    for r in HABITATS {
        if row != 3 && r as u8 != row {
            continue;
        }
        for t in 0..ql.birds_in(r) {
            let card = CardId(ql.slot(r, t).bird);
            if bird(card).color != PowerColor::Brown {
                continue;
            }
            let pw = power_of(card);
            if (depth >= 1 && is_repeat(pw)) || cube_only(pw) {
                continue;
            }
            if brown_power_usable(s, p, h, c, pw, depth + 1) {
                out.push((r, t as u8));
            }
        }
    }
    out
}

fn has_cost(card: CardId, f: Food) -> bool {
    bird(card).cost.food[f as usize] > 0
}

fn feeder_shows(s: &GameState) -> u8 {
    let mut m = 0u8;
    for face in FACES {
        if s.feeder[face as usize] > 0 {
            let (a, b) = face.foods();
            m |= 1 << a as u8;
            if let Some(b) = b {
                m |= 1 << b as u8;
            }
        }
    }
    m
}

fn others_supply(s: &GameState, p: Seat) -> u8 {
    s.seats()
        .filter(|&q| q != p)
        .fold(0u8, |m, q| m | (0..N_FOOD).filter(|&f| s.player(q).food[f] > 0).fold(0u8, |a, f| a | 1 << f))
}

fn firewood_ok(pl: &Player, me: u8, into: bool) -> bool {
    let (h, c) = slot_of(me);
    if into {
        room_at(pl, h, c) > 0 && pl.birds().any(|(bh, bc, sl)| slot_index(bh, bc) != me && sl.eggs > 0)
    } else {
        pl.slot(h, c).eggs > 0 && pl.birds().any(|(bh, bc, _)| slot_index(bh, bc) != me && room_at(pl, bh, bc) > 0)
    }
}

fn largest_tray(s: &GameState) -> SmallVec<[CardId; 3]> {
    let max = s.tray_cards().map(|c| bird(c).wingspan).max().unwrap_or(0);
    // A star wingspan is any length (AE p.10): it may be the largest.
    s.tray_cards().filter(|&c| bird(c).wingspan == 0 || bird(c).wingspan == max).collect()
}

// ---------------------------------------------------------------------------
// Usability
// ---------------------------------------------------------------------------

pub(super) fn americas_brown_usable(s: &GameState, p: Seat, h: Habitat, c: usize, pw: Power, depth: u8) -> bool {
    let pl = s.player(p);
    let me = slot_index(h, c);
    match pw {
        Power::AttractHum { other_row } => {
            let habs = if other_row { ALL_HABS & !(1 << h as u8) } else { ALL_HABS };
            hum::any_ok(s, p, habs, HumMode::Attract, ALL_GROUPS)
        }
        Power::TuckForHum { attract } => {
            !pl.hand.is_empty()
                && hum::any_ok(s, p, ALL_HABS, if attract { HumMode::Attract } else { HumMode::Return }, ALL_GROUPS)
        }
        Power::TuckReturnRow => !pl.hand.is_empty() && pl.has_hum(h),
        Power::ReturnIfIn { h: rh } => pl.has_hum(rh),
        Power::HumGroups { groups } => hum::any_ok(s, p, ALL_HABS, HumMode::Any, groups),
        Power::AllHum { kind } => s.seats().any(|q| hum::any_ok(s, q, ALL_HABS, hum_mode(kind), ALL_GROUPS)),
        Power::DiscardForHum { food } => avail(s, p, food) > 0 && hum::any_ok(s, p, ALL_HABS, HumMode::Any, ALL_GROUPS),
        Power::HumDownTuck2 => pl.track.iter().any(|&x| x > 0) && deck_nonempty(s),
        Power::BatFalcon => hum::hum_pool(s) != 0,
        Power::ResetCacheAll { .. } | Power::ResetCacheAllGain { .. } | Power::CacheSupplyPred { .. } => true,
        Power::PotooGain | Power::Curassow | Power::Oilbird => true,
        Power::Seriema => avail(s, p, Food::Seed) > 0,
        Power::LayIfAdjacentNest { nest } => room_at(pl, h, c) > 0 && adjacent_nests(pl, h, c, nest) > 0,
        Power::LayOnEmpty => pl.birds().any(|(bh, bc, sl)| sl.eggs == 0 && room_at(pl, bh, bc) > 0),
        Power::CardForLayAny => !pl.hand.is_empty() && has_room(pl, 0, NOSLOT),
        Power::CachedForLay2 => room_at(pl, h, c) > 0 && pl.birds().any(|(_, _, sl)| sl.cached_total() > 0),
        Power::MoveEggs => firewood_ok(pl, me, true) || firewood_ok(pl, me, false),
        Power::Seedeater => {
            let nbr = [c.wrapping_sub(1), c + 1].iter().any(|&b| b < pl.birds_in(h) && room_at(pl, h, b) > 0);
            avail(s, p, Food::Seed) > 0 && (nbr || (avail(s, p, Food::Seed) > 1 && room_at(pl, h, c) > 0))
        }
        Power::DeckSort { .. } => deck_nonempty(s),
        Power::CardsForCards { .. } => !pl.hand.is_empty() && any_card_to_draw(s),
        Power::EggDraw => pl.total_eggs() > 0 && any_card_to_draw(s),
        Power::TrayLargest => s.tray_cards().next().is_some(),
        Power::Jacana => s.tray.iter().any(|&b| b == NO_BIRD) && deck_nonempty(s),
        Power::NeighborCards { left } => {
            let q = neighbor(s, p, left);
            q != p && s.player(q).hand.len() >= 2 && any_card_to_draw(s)
        }
        Power::Limpkin => {
            s.tray_cards().any(|cd| has_cost(cd, Food::Invertebrate)) || pl.hand.iter().any(|cd| has_cost(cd, Food::Invertebrate))
        }
        Power::TuckSmallCache { below } => pl.hand.iter().any(|cd| small(cd.0, below)),
        Power::Grackle => deck_nonempty(s) || !pl.hand.is_empty(),
        Power::IbisTuckDraw => !pl.hand.is_empty(),
        Power::Screamer => !pl.hand.is_empty() || (pl.slot(h, c).tucked > 0 && any_card_to_draw(s)),
        Power::FoodDraw2Tuck { food } => avail(s, p, food) > 0 && any_card_to_draw(s),
        Power::GainNotInFeeder => feeder_shows(s) & CORE_FOODS_MASK != CORE_FOODS_MASK,
        Power::GainOthersHave => others_supply(s, p) & s.cfg.food_mask() != 0,
        Power::GiveForTwo { food } => pl.food[food as usize] > 0,
        Power::AllEggForCoreFood { h: eh } => {
            s.seats().any(|q| (0..s.player(q).birds_in(eh)).any(|b| s.player(q).slot(eh, b).eggs > 0))
        }
        Power::CopyAny { row } => {
            s.seats().any(|q| q != p && !copy_targets_of(s, p, h, c, q, row as u8, depth).is_empty())
        }
        Power::MoveWithCube => c + 1 == pl.birds_in(h) && HABITATS.iter().any(|&o| o != h && pl.spaces_in(o) < ROW_LEN),
        Power::CacheFromSupply { mask, .. } => foods_in(s, mask).any(|f| pl.food[f as usize] > 0),
        _ => super::promos::promos_brown_usable(s, p, h, c, pw, depth),
    }
}

pub(super) fn americas_teal_usable(s: &GameState, p: Seat, h: Habitat, c: usize, pw: Power) -> bool {
    let pl = s.player(p);
    let me = slot_index(h, c);
    let room = room_at(pl, h, c) > 0;
    match pw {
        Power::TealHum { attract } => {
            hum::any_ok(s, p, ALL_HABS, if attract { HumMode::Attract } else { HumMode::Return }, ALL_GROUPS)
        }
        Power::ResetCacheAll { .. } => true,
        Power::TealCacheOnCost { food } => pl.birds().any(|(_, _, sl)| has_cost(CardId(sl.bird), food)),
        Power::TealLayPerBird { h: rh } => room && pl.count_in(rh) > 0,
        Power::TealGainPerEmpty { .. } => pl.empty_in(Habitat::Forest, true) > 0,
        Power::TealEggOrCardPerEmpty => pl.empty_in(Habitat::Forest, true) > 0 && (room || deck_nonempty(s)),
        Power::TealTuckAdjacent => !pl.hand.is_empty() && !adjacent(pl, h, c).is_empty(),
        Power::TealAllDraw4 | Power::TealDraw2Tuck => deck_nonempty(s),
        _ => {
            let _ = me;
            super::promos::promos_teal_usable(s, p, h, c, pw)
        }
    }
}

pub(super) fn americas_yellow_usable(s: &GameState, p: Seat, _h: Habitat, _c: usize, pw: Power) -> bool {
    let pl = s.player(p);
    match pw {
        Power::LayEachIf(cond) => room_in(pl, each_slots(pl, cond)),
        _ => super::promos::promos_yellow_usable(s, p, _h, _c, pw),
    }
}

// ---------------------------------------------------------------------------
// Starting powers
// ---------------------------------------------------------------------------

/// An activated brown power, from the action cube's row activation: Great
/// Kiskadee's family moves with the cube only then (§AM-6.6).
pub fn push_brown_cube(s: &mut GameState, p: Seat, h: Habitat, c: usize) {
    let card = s.player(p).slot(h, c).card().expect("bird");
    if power_of(card) == Power::MoveWithCube {
        push(s, PFrame::CubeMove { p, h, c: c as u8 });
    } else {
        push_brown(s, p, h, c);
    }
}

pub(super) fn push_americas_brown(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power, depth: u8) {
    let me = slot_index(h, c);
    match pw {
        Power::AttractHum { other_row } => {
            let habs = if other_row { ALL_HABS & !(1 << h as u8) } else { ALL_HABS };
            s.stack.push(hum_frame(p, habs, HumMode::Attract, ALL_GROUPS, false, 1));
        }
        Power::TuckForHum { attract } => {
            let mode = if attract { HumMode::Attract } else { HumMode::Return };
            s.stack.push(hum_frame(p, ALL_HABS, mode, ALL_GROUPS, false, 1));
            push(s, PFrame::TuckHand { p, slot: me, then: None, depth: 0 });
        }
        Power::TuckReturnRow => {
            s.stack.push(hum_frame(p, 1 << h as u8, HumMode::Return, ALL_GROUPS, false, 1));
            push(s, PFrame::TuckHand { p, slot: me, then: None, depth: 0 });
        }
        Power::ReturnIfIn { h: rh } => s.stack.push(hum_frame(p, 1 << rh as u8, HumMode::Return, ALL_GROUPS, false, 1)),
        Power::HumGroups { groups } => s.stack.push(hum_frame(p, ALL_HABS, HumMode::Any, groups, false, 1)),
        Power::AllHum { kind } => {
            let all = (1u8 << s.n()) - 1;
            push(s, PFrame::ChooseFirst { p, kind: FirstKind::Hum(kind), mask: all });
        }
        Power::DiscardForHum { food } => {
            spend(s, p, food, h);
            s.stack.push(hum_frame(p, ALL_HABS, HumMode::Any, ALL_GROUPS, false, 1));
        }
        Power::HumDownTuck2 => s.stack.push(Frame::Hum(HFrame::Down { p, slot: me })),
        Power::BatFalcon => {
            push(s, PFrame::BatCheck { p, slot: me });
            for _ in 0..2 {
                s.stack.push(Frame::DrawHum { dest: HumDest::Look { p } });
            }
        }
        Power::ResetCacheAll { mask } => {
            push(s, PFrame::CacheAllTake { p, slot: me, mask });
            s.stack.push(Frame::RollFeeder);
        }
        Power::ResetCacheAllGain { mask } => {
            push(s, PFrame::FeederGain { p, mask, slot: me, mode: GainMode::CacheShare, decline: false, pred: true });
            s.stack.push(Frame::RollFeeder);
        }
        Power::CacheSupplyPred { food } => {
            super::add_cache(s, p, h, c, food, 1);
            predator_succeeded_by(s, p);
        }
        Power::Seriema => {
            spend(s, p, Food::Seed, h);
            push(s, PFrame::SeriemaTake { p, slot: me });
            s.stack.push(Frame::RollFeeder);
        }
        Power::PotooGain => push(s, PFrame::PotooAsk { p }),
        Power::LayIfAdjacentNest { nest } => {
            let k = adjacent_nests(s.player(p), h, c, nest);
            let n = (k >= 1) as u8 + (k >= 3) as u8;
            offer_lay(s, p, me, n, false);
        }
        Power::LayOnEmpty => push(s, PFrame::LayWhere { p, cond: EggCond::NoEggs }),
        Power::CardForLayAny => push(s, PFrame::CardForLay { p, slot: NOSLOT }),
        Power::CachedForLay2 => push(s, PFrame::CachedPick { p, slot: me }),
        Power::MoveEggs => {
            let pl = s.player(p);
            match (firewood_ok(pl, me, true), firewood_ok(pl, me, false)) {
                (true, true) => push(s, PFrame::FirewoodDir { p, slot: me }),
                (into, _) => push(s, PFrame::FirewoodMove { p, slot: me, into, left: 3, min_slot: 0, n: 0 }),
            }
        }
        Power::Seedeater => {
            let pl = s.player(p);
            let nbr = [c.wrapping_sub(1), c + 1].iter().any(|&b| b < pl.birds_in(h) && room_at(pl, h, b) > 0);
            if !nbr {
                // No neighbour has room: the first [seed] buys nothing, so
                // spending it and then declining the second is dominated by
                // not using the power (DESIGN §3.1, review fix 21). Using it
                // means both [seed] for the egg here (usable: 2 [seed], room).
                spend(s, p, Food::Seed, h);
                spend(s, p, Food::Seed, h);
                lay_this(s, p, me);
                return;
            }
            spend(s, p, Food::Seed, h);
            push(s, PFrame::PayForEgg { p, slot: me });
            let pl = s.player(p);
            let slots = [c.wrapping_sub(1), c + 1]
                .iter()
                .filter(|&&b| b < pl.birds_in(h))
                .fold(0u16, |m, &b| m | 1 << slot_index(h, b));
            lay_each(s, p, slots, false);
        }
        Power::DeckSort { mask, tuck_match } => {
            s.stack.push(Frame::DrawDeck { dest: DrawDest::CostSort { p, slot: me, mask, tuck_match } })
        }
        Power::CardsForCards { max } => {
            let cap = (max as u32).min(s.deck.len() + s.discard.len() + s.tray_cards().count() as u32) as u8;
            push(s, PFrame::CardsForCards { p, left: cap, min_id: 0, n: 0 });
        }
        Power::EggDraw => push(s, PFrame::EggDraw { p, stage: 0 }),
        Power::TrayLargest => push(s, PFrame::TrayLargest { p }),
        Power::Jacana => {
            push(s, PFrame::JacanaTake { p });
            for k in (0..3).rev() {
                if s.tray[k] == NO_BIRD {
                    s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k as u8) });
                }
            }
        }
        Power::NeighborCards { .. } => s.stack.push(draw_cards(p, 1)),
        Power::Limpkin => push(s, PFrame::LimpkinPick { p, slot: me }),
        Power::TuckSmallCache { below } => push(s, PFrame::TuckSmall { p, slot: me, below }),
        Power::Grackle => push(s, PFrame::GrackleStart { p, slot: me }),
        Power::IbisTuckDraw => {
            push(s, PFrame::TuckHand { p, slot: me, then: Some(TuckBenefit::Draw), depth: 0 });
            if deck_nonempty(s) {
                push(s, PFrame::IbisPrep { p, slot: me });
            }
        }
        Power::Screamer => push(s, PFrame::ScreamerPick { p, slot: me }),
        Power::FoodDraw2Tuck { food } => {
            spend(s, p, food, h);
            s.drawn_owner = p;
            push(s, PFrame::DrawnTuckSome { p, slot: me, min_id: 0 });
            s.stack.push(Frame::DrawCards { p, left: 2, min_id: 0, eot: false, stop: false, to: DrawTo::Drawn });
        }
        Power::Curassow => push(s, PFrame::FoodPick { p, oilbird: false }),
        Power::Oilbird => push(s, PFrame::FoodPick { p, oilbird: true }),
        Power::GainNotInFeeder => {
            let mask = CORE_FOODS_MASK & !feeder_shows(s);
            push(s, PFrame::GainChoice { p, left: 1, mask, min: 0 });
        }
        Power::GainOthersHave => {
            let mask = others_supply(s, p) & s.cfg.food_mask();
            push(s, PFrame::GainChoice { p, left: 1, mask, min: 0 });
        }
        Power::GiveForTwo { food } => push(s, PFrame::GiveForTwo { p, food }),
        Power::AllEggForCoreFood { h: eh } => {
            // "1 [wild] (but not nectar)": the five core foods.
            let order: SmallVec<[Frame; 5]> = s
                .seats_from(p)
                .map(|q| Frame::Power(PFrame::EggForWildOpt { p: q, h: eh, mask: CORE_FOODS_MASK }))
                .collect();
            push_in_order(s, &order);
        }
        Power::CopyAny { row } => push(s, PFrame::CopySeat { p, h, c: c as u8, row: row as u8, depth }),
        // Repeated or copied: the cube is not on it, so nothing happens
        // (B:Great Kiskadee 20260713b); the cube's own activation goes
        // through `push_brown_cube`.
        Power::MoveWithCube => {}
        Power::CacheFromSupply { mask, max } => push(s, PFrame::CacheFromSupply { p, slot: me, mask, left: max, min: 0 }),
        pw => super::promos::push_promos_brown(s, p, h, c, pw, depth),
    }
}

pub(super) fn push_americas_white(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power, copied: bool) {
    match pw {
        // Gives every player something: offered (Q11, as [DECISION] A23).
        Power::AllHum { .. } | Power::Warbler | Power::BonusDraft if copied => americas_white_yes(s, p, h, c, pw),
        Power::AllHum { .. } | Power::Warbler | Power::BonusDraft => push(s, PFrame::OfferWhite { p, h, c: c as u8 }),
        Power::BonusPerHum => {
            let k = s.player(p).hums();
            bonus_draw_keep1(s, p, k);
        }
        Power::BonusPerNest { nest } => {
            let k = s.player(p).birds().filter(|(_, _, sl)| bird(CardId(sl.bird)).nest.matches(nest)).count();
            bonus_draw_keep1(s, p, k);
        }
        Power::ActivateRowAny => push(s, PFrame::RowPick { p, h, done: 0 }),
        Power::PlayInColumn => {
            let col = s.player(p).space_of(h, c) as u8;
            s.stack.push(Frame::PlayPick { p, src: PlaySrc::Column(col) });
        }
        Power::Hornero => {
            let pl = s.player_mut(p);
            for r in HABITATS {
                let col = pl.spaces_in(r);
                if col < ROW_LEN {
                    // A second placeholder joins the first ([DECISION] M15).
                    let n = pl.hornero_at(r).map(|(_, k)| k).unwrap_or(0) + 1;
                    pl.hornero[r as usize] = col as u8 | n.min(31) << 3;
                }
            }
        }
        pw => super::promos::push_promos_white(s, p, h, c, pw, copied),
    }
}

fn bonus_draw_keep1(s: &mut GameState, p: Seat, k: usize) {
    if k == 0 {
        return;
    }
    push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
    for _ in 0..k {
        s.stack.push(Frame::DrawBonus { p, to_limbo: true });
    }
}

/// An offered Americas WHEN PLAYED power, accepted.
pub(super) fn americas_white_yes(s: &mut GameState, p: Seat, _h: Habitat, _c: usize, pw: Power) {
    match pw {
        Power::AllHum { kind } => {
            let all = (1u8 << s.n()) - 1;
            push(s, PFrame::ChooseFirst { p, kind: FirstKind::Hum(kind), mask: all });
        }
        Power::Warbler => {
            s.gift_owner = p;
            push(s, PFrame::WarblerCollect { p });
            warbler_next(s, p, p);
        }
        Power::BonusDraft => {
            push(s, PFrame::BonusDraft { owner: p, k: 0 });
            for _ in 0..s.n() + 1 {
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
            }
        }
        pw => super::promos::promos_white_yes(s, p, _h, _c, pw),
    }
}

/// Yellow Warbler: the next other player after `after` draws 2 (§AM-6.3).
fn warbler_next(s: &mut GameState, owner: Seat, after: Seat) {
    let q = after.next(s.n());
    if q == owner {
        return;
    }
    s.drawn_owner = q;
    push(s, PFrame::WarblerKeep { q, owner });
    for _ in 0..2 {
        s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(q) });
    }
}

/// Sunbittern: the next player after `after` draws 4, keeps 1 (§AM-6.3).
fn sunbittern_next(s: &mut GameState, owner: Seat, after: Seat) {
    let q = after.next(s.n());
    if q == owner {
        return;
    }
    s.drawn_owner = q;
    push(s, PFrame::DrawnKeepN { p: q, owner, slot: NOSLOT, left: 1, min_id: 0 });
    for _ in 0..4 {
        s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(q) });
    }
}

pub(super) fn push_americas_teal(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power) {
    let me = slot_index(h, c);
    match pw {
        Power::TealHum { attract } => {
            let mode = if attract { HumMode::Attract } else { HumMode::Return };
            // Choosing the power is its "yes"; the second action may be declined.
            s.stack.push(hum_frame(p, ALL_HABS, mode, ALL_GROUPS, false, 2));
        }
        Power::ResetCacheAll { mask } => {
            push(s, PFrame::CacheAllTake { p, slot: me, mask });
            s.stack.push(Frame::RollFeeder);
        }
        Power::TealCacheOnCost { food } => {
            // Self-only: cached food is 1 point anywhere; birds that may move
            // away are used last ([DECISION] M13, as A10).
            let pl = s.player(p);
            let mut cands: SmallVec<[(Habitat, usize); 15]> =
                pl.birds().filter(|(_, _, sl)| has_cost(CardId(sl.bird), food)).map(|(bh, bc, _)| (bh, bc)).collect();
            cands.sort_by_key(|&(bh, bc)| !super::asia::keeps_cache(pl.slot(bh, bc)));
            for &(bh, bc) in cands.iter().take(3) {
                super::add_cache(s, p, bh, bc, food, 1);
            }
        }
        Power::TealLayPerBird { h: rh } => {
            let n = s.player(p).count_in(rh) as u8;
            offer_lay(s, p, me, n, false);
        }
        Power::TealGainPerEmpty { food } => {
            let n = s.player(p).empty_in(Habitat::Forest, true) as u8;
            gain(s, p, food, n);
            push(s, PFrame::CacheSome { p, slot: me, food, left: n });
        }
        Power::TealEggOrCardPerEmpty => {
            let n = s.player(p).empty_in(Habitat::Forest, true) as u8;
            push(s, PFrame::EggOrCard { p, slot: me, left: n });
        }
        Power::TealTuckAdjacent => push(s, PFrame::AdjTuck { p, slot: me, min_slot: 0, min_id: 0, n: 0 }),
        Power::TealAllDraw4 => {
            s.drawn_owner = p;
            push(s, PFrame::DrawnKeepN { p, owner: p, slot: me, left: 1, min_id: 0 });
            for _ in 0..4 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
        }
        Power::TealDraw2Tuck => {
            s.drawn_owner = p;
            push(s, PFrame::DrawnTuckSome { p, slot: me, min_id: 0 });
            for _ in 0..2 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
        }
        pw => super::promos::push_promos_teal(s, p, h, c, pw),
    }
}

pub(super) fn push_americas_yellow(s: &mut GameState, p: Seat, _h: Habitat, _c: usize, pw: Power) {
    match pw {
        Power::LayEachIf(cond) => {
            let slots = each_slots(s.player(p), cond);
            lay_each(s, p, slots, false);
        }
        pw => super::promos::push_promos_yellow(s, p, _h, _c, pw),
    }
}

// ---------------------------------------------------------------------------
// Pink powers (§AM-6.10)
// ---------------------------------------------------------------------------

pub(super) fn americas_pink_matches(s: &GameState, q: Seat, slot: u8, pw: Power, t: PinkTrigger) -> Option<bool> {
    let (h, c) = slot_of(slot);
    let pl = s.player(q);
    match (pw, t) {
        (Power::PinkTuckEotDraw, PinkTrigger::TuckOnTurn) => deck_nonempty(s).then_some(true),
        (Power::PinkResetGain { food }, PinkTrigger::Reset(m)) => (m >> food as u8 & 1 == 1).then_some(true),
        // A choice of food when both show; it caches (predator): offered.
        (Power::PinkResetCache { mask }, PinkTrigger::Reset(m)) => (m & mask != 0).then_some(false),
        (Power::PinkResetLay, PinkTrigger::Reset(_)) => (room_at(pl, h, c) > 0).then_some(!egg_can_hurt(s, q)),
        (Power::PinkLayTuck, PinkTrigger::LayAction) => (!pl.hand.is_empty()).then_some(false),
        (Power::PinkNoBrownEot, PinkTrigger::PlayNoBrown) => Some(true),
        (Power::PinkDrawBoth, PinkTrigger::DrawAction) => deck_nonempty(s).then_some(false),
        (Power::PinkLayAllGain { .. }, PinkTrigger::LayAction) => Some(false),
        (Power::PinkLayRow, PinkTrigger::LayAction) => {
            (0..pl.birds_in(h)).any(|b| b != c && room_at(pl, h, b) > 0).then_some(false)
        }
        (pw, t) => super::promos::promos_pink_matches(s, q, slot, pw, t),
    }
}

/// Resolve an Americas pink power (already marked used). `shown`: the foods
/// a reset showed, for an offered reset pink.
pub(super) fn start_americas_pink(s: &mut GameState, q: Seat, slot: u8, pw: Power, shown: Option<u8>) {
    match pw {
        // Resolved at the end of the active player's turn.
        Power::PinkTuckEotDraw | Power::PinkNoBrownEot => s.player_mut(q).eot_pink |= 1 << slot,
        Power::PinkResetGain { food } => gain(s, q, food, 1),
        Power::PinkResetCache { mask } => {
            // [rodent] when it shows: only Pellet Dissector reads the type,
            // and it counts [rodent] ([DECISION] M14).
            let m = shown.unwrap_or(mask) & mask;
            let f = if m >> Food::Rodent as u8 & 1 == 1 { Food::Rodent } else { Food::from_index(m.trailing_zeros() as usize) };
            let (h, c) = slot_of(slot);
            super::add_cache(s, q, h, c, f, 1);
        }
        Power::PinkResetLay => lay_this(s, q, slot),
        Power::PinkLayTuck => push(s, PFrame::TuckHand { p: q, slot, then: None, depth: 0 }),
        Power::PinkDrawBoth => {
            let a = s.active;
            push_in_order(s, &[Frame::DrawDeck { dest: DrawDest::Hand(q) }, Frame::DrawDeck { dest: DrawDest::Hand(a) }]);
        }
        Power::PinkLayAllGain { food } => {
            for x in s.seats_from(q).collect::<SmallVec<[Seat; 5]>>() {
                gain(s, x, food, 1);
            }
            gain(s, q, food, 1);
        }
        Power::PinkLayRow => push(s, PFrame::LayWhere { p: q, cond: EggCond::RowOther(slot) }),
        pw => super::promos::start_promos_pink(s, q, slot, pw),
    }
}

// ---------------------------------------------------------------------------
// Decisions
// ---------------------------------------------------------------------------

pub(super) fn americas_legal(s: &GameState, pf: &PFrame, out: &mut SmallVec<[Step; 32]>) {
    match *pf {
        PFrame::CubeMove { p, h, .. } => {
            for o in HABITATS {
                if o != h && s.player(p).spaces_in(o) < ROW_LEN {
                    out.push(Step::Habitat(o));
                }
            }
        }
        PFrame::RowPick { p, h, done } => {
            let pl = s.player(p);
            for t in 0..pl.birds_in(h) {
                let card = CardId(pl.slot(h, t).bird);
                if done >> slot_index(h, t) & 1 == 0
                    && bird(card).color == PowerColor::Brown
                    && !cube_only(power_of(card))
                    && brown_usable(s, p, h, t)
                {
                    out.push(Step::Slot(h, t as u8));
                }
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::CopySeat { p, h, c, row, depth } => {
            for q in s.seats() {
                if q != p && !copy_targets_of(s, p, h, c as usize, q, row, depth).is_empty() {
                    out.push(Step::Seat(q));
                }
            }
        }
        PFrame::CopyAt { p, h, c, q, row, depth } => {
            for (r, t) in copy_targets_of(s, p, h, c as usize, q, row, depth) {
                out.push(Step::Slot(r, t));
            }
        }
        PFrame::PotooAsk { .. } | PFrame::IbisPrep { .. } => {
            out.push(Step::Yes);
            out.push(Step::No);
        }
        PFrame::LimpkinPick { p, .. } => {
            for cd in s.tray_cards().chain(s.player(p).hand.iter()) {
                if has_cost(cd, Food::Invertebrate) {
                    out.push(Step::Card(cd));
                }
            }
        }
        PFrame::TuckSmall { p, below, .. } => {
            for cd in s.player(p).hand.iter() {
                if small(cd.0, below) {
                    out.push(Step::Card(cd));
                }
            }
        }
        PFrame::GrackleStart { p, .. } => {
            if deck_nonempty(s) {
                out.push(Step::Deck);
            }
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
        }
        PFrame::ScreamerPick { p, slot } => {
            for cd in s.player(p).hand.iter() {
                out.push(Step::Card(cd));
            }
            let (h, c) = slot_of(slot);
            if s.player(p).slot(h, c).tucked > 0 && any_card_to_draw(s) {
                out.push(Step::Yes);
            }
        }
        PFrame::CachedPick { p, .. } => {
            for (h, c, sl) in s.player(p).birds() {
                if sl.cached_total() > 0 {
                    out.push(Step::Slot(h, c as u8));
                }
            }
        }
        PFrame::CachedFood { p, from, .. } => {
            let (h, c) = slot_of(from);
            for f in 0..N_FOOD {
                if s.player(p).slot(h, c).cached[f] > 0 {
                    out.push(Step::Food(Food::from_index(f)));
                }
            }
        }
        PFrame::FirewoodDir { p, slot } => {
            let pl = s.player(p);
            if firewood_ok(pl, slot, true) {
                out.push(Step::Yes);
            }
            if firewood_ok(pl, slot, false) {
                out.push(Step::No);
            }
        }
        PFrame::FirewoodMove { p, slot, into, left, min_slot, n } => {
            let pl = s.player(p);
            let (h, c) = slot_of(slot);
            if left > 0 {
                let ok_here = if into { room_at(pl, h, c) > 0 } else { pl.slot(h, c).eggs > 0 };
                if ok_here {
                    for (bh, bc, sl) in pl.birds() {
                        let i = slot_index(bh, bc);
                        if i == slot || i < min_slot {
                            continue;
                        }
                        if (into && sl.eggs > 0) || (!into && room_at(pl, bh, bc) > 0) {
                            out.push(Step::Slot(bh, bc as u8));
                        }
                    }
                }
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::PayForEgg { p, slot } => {
            let (h, c) = slot_of(slot);
            if avail(s, p, Food::Seed) > 0 && room_at(s.player(p), h, c) > 0 {
                out.push(Step::Yes);
                out.push(Step::No);
            }
        }
        PFrame::EggDraw { p, stage } => {
            if any_card_to_draw(s) {
                for (h, c, sl) in s.player(p).birds() {
                    if sl.eggs > 0 {
                        out.push(Step::Slot(h, c as u8));
                    }
                }
            }
            if stage == 1 && !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::CardsForCards { p, left, min_id, n } => {
            if left > 0 {
                for cd in s.player(p).hand.iter().filter(|cd| cd.0 >= min_id) {
                    out.push(Step::Card(cd));
                }
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::TrayLargest { .. } => {
            for cd in largest_tray(s) {
                out.push(Step::Card(cd));
            }
        }
        PFrame::JacanaTake { p } => {
            if !s.player(p).hand.is_empty() {
                for cd in s.tray_cards() {
                    out.push(Step::Card(cd));
                }
                out.push(Step::Stop);
            }
        }
        PFrame::JacanaGive { p, took, .. } => {
            for cd in s.player(p).hand.iter().filter(|cd| cd.0 != took) {
                out.push(Step::Card(cd));
            }
        }
        PFrame::FoodPick { p, .. } => {
            for &f in s.cfg.foods() {
                out.push(Step::Food(f));
            }
            // Other players gain too; with [nectar] chosen that opens
            // their opponents' Spangled Drongo: declinable then (Q11, as O28;
            // [DECISION] M42).
            if s.cfg.foods().contains(&Food::Nectar) && super::other_drongo(s, p) {
                out.push(Step::Stop);
            }
        }
        PFrame::GiveForTwo { p, food } => {
            if s.player(p).food[food as usize] > 0 {
                for q in s.seats().filter(|&q| q != p) {
                    out.push(Step::Seat(q));
                }
            }
        }
        PFrame::DrawnTuckSome { min_id, .. } => {
            for cd in s.drawn.iter().filter(|cd| cd.0 >= min_id) {
                out.push(Step::Card(cd));
            }
            out.push(Step::Stop);
        }
        PFrame::DrawnKeepN { left, min_id, .. } => {
            let cands: SmallVec<[u16; 16]> = s.drawn.iter().map(|c| c.0).filter(|&c| c >= min_id).collect();
            let need = (left as usize).min(cands.len()).saturating_sub(1);
            for &c in &cands {
                if cands.iter().filter(|&&d| d > c).count() >= need {
                    out.push(Step::Card(CardId(c)));
                }
            }
        }
        PFrame::DrawnTuckOpt { .. } => {
            for cd in s.drawn.iter() {
                out.push(Step::Card(cd));
            }
            out.push(Step::Stop);
        }
        PFrame::WarblerKeep { .. } => {
            for cd in s.drawn.iter() {
                out.push(Step::Card(cd));
            }
        }
        PFrame::WarblerFinal { left, min_id, .. } => {
            let pool = s.drawn.union(&s.gift);
            let cands: SmallVec<[u16; 16]> = pool.iter().map(|c| c.0).filter(|&c| c >= min_id).collect();
            let need = (left as usize).min(cands.len()).saturating_sub(1);
            for &c in &cands {
                if cands.iter().filter(|&&d| d > c).count() >= need {
                    out.push(Step::Card(CardId(c)));
                }
            }
        }
        PFrame::BonusDraft { .. } => {
            for b in s.bonus_limbo.iter() {
                out.push(Step::Bonus(b));
            }
        }
        PFrame::EggOrCard { p, slot, left } => {
            if left > 0 {
                let (h, c) = slot_of(slot);
                let egg = room_at(s.player(p), h, c) > 0;
                if egg {
                    out.push(Step::Yes);
                }
                if deck_nonempty(s) {
                    out.push(Step::No);
                }
                // Stopping early (G20200404, [DECISION] M20 revised): cards
                // shrink the shared deck (Q11) and an egg can hurt (E17).
                // With a harmless egg available, stopping is dominated by it.
                if !out.is_empty() && (!egg || super::egg_can_hurt(s, p)) {
                    out.push(Step::Stop);
                }
            }
        }
        PFrame::AdjTuck { p, slot, min_slot, min_id, n } => {
            let pl = s.player(p);
            if pl.hand.iter().any(|cd| cd.0 >= min_id) {
                let (h, c) = slot_of(slot);
                let mut adj: SmallVec<[u8; 6]> = adjacent(pl, h, c).iter().map(|&(bh, bc)| slot_index(bh, bc)).collect();
                adj.sort();
                for i in adj.into_iter().filter(|&i| i >= min_slot) {
                    let (bh, bc) = slot_of(i);
                    out.push(Step::Slot(bh, bc as u8));
                }
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::Promo(x) => super::promos::promos_legal(s, &x, out),
        _ => unreachable!("americas_legal on {pf:?}"),
    }
}

fn discard_hand_card(s: &mut GameState, p: Seat, cd: CardId) {
    let pl = s.player_mut(p);
    pl.hand.remove(cd);
    pl.hand_public.remove(cd);
    s.discard_push(cd);
}

fn tray_take(s: &mut GameState, cd: CardId) -> usize {
    let k = s.tray.iter().position(|&b| b == cd.0).expect("tray card");
    s.tray[k] = NO_BIRD;
    k
}

pub(super) fn americas_apply(s: &mut GameState, pf: PFrame, step: Step) {
    match (pf, step) {
        (PFrame::CubeMove { p, h, c }, Step::Habitat(o)) => {
            let from = slot_index(h, c as usize);
            let pl = s.player_mut(p);
            let moved = *pl.slot(h, c as usize);
            *pl.slot_mut(h, c as usize) = MatSlot::EMPTY;
            pl.row_len[h as usize] -= 1;
            let col = pl.birds_in(o);
            *pl.slot_mut(o, col) = moved;
            pl.row_len[o as usize] += 1;
            hornero_moved_onto(pl, o, col);
            let dest = slot_index(o, col);
            if pl.pink_spent >> from & 1 == 1 {
                pl.pink_spent &= !(1 << from);
                pl.pink_spent |= 1 << dest;
            }
            // The cube moves too: it now records the new row's action
            // (B:Lineated Woodpecker 20260510).
            pl.cubes_on[1 + h as usize] -= 1;
            pl.cubes_on[1 + o as usize] += 1;
            if s.laid_turn >> from & 1 == 1 {
                s.laid_turn = s.laid_turn & !(1 << from) | 1 << dest;
            }
            // Continue with the new row's brown powers left of the bird; the
            // old row's are not activated (B:Lineated Woodpecker 20260307).
            for f in s.stack.iter_mut_from_top() {
                if let Frame::ActivateRow { p: q, h: x, col: k } = f {
                    if *q == p {
                        *x = o;
                        *k = col as i8 - 1;
                        break;
                    }
                }
            }
            hum::retarget_row_action(s, p, o);
        }
        (PFrame::RowPick { p, h, done }, Step::Slot(_, t)) => {
            push(s, PFrame::RowPick { p, h, done: done | 1 << slot_index(h, t as usize) });
            push_brown(s, p, h, t as usize);
        }
        (PFrame::RowPick { .. }, Step::Stop) => {}
        (PFrame::CopySeat { p, h, c, row, depth }, Step::Seat(q)) => push(s, PFrame::CopyAt { p, h, c, q, row, depth }),
        (PFrame::CopyAt { p, h, c, q, depth, .. }, Step::Slot(r, t)) => {
            let pw = power_of(CardId(s.player(q).slot(r, t as usize).bird));
            push_brown_power(s, p, h, c as usize, pw, depth + 1);
        }
        (PFrame::PotooAsk { p }, Step::Yes) => {
            push(s, fg(p, INV_BIT, false));
            s.stack.push(Frame::RollFeeder);
        }
        (PFrame::PotooAsk { p }, Step::No) => push(s, fg(p, INV_BIT, false)),
        (PFrame::LimpkinPick { p, slot }, Step::Card(cd)) => {
            if s.tray.contains(&cd.0) {
                tray_take(s, cd);
                s.discard_push(cd);
            } else {
                discard_hand_card(s, p, cd);
            }
            let (h, c) = slot_of(slot);
            super::add_cache(s, p, h, c, Food::Invertebrate, 1);
            predator_succeeded_by(s, p);
        }
        (PFrame::TuckSmall { p, slot, .. }, Step::Card(cd)) => {
            // Shown to prove its wingspan ([DECISION] M17), then tucked; the
            // [rodent] is cached ([DECISION] M14: never worse than [invertebrate]).
            let pl = s.player_mut(p);
            pl.hand.remove(cd);
            pl.hand_public.remove(cd);
            let (h, c) = slot_of(slot);
            let sl = pl.slot_mut(h, c);
            sl.tucked += 1;
            sl.cached[Food::Rodent as usize] += 1;
            note_cache(s, p);
            s.tucked.insert(cd);
            s.tucked_public.insert(cd);
            tucked_by(s, p);
            predator_succeeded_by(s, p);
        }
        (PFrame::GrackleStart { p, slot }, Step::Deck) => s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot } }),
        (PFrame::GrackleStart { p, slot }, Step::Card(cd)) => {
            push(s, PFrame::TuckUpTo { p, slot, left: 2, min_id: cd.0 + 1, n: 1, need: 1, then: None });
            tuck_from_hand(s, p, slot, cd);
        }
        (PFrame::IbisPrep { .. }, Step::Yes) => {
            for k in 0..3 {
                if s.tray[k] != NO_BIRD {
                    s.discard_push(CardId(s.tray[k]));
                    s.tray[k] = NO_BIRD;
                }
            }
            for k in (0..3).rev() {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k) });
            }
        }
        (PFrame::IbisPrep { .. }, Step::No) => {}
        (PFrame::ScreamerPick { p, slot }, Step::Card(cd)) => tuck_from_hand(s, p, slot, cd),
        (PFrame::ScreamerPick { p, slot }, Step::Yes) => {
            // The engine does not know which card is behind which bird: the
            // discarded tucked card leaves play ([DECISION] M16, as O21).
            let (h, c) = slot_of(slot);
            s.player_mut(p).slot_mut(h, c).tucked -= 1;
            s.tucked_lost += 1;
            s.stack.push(draw_cards(p, 3));
        }
        (PFrame::CachedPick { p, slot }, Step::Slot(h, c)) => {
            let from = slot_index(h, c as usize);
            let foods: SmallVec<[usize; 6]> = (0..N_FOOD).filter(|&f| s.player(p).slot(h, c as usize).cached[f] > 0).collect();
            if foods.len() == 1 {
                s.player_mut(p).slot_mut(h, c as usize).cached[foods[0]] -= 1;
                offer_lay(s, p, slot, 2, false);
            } else {
                push(s, PFrame::CachedFood { p, slot, from });
            }
        }
        (PFrame::CachedFood { p, slot, from }, Step::Food(f)) => {
            let (h, c) = slot_of(from);
            s.player_mut(p).slot_mut(h, c).cached[f as usize] -= 1;
            offer_lay(s, p, slot, 2, false);
        }
        (PFrame::FirewoodDir { p, slot }, Step::Yes) => {
            push(s, PFrame::FirewoodMove { p, slot, into: true, left: 3, min_slot: 0, n: 0 })
        }
        (PFrame::FirewoodDir { p, slot }, Step::No) => {
            push(s, PFrame::FirewoodMove { p, slot, into: false, left: 3, min_slot: 0, n: 0 })
        }
        (PFrame::FirewoodMove { p, slot, into, left, n, .. }, Step::Slot(bh, bc)) => {
            // Moved, not laid (no "laid an egg" effects).
            let (h, c) = slot_of(slot);
            let pl = s.player_mut(p);
            if into {
                pl.slot_mut(bh, bc as usize).eggs -= 1;
                pl.slot_mut(h, c).eggs += 1;
            } else {
                pl.slot_mut(h, c).eggs -= 1;
                pl.slot_mut(bh, bc as usize).eggs += 1;
            }
            if left > 1 {
                push(s, PFrame::FirewoodMove { p, slot, into, left: left - 1, min_slot: slot_index(bh, bc as usize), n: n + 1 });
            }
        }
        (PFrame::FirewoodMove { .. }, Step::Stop) => {}
        (PFrame::PayForEgg { p, slot }, Step::Yes) => {
            let (h, _) = slot_of(slot);
            spend(s, p, Food::Seed, h);
            lay_this(s, p, slot);
        }
        (PFrame::PayForEgg { .. }, Step::No) => {}
        (PFrame::EggDraw { p, stage }, Step::Slot(h, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs -= 1;
            if stage == 0 {
                push(s, PFrame::EggDraw { p, stage: 1 });
                s.stack.push(draw_cards(p, 1));
            } else {
                s.stack.push(draw_cards(p, 2));
            }
        }
        (PFrame::EggDraw { .. }, Step::Stop) => {}
        (PFrame::CardsForCards { p, left, n, .. }, Step::Card(cd)) => {
            discard_hand_card(s, p, cd);
            if left > 1 {
                push(s, PFrame::CardsForCards { p, left: left - 1, min_id: cd.0 + 1, n: n + 1 });
            } else {
                s.stack.push(draw_cards(p, n + 1));
            }
        }
        (PFrame::CardsForCards { p, n, .. }, Step::Stop) => s.stack.push(draw_cards(p, n)),
        (PFrame::TrayLargest { p }, Step::Card(cd)) => {
            tray_take(s, cd);
            let pl = s.player_mut(p);
            pl.hand.insert(cd);
            pl.hand_public.insert(cd);
        }
        (PFrame::JacanaTake { p }, Step::Card(cd)) => {
            let k = tray_take(s, cd);
            let pl = s.player_mut(p);
            pl.hand.insert(cd);
            pl.hand_public.insert(cd);
            push(s, PFrame::JacanaGive { p, k: k as u8, took: cd.0 });
        }
        (PFrame::JacanaTake { .. }, Step::Stop) => {}
        (PFrame::JacanaGive { p, k, .. }, Step::Card(cd)) => {
            // Put face up into the tray.
            let pl = s.player_mut(p);
            pl.hand.remove(cd);
            pl.hand_public.remove(cd);
            s.tray[k as usize] = cd.0;
        }
        (PFrame::FoodPick { p, oilbird }, Step::Food(f)) => {
            if oilbird {
                // Every player without it, you included, may gain 1.
                for q in s.seats_from(p).collect::<SmallVec<[Seat; 5]>>() {
                    if s.player(q).food[f as usize] == 0 {
                        gain(s, q, f, 1);
                    }
                }
            } else {
                gain(s, p, f, 1);
                let mine = s.player(p).food[f as usize];
                for q in s.seats_from(p).skip(1).collect::<SmallVec<[Seat; 5]>>() {
                    if s.player(q).food[f as usize] < mine {
                        gain(s, q, f, 1);
                    }
                }
            }
        }
        (PFrame::FoodPick { .. }, Step::Stop) => {}
        (PFrame::GiveForTwo { p, food }, Step::Seat(q)) => {
            s.player_mut(p).food[food as usize] -= 1;
            gain(s, q, food, 1);
            gain(s, p, food, 2);
        }
        (PFrame::DrawnTuckSome { p, slot, .. }, Step::Card(cd)) => {
            super::asia::drawn_tuck(s, p, slot, cd);
            push(s, PFrame::DrawnTuckSome { p, slot, min_id: cd.0 + 1 });
        }
        (PFrame::DrawnTuckSome { p, .. }, Step::Stop) => {
            for cd in s.drawn.iter().collect::<SmallVec<[CardId; 4]>>() {
                super::asia::drawn_to_hand(s, p, p, cd);
            }
        }
        (PFrame::DrawnKeepN { p, owner, slot, left, .. }, Step::Card(cd)) => {
            super::asia::drawn_to_hand(s, p, p, cd);
            if left > 1 && !s.drawn.is_empty() {
                push(s, PFrame::DrawnKeepN { p, owner, slot, left: left - 1, min_id: cd.0 + 1 });
            } else {
                drawn_keep_done(s, p, owner, slot);
            }
        }
        (PFrame::DrawnTuckOpt { p, slot }, Step::Card(cd)) => {
            super::asia::drawn_tuck(s, p, slot, cd);
            super::asia::discard_drawn(s);
            sunbittern_next(s, p, p);
        }
        (PFrame::DrawnTuckOpt { p, .. }, Step::Stop) => {
            super::asia::discard_drawn(s);
            sunbittern_next(s, p, p);
        }
        (PFrame::WarblerKeep { q, owner }, Step::Card(cd)) => {
            super::asia::drawn_to_hand(s, q, q, cd);
            // The other card goes to the owner; the giver knows it.
            for g in s.drawn.iter().collect::<SmallVec<[CardId; 4]>>() {
                let public = s.held_public.contains(g);
                s.drawn.remove(g);
                s.held_public.remove(g);
                s.gift.insert(g);
                if !public {
                    s.know_only(g, 1 << q.0); // the giver's choice (W2)
                }
            }
            warbler_next(s, owner, q);
        }
        (PFrame::WarblerFinal { p, left, .. }, Step::Card(cd)) => {
            if s.gift.contains(cd) {
                s.gift.remove(cd);
                s.player_mut(p).hand.insert(cd);
            } else {
                super::asia::drawn_to_hand(s, p, p, cd);
            }
            if left > 1 && !(s.drawn.is_empty() && s.gift.is_empty()) {
                push(s, PFrame::WarblerFinal { p, left: left - 1, min_id: cd.0 + 1 });
            } else {
                warbler_done(s);
            }
        }
        (PFrame::BonusDraft { owner, k }, Step::Bonus(b)) => {
            let picker = Seat((owner.0 + k) % s.n());
            s.bonus_limbo.remove(b);
            s.player_mut(picker).bonus.insert(b);
            s.bonus_public.insert(b); // revealed ([DECISION] M18)
            for q in 0..MAX_PLAYERS {
                s.players[q].bonus_seen.remove(b);
            }
            bonus_draft_next(s, owner, k);
        }
        (PFrame::EggOrCard { .. }, Step::Stop) => {}
        (PFrame::EggOrCard { p, slot, left }, st) => {
            if left > 1 {
                push(s, PFrame::EggOrCard { p, slot, left: left - 1 });
            }
            match st {
                Step::Yes => lay_this(s, p, slot),
                _ => s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(p) }),
            }
        }
        (PFrame::AdjTuck { p, slot, min_id, n, .. }, Step::Slot(bh, bc)) => {
            let i = slot_index(bh, bc as usize);
            push(s, PFrame::AdjTuck { p, slot, min_slot: i + 1, min_id, n: n + 1 });
            push(s, PFrame::TuckCardTo { p, slot: i, min_id });
        }
        (PFrame::AdjTuck { p, n, .. }, Step::Stop) => {
            for _ in 0..n {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(p) });
            }
        }
        (PFrame::Promo(x), st) => super::promos::promos_apply(s, x, st),
        (pf, st) => panic!("step {st:?} does not apply to {pf:?}"),
    }
}

const INV_BIT: u8 = 1 << Food::Invertebrate as u8;

/// After the keeps of a Sunbittern player: the owner may tuck 1 of the
/// rest; the rest are discarded; then the next player draws.
fn drawn_keep_done(s: &mut GameState, p: Seat, owner: Seat, slot: u8) {
    if p == owner && slot != NOSLOT && !s.drawn.is_empty() {
        push(s, PFrame::DrawnTuckOpt { p, slot });
        return;
    }
    super::asia::discard_drawn(s);
    sunbittern_next(s, owner, p);
}

/// Yellow Warbler's last keep is done: the other cards are discarded (public).
fn warbler_done(s: &mut GameState) {
    super::asia::discard_drawn(s);
    let rest = s.gift;
    s.gift = CardSet::EMPTY;
    s.discard_all(rest);
}

/// After pick k of the bonus draft: the next player picks; the owner keeps
/// the last card (k == n); with fewer cards drawn, the later players get none.
fn bonus_draft_next(s: &mut GameState, owner: Seat, k: u8) {
    if s.bonus_limbo.is_empty() {
        return;
    }
    if k + 1 < s.n() {
        push(s, PFrame::BonusDraft { owner, k: k + 1 });
    } else {
        // The owner keeps the last card.
        let rest = s.bonus_limbo;
        for b in rest.iter() {
            s.player_mut(owner).bonus.insert(b);
            s.bonus_public.insert(b);
            for q in 0..MAX_PLAYERS {
                s.players[q].bonus_seen.remove(b);
            }
        }
        s.bonus_limbo = Default::default();
    }
}

/// Automatic Americas frames. None if `pf` is not handled here.
pub(super) fn americas_settle(s: &mut GameState, pf: PFrame) -> Option<bool> {
    Some(match pf {
        PFrame::CacheAllTake { p, slot, mask } => {
            s.stack.pop();
            let (h, c) = slot_of(slot);
            let mut k = 0u8;
            for face in FACES {
                let n = s.feeder[face as usize];
                if n == 0 {
                    continue;
                }
                let found = foods_in(s, mask).find(|&f| face.gives(f));
                if let Some(f) = found {
                    s.feeder[face as usize] = 0;
                    super::add_cache(s, p, h, c, f, n);
                    k += n;
                }
            }
            if k > 0 {
                predator_succeeded_by(s, p);
            }
            if s.feeder_count() == 0 {
                s.stack.push(Frame::RollFeeder);
            }
            true
        }
        PFrame::SeriemaTake { p, slot } => {
            s.stack.pop();
            let (h, c) = slot_of(slot);
            let (mut seeds, mut rodents) = (0u8, 0u8);
            for face in FACES {
                let n = s.feeder[face as usize];
                if n == 0 {
                    continue;
                }
                if face.gives(Food::Seed) {
                    seeds += n;
                    s.feeder[face as usize] = 0;
                } else if face.gives(Food::Rodent) {
                    rodents += n;
                    s.feeder[face as usize] = 0;
                }
            }
            if seeds > 0 {
                gain(s, p, Food::Seed, seeds);
                fed(s, p, Food::Seed);
            }
            if rodents > 0 {
                super::add_cache(s, p, h, c, Food::Rodent, rodents);
                predator_succeeded_by(s, p);
            }
            if s.feeder_count() == 0 {
                s.stack.push(Frame::RollFeeder);
            }
            true
        }
        PFrame::BatCheck { p, slot } => {
            s.stack.pop();
            let groups = s.player(p).hum.iter().filter(|&&x| x != NO_HUM).fold(0u8, |m, &x| m | 1 << hum::group(x));
            let looked = s.hum_limbo;
            s.hum_limbo = 0;
            // Tucked automatically (Q5); the lowest id when both qualify
            // ([DECISION] M10): only the discard pile's contents differ.
            let hit = (0..crate::data::N_HUM as u8).find(|&i| looked >> i & 1 == 1 && groups >> hum::group(i) & 1 == 1);
            let mut rest = looked;
            if let Some(i) = hit {
                rest &= !(1 << i);
                s.hum_tucked |= 1 << i;
                let (h, c) = slot_of(slot);
                s.player_mut(p).slot_mut(h, c).tucked += 1;
                tucked_by(s, p);
                predator_succeeded_by(s, p);
            }
            s.hum_discard |= rest;
            true
        }
        PFrame::WarblerCollect { p } => {
            s.stack.pop();
            s.drawn_owner = p;
            push(s, PFrame::WarblerFinal { p, left: 2, min_id: 0 });
            for _ in 0..2 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
            true
        }
        // The drawn bonus cards are revealed to everyone before the first
        // pick ([DECISION] M18).
        PFrame::BonusDraft { .. } if s.bonus_limbo.iter().any(|b| s.seats().any(|q| !s.player(q).bonus_seen.contains(b))) => {
            let limbo = s.bonus_limbo;
            for q in 0..s.n() as usize {
                s.players[q].bonus_seen.0 |= limbo.0;
            }
            true
        }
        PFrame::Promo(x) => return super::promos::promos_settle(s, x),
        _ => return None,
    })
}

/// A decision frame that found nothing to do: keep chained powers going.
pub(super) fn americas_empty(s: &mut GameState, pf: PFrame) {
    match pf {
        PFrame::WarblerKeep { q, owner } => warbler_next(s, owner, q),
        PFrame::WarblerFinal { .. } => warbler_done(s),
        PFrame::DrawnKeepN { p, owner, slot, .. } => drawn_keep_done(s, p, owner, slot),
        PFrame::AdjTuck { p, n, .. } => {
            for _ in 0..n {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(p) });
            }
        }
        PFrame::CardsForCards { p, n, .. } if n > 0 => s.stack.push(draw_cards(p, n)),
        PFrame::Promo(x) => super::promos::promos_empty(s, x),
        _ => {}
    }
}

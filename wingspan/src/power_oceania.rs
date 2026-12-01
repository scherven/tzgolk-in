//! Oceania bird powers at run time (RULES-OCEANIA §OC-7). A child module of
//! `power`, so it shares that module's helpers and conventions.

use super::*;
use crate::data::powers::nest_bit as nbit;

/// Wingspan below `below` cm; a star (flightless) wingspan is wild (§OC-1.6).
pub(super) fn small(card: u16, below: u16) -> bool {
    let w = bird(CardId(card)).wingspan;
    w == 0 || w < below
}

/// Wingspan over `over` cm; a star wingspan is wild.
fn big(card: u16, over: u16) -> bool {
    let w = bird(CardId(card)).wingspan;
    w == 0 || w > over
}

/// The player to `p`'s left (the next seat clockwise) or right (§OC-1.7).
pub fn neighbor(s: &GameState, p: Seat, left: bool) -> Seat {
    let n = s.n();
    if left {
        p.next(n)
    } else {
        Seat((p.0 + n - 1) % n)
    }
}

fn neighbor_has(s: &GameState, p: Seat, side: Side, food: Food) -> bool {
    let has = |q: Seat| s.player(q).food[food as usize] > 0;
    match side {
        Side::Left => has(neighbor(s, p, true)),
        Side::Right => has(neighbor(s, p, false)),
        Side::Either => has(neighbor(s, p, true)) || has(neighbor(s, p, false)),
    }
}

/// Birds orthogonally adjacent to (h, c): left and right in the row, and the
/// birds covering the same spaces in the rows directly above and below
/// (§OC-1.8; a sideways bird is adjacent through both its spaces).
pub fn adjacent(pl: &Player, h: Habitat, c: usize) -> SmallVec<[(Habitat, usize); 6]> {
    let mut out = SmallVec::new();
    if c > 0 {
        out.push((h, c - 1));
    }
    if c + 1 < pl.birds_in(h) {
        out.push((h, c + 1));
    }
    let sp = pl.space_of(h, c);
    let w = 1 + pl.slot(h, c).wide as usize;
    for r in HABITATS {
        if (r as i32 - h as i32).abs() != 1 {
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

/// The other birds in (h, c)'s row and column (Australian Magpie, §OC-7.8).
fn row_and_column(pl: &Player, h: Habitat, c: usize) -> SmallVec<[(Habitat, usize); 8]> {
    let mut out: SmallVec<[(Habitat, usize); 8]> = (0..pl.birds_in(h)).filter(|&b| b != c).map(|b| (h, b)).collect();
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

fn cards_anywhere(s: &GameState) -> u32 {
    s.deck.len() + s.discard.len() + s.tray_cards().count() as u32
}

fn bonus_pool_len(s: &GameState) -> u32 {
    s.bonus_deck.len() + s.bonus_discard.len()
}

/// How many foods a "discard any number" power can usefully take: never more
/// than its effect can use (paying for an egg with no room is dominated).
fn discard_each_cap(s: &GameState, p: Seat, h: Habitat, c: usize, max: u8, per: PerDiscard) -> u8 {
    let cap: u32 = match per {
        PerDiscard::Nectar => 255,
        PerDiscard::LayThis => room_at(s.player(p), h, c) as u32,
        PerDiscard::Draw => cards_anywhere(s),
        PerDiscard::TuckDeck => s.deck.len() + s.discard.len(),
        PerDiscard::Bonus | PerDiscard::Bonus2 => bonus_pool_len(s),
        PerDiscard::TuckDeckDie => s.deck.len() + s.discard.len(),
    };
    cap.min(max as u32).min(255) as u8
}

/// Brown birds in the `left`/right neighbour's forest whose power the bird at
/// (p, h, c) can copy now. A copy made by a copy power may not copy another
/// copy power ([DECISION] O17 loop guard).
fn copy_targets(s: &GameState, p: Seat, h: Habitat, c: usize, left: bool, row: Habitat, depth: u8) -> SmallVec<[u8; 5]> {
    let q = neighbor(s, p, left);
    let pl = s.player(q);
    let mut out = SmallVec::new();
    for t in 0..pl.birds_in(row) {
        let card = CardId(pl.slot(row, t).bird);
        if bird(card).color != PowerColor::Brown {
            continue;
        }
        let pw = power_of(card);
        // (Great Kiskadee's family does nothing when copied, RULES-AMERICAS §AM-6.6.)
        let copy = matches!(pw, Power::Copy { .. } | Power::CopyAny { .. } | Power::TuckThen(TuckBenefit::CopyRight));
        if (depth >= 1 && copy) || cube_only(pw) {
            continue;
        }
        if brown_power_usable(s, p, h, c, pw, depth + 1) {
            out.push(t as u8);
        }
    }
    out
}

/// Can `p` lay an egg on a bird meeting `cond`?
pub(super) fn lay_where_targets(s: &GameState, p: Seat, cond: EggCond) -> SmallVec<[(Habitat, usize); 15]> {
    let pl = s.player(p);
    match cond {
        EggCond::Adjacent(slot) => {
            let (h, c) = slot_of(slot);
            adjacent(pl, h, c).into_iter().filter(|&(bh, bc)| room_at(pl, bh, bc) > 0).collect()
        }
        EggCond::Below(below) => pl
            .birds()
            .filter(|&(bh, bc, sl)| small(sl.bird, below) && room_at(pl, bh, bc) > 0)
            .map(|(bh, bc, _)| (bh, bc))
            .collect(),
        EggCond::Column(slot) => {
            let (h, c) = slot_of(slot);
            super::asia::column_others(pl, h, c).into_iter().filter(|&(bh, bc)| room_at(pl, bh, bc) > 0).collect()
        }
        EggCond::Over { nests, below, over, exclude } => pl
            .birds()
            .filter(|&(bh, bc, sl)| super::asia::over_ok(sl, nests, below, over) && slot_index(bh, bc) != exclude)
            .map(|(bh, bc, _)| (bh, bc))
            .collect(),
        // ---- Americas (§AM-6.5, §AM-6.10) ----
        EggCond::NoEggs => pl.birds().filter(|&(bh, bc, sl)| sl.eggs == 0 && room_at(pl, bh, bc) > 0).map(|(bh, bc, _)| (bh, bc)).collect(),
        EggCond::RowOther(slot) => {
            let (h, c) = slot_of(slot);
            (0..pl.birds_in(h)).filter(|&b| b != c && room_at(pl, h, b) > 0).map(|b| (h, b)).collect()
        }
        EggCond::Any => pl.birds().filter(|&(bh, bc, _)| room_at(pl, bh, bc) > 0).map(|(bh, bc, _)| (bh, bc)).collect(),
    }
}

pub(super) fn oceania_brown_usable(s: &GameState, p: Seat, h: Habitat, c: usize, pw: Power, depth: u8) -> bool {
    let pl = s.player(p);
    match pw {
        Power::AllGainPlus { .. } | Power::GainOrTrade { .. } => true,
        Power::ChooseOther(OtherKind::BothDrawDeck) => deck_nonempty(s),
        Power::ChooseOther(_) => true,
        Power::DiscardGain { give, .. } => avail(s, p, give) > 0,
        Power::DiscardEach { mask, max, per } => {
            discard_each_cap(s, p, h, c, max, per) > 0 && foods_in(s, mask).any(|f| avail(s, p, f) > 0)
        }
        Power::NeighborHas { side, food, then } => {
            neighbor_has(s, p, side, food) && (then != NeighborThen::TuckDeck || deck_nonempty(s))
        }
        Power::GainAllShare { food } => feeder_offers(s, 1 << food as u8) || s.feeder_uniform(),
        Power::NectarFor2Dice => pl.food[Food::Nectar as usize] > 0,
        Power::Draw2KeepGive | Power::Penguin | Power::HuntX { .. } | Power::Look3KeepLiving { .. } => deck_nonempty(s),
        Power::TrayNest { .. } => any_card_to_draw(s),
        Power::ResetGainAllTuck { .. }
        | Power::ResetGainGive
        | Power::ResetGainAllMayCache { .. }
        | Power::ResetCache { .. }
        | Power::ResetGainPred { .. } => true,
        Power::DiscardPileDraw2 => !s.discard.is_empty(),
        Power::TuckSmallestTray => s.tray_cards().next().is_some(),
        Power::DiscardTuckTray { food } => avail(s, p, food) > 0 && s.tray_cards().next().is_some(),
        Power::TrayTuckBelow { below } => s.tray_cards().any(|cd| small(cd.0, below)),
        Power::TuckUpTo3GainSeed => !pl.hand.is_empty(),
        Power::AllEggForWild { h: eh } => {
            s.seats().any(|q| (0..s.player(q).birds_in(eh)).any(|b| s.player(q).slot(eh, b).eggs > 0))
        }
        Power::LayAdjacent => !lay_where_targets(s, p, EggCond::Adjacent(slot_index(h, c))).is_empty(),
        Power::Copy { left, row } => !copy_targets(s, p, h, c, left, row, depth).is_empty(),
        Power::GiveNectar => pl.food[Food::Nectar as usize] > 0,
        _ => false,
    }
}

pub(super) fn push_oceania_brown(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power, depth: u8) {
    let me = slot_index(h, c);
    match pw {
        Power::AllGainPlus { all, me: extra } => {
            for q in s.seats_from(p).collect::<SmallVec<[Seat; 5]>>() {
                gain(s, q, all, 1);
            }
            gain(s, p, extra, 1);
        }
        Power::ChooseOther(kind) => push(s, PFrame::ChooseOther { p, slot: me, kind }),
        Power::DiscardGain { give, get } => {
            spend(s, p, give, h);
            gain(s, p, get, 1);
        }
        Power::GainOrTrade { gain: g, give, get } => {
            if avail(s, p, give) > 0 {
                push(s, PFrame::GainOrTrade { p, gain: g, give, get });
            } else {
                gain(s, p, g, 1);
            }
        }
        Power::DiscardEach { mask, max, per } => {
            let left = discard_each_cap(s, p, h, c, max, per);
            push(s, PFrame::DiscardEach { p, slot: me, mask, left, min: 0, n: 0, per, zero_ok: false });
        }
        Power::NeighborHas { food, then, .. } => match then {
            NeighborThen::Gain => gain(s, p, food, 1),
            NeighborThen::Cache => super::add_cache(s, p, h, c, food, 1),
            NeighborThen::TuckDeck => s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot: me } }),
        },
        Power::GainAllShare { food } => push(s, PFrame::ShareAsk { p, food }),
        Power::NectarFor2Dice => {
            // Explicitly to the [forest] spent space (the card says so).
            spend(s, p, Food::Nectar, Habitat::Forest);
            push(s, fg(p, ANY_FOOD, false));
            push(s, fg(p, ANY_FOOD, false));
        }
        Power::Draw2KeepGive => {
            s.drawn_owner = p;
            push(s, PFrame::DrawnChoose { p, slot: me, mode: DrawnMode::KeepGive });
            for _ in 0..2 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
        }
        Power::TrayNest { nests } => {
            push(s, PFrame::TrayNestPick { p, nests });
            push(s, PFrame::TrayPrep { p });
        }
        Power::ResetGainAllTuck { food } => {
            push(s, PFrame::GainAllX { p, slot: me, food, mode: AllMode::Tuck, pred: false });
            s.stack.push(Frame::RollFeeder);
        }
        Power::Look3KeepLiving { h: lh } => {
            s.drawn_owner = p;
            push(s, PFrame::DrawnChoose { p, slot: me, mode: DrawnMode::Living(lh) });
            for _ in 0..3 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Drawn(p) });
            }
        }
        Power::DiscardPileDraw2 => {
            s.drawn_owner = p;
            push(s, PFrame::DrawnChoose { p, slot: me, mode: DrawnMode::Any });
            for _ in 0..2 {
                s.stack.push(Frame::DrawDiscard { p });
            }
        }
        Power::TuckSmallestTray => push(s, PFrame::TrayTuck { p, slot: me, kind: TrayKind::Smallest }),
        Power::DiscardTuckTray { food } => {
            spend(s, p, food, h);
            push(s, PFrame::TrayTuck { p, slot: me, kind: TrayKind::Any });
        }
        Power::TrayTuckBelow { below } => push(s, PFrame::TrayTuck { p, slot: me, kind: TrayKind::Below(below) }),
        Power::TuckUpTo3GainSeed => push(s, PFrame::TuckSelfSeed { p, slot: me, left: 3, min_id: 0, n: 0 }),
        Power::Penguin => {
            let before = s.player(p).slot(h, c).cached[Food::Fish as usize];
            push(s, PFrame::PredCheck { p, slot: me, food: Food::Fish, before });
            for _ in 0..5 {
                s.stack.push(Frame::DrawDeck { dest: DrawDest::Penguin { p, slot: me } });
            }
        }
        Power::HuntX { test, cache } => {
            s.stack.push(Frame::DrawDeck { dest: DrawDest::HuntX { p, slot: me, test, cache } })
        }
        Power::ResetGainGive => {
            push(s, PFrame::FeederGain { p, mask: RODENT_BIT, slot: me, mode: GainMode::Give, decline: false, pred: true });
            s.stack.push(Frame::RollFeeder);
        }
        Power::ResetGainAllMayCache { food } => {
            push(s, PFrame::GainAllX { p, slot: me, food, mode: AllMode::MayCache, pred: true });
            s.stack.push(Frame::RollFeeder);
        }
        Power::ResetCache { mask, gain: g } => {
            let mode = if g { GainMode::Cache } else { GainMode::CacheNoGain };
            push(s, PFrame::FeederGain { p, mask, slot: me, mode, decline: false, pred: true });
            s.stack.push(Frame::RollFeeder);
        }
        Power::ResetGainPred { mask } => {
            push(s, PFrame::FeederGain { p, mask, slot: NOSLOT, mode: GainMode::Normal, decline: false, pred: true });
            s.stack.push(Frame::RollFeeder);
        }
        Power::AllEggForWild { h: eh } => {
            let order: SmallVec<[Frame; 5]> =
                s.seats_from(p).map(|q| Frame::Power(PFrame::EggForWildOpt { p: q, h: eh, mask: ANY_FOOD })).collect();
            push_in_order(s, &order);
        }
        Power::LayAdjacent => push(s, PFrame::LayWhere { p, cond: EggCond::Adjacent(me) }),
        Power::Copy { left, row } => push(s, PFrame::CopyPick { p, h, c: c as u8, left, row, depth }),
        Power::GiveNectar => push(s, PFrame::GiveNectarTo { p, slot: me }),
        pw => push_asia_brown(s, p, h, c, pw, depth),
    }
}

const RODENT_BIT: u8 = 1 << Food::Rodent as u8;

pub(super) fn push_oceania_white(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power, copied: bool) {
    let me = slot_index(h, c);
    match pw {
        // White: no offer, so declining is a Stop before the first discard.
        Power::DiscardEach { mask, max, per } => {
            let left = discard_each_cap(s, p, h, c, max, per);
            push(s, PFrame::DiscardEach { p, slot: me, mask, left, min: 0, n: 0, per, zero_ok: true });
        }
        // [DECISION] O28 (Q11): offered where using it can affect others.
        Power::NectarPerSmallForest { below } => {
            if nectar_per_small(s, p, below) > 0 {
                if other_drongo(s, p) && !copied {
                    push(s, PFrame::OfferWhite { p, h, c: c as u8 });
                } else {
                    oceania_white_yes(s, p, h, c, pw);
                }
            }
        }
        // Rerolling the shared feeder affects everyone.
        Power::ResetGainEachType if copied => oceania_white_yes(s, p, h, c, pw),
        Power::ResetGainEachType => push(s, PFrame::OfferWhite { p, h, c: c as u8 }),
        // The deck tucks shrink the shared deck and may open other players'
        // tuck pinks: offered, as European Goldfinch (E18, O28 revised).
        Power::TuckDeckEachInRow { h: rh } => {
            if deck_nonempty(s) && s.player(p).birds_in(rh.unwrap_or(h)) > 0 {
                if !copied {
                    push(s, PFrame::OfferWhite { p, h, c: c as u8 });
                } else {
                    oceania_white_yes(s, p, h, c, pw);
                }
            }
        }
        Power::EggsForTucks { nest } => push(s, PFrame::EggsForTucksPick { p, slot: me, nests: nbit(nest) }),
        Power::LayEachInRow { h: rh } => lay_each_in_row(s, p, rh.unwrap_or(h), true),
        Power::PlayDiscount(ph) => s.stack.push(Frame::PlayPick { p, src: PlaySrc::ExtraDisc(ph, 1) }),
        Power::BonusSwap4Keep2 => push(s, PFrame::BonusDiscard1 { p }),
        Power::BonusPerBirdKeep1 { h: bh } => {
            // Hummingbirds are birds (RULES-AMERICAS §AM-2.7).
            let k = s.player(p).count_in(bh);
            push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
            for _ in 0..k {
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
            }
        }
        Power::BonusKea => {
            let left = bonus_pool_len(s).saturating_sub(1).min(255) as u8;
            push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
            push(s, PFrame::DiscardEach { p, slot: me, mask: ANY_FOOD, left, min: 0, n: 0, per: PerDiscard::Bonus, zero_ok: true });
            s.stack.push(Frame::DrawBonus { p, to_limbo: true });
        }
        Power::BonusDraw3Discard2 => {
            push(s, PFrame::BonusDiscardN { p, left: 2, min: 0 });
            for _ in 0..3 {
                s.stack.push(Frame::DrawBonus { p, to_limbo: false });
            }
        }
        Power::BonusFromDiscard => push(s, PFrame::BonusFromDiscard { p }),
        pw => push_asia_white(s, p, h, c, pw, copied),
    }
}

fn nectar_per_small(s: &GameState, p: Seat, below: u16) -> u8 {
    let pl = s.player(p);
    (0..pl.birds_in(Habitat::Forest)).filter(|&b| small(pl.slot(Habitat::Forest, b).bird, below)).count() as u8
}

/// Resolve an offered (or not needing an offer) Oceania WHEN PLAYED power.
pub(super) fn oceania_white_yes(s: &mut GameState, p: Seat, h: Habitat, _c: usize, pw: Power) {
    match pw {
        Power::NectarPerSmallForest { below } => {
            let n = nectar_per_small(s, p, below);
            if n > 0 {
                gain(s, p, Food::Nectar, n);
            }
        }
        Power::ResetGainEachType => {
            push(s, PFrame::LapwingPick { p, got: 0 });
            s.stack.push(Frame::RollFeeder);
        }
        Power::TuckDeckEachInRow { h: rh } => tuck_deck_each(s, p, rh.unwrap_or(h)),
        pw => asia_white_yes(s, p, h, _c, pw),
    }
}

fn tuck_deck_each(s: &mut GameState, p: Seat, h: Habitat) {
    for b in 0..s.player(p).birds_in(h) {
        s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot: slot_index(h, b) } });
    }
}

fn lay_each_in_row(s: &mut GameState, p: Seat, h: Habitat, zero_ok: bool) {
    let slots = slots_where(s.player(p), |bh, _, _| bh == h);
    lay_each(s, p, slots, zero_ok);
}

fn eggs_in(pl: &Player, h: Habitat) -> u32 {
    (0..pl.birds_in(h)).map(|b| pl.slot(h, b).eggs as u32).sum()
}

/// Forest eggs that Magpie-Lark may discard such that a bird can still be
/// played in the grassland afterwards (paying for nothing is dominated).
fn magpie_lark_can_play(s: &GameState, p: Seat) -> bool {
    s.player(p).hand.iter().any(|cd| crate::engine::playable(s, p, cd, PlaySrc::ExtraDisc(Habitat::Grassland, 255)))
}

/// Is the game-end (yellow) power at (p, h, c) usable now (§OC-4)?
pub fn yellow_usable(s: &GameState, p: Seat, h: Habitat, c: usize) -> bool {
    let pl = s.player(p);
    let Some(card) = pl.slot(h, c).card() else { return false };
    if bird(card).color != PowerColor::Yellow {
        return false;
    }
    yellow_power_usable(s, p, h, c, power_of(card))
}

/// Is game-end power `pw`, as if printed on the bird at (p, h, c), usable
/// now (copies: Marsh Warbler, RULES-PROMOS §PR-6)?
pub fn yellow_power_usable(s: &GameState, p: Seat, h: Habitat, c: usize, pw: Power) -> bool {
    let pl = s.player(p);
    let me = slot_index(h, c);
    match pw {
        Power::TuckDeckEachInRow { h: rh } => deck_nonempty(s) && pl.birds_in(rh.unwrap_or(h)) > 0,
        Power::MagpieRowColumn => row_and_column(pl, h, c).iter().any(|&(bh, bc)| pl.slot(bh, bc).eggs > 0),
        Power::CacheFromSupply { mask, .. } => foods_in(s, mask).any(|f| pl.food[f as usize] > 0),
        Power::LayEachWingspan { over, cm } => pl.birds().any(|(bh, bc, sl)| {
            (if over { big(sl.bird, cm) } else { small(sl.bird, cm) }) && room_at(pl, bh, bc) > 0
        }),
        Power::LayEachNest { nest } => {
            pl.birds().any(|(bh, bc, sl)| bird(CardId(sl.bird)).nest.matches(nest) && room_at(pl, bh, bc) > 0)
        }
        Power::LayEachInRow { h: rh } => {
            let r = rh.unwrap_or(h);
            (0..pl.birds_in(r)).any(|b| room_at(pl, r, b) > 0)
        }
        Power::LayPer2Eggs { h: rh } => room_at(pl, h, c) > 0 && eggs_in(pl, rh) >= 2,
        Power::PlayAtGameEnd { disc } => {
            pl.hand.iter().any(|cd| crate::engine::playable(s, p, cd, PlaySrc::AnyDisc(disc)))
        }
        Power::EggsThenPlay => eggs_in(pl, Habitat::Forest) >= 2 && forest_eggs_options(s, p, 2, 0).len() > 0,
        Power::BonusDraw4Keep1 => bonus_pool_len(s) > 0,
        pw => {
            let _ = me;
            super::asia::asia_yellow_usable(s, p, h, c, pw)
        }
    }
}

/// Push the frames for the game-end (yellow) power at (p, h, c) (§OC-4).
pub fn push_yellow(s: &mut GameState, p: Seat, h: Habitat, c: usize) {
    let card = s.player(p).slot(h, c).card().expect("bird");
    push_yellow_power(s, p, h, c, power_of(card));
}

/// Push game-end power `pw` as if printed on the bird at (p, h, c).
pub fn push_yellow_power(s: &mut GameState, p: Seat, h: Habitat, c: usize, pw: Power) {
    let me = slot_index(h, c);
    match pw {
        Power::TuckDeckEachInRow { h: rh } => tuck_deck_each(s, p, rh.unwrap_or(h)),
        Power::MagpieRowColumn => {
            // [DECISION] O20: the power is all or nothing (the pick is the decline).
            let others = row_and_column(s.player(p), h, c);
            let mut k = 0u8;
            for (bh, bc) in others {
                let sl = s.player_mut(p).slot_mut(bh, bc);
                if sl.eggs > 0 {
                    sl.eggs -= 1;
                    k += 1;
                }
            }
            super::add_cache(s, p, h, c, Food::Seed, 2 * k);
        }
        Power::CacheFromSupply { mask, max } => push(s, PFrame::CacheFromSupply { p, slot: me, mask, left: max, min: 0 }),
        // Game-end eggs (no goal is left to score, so `egg_can_hurt` is false
        // here; the helpers keep the E17 rule in one place).
        Power::LayEachWingspan { over, cm } => {
            let slots = slots_where(s.player(p), |_, _, sl| if over { big(sl.bird, cm) } else { small(sl.bird, cm) });
            lay_each(s, p, slots, false);
        }
        Power::LayEachNest { nest } => {
            let slots = slots_where(s.player(p), |_, _, sl| bird(CardId(sl.bird)).nest.matches(nest));
            lay_each(s, p, slots, false);
        }
        Power::LayEachInRow { h: rh } => lay_each_in_row(s, p, rh.unwrap_or(h), false),
        Power::LayPer2Eggs { h: rh } => {
            let n = (eggs_in(s.player(p), rh) / 2).min(255) as u8;
            offer_lay(s, p, me, n, false);
        }
        Power::PlayAtGameEnd { disc } => s.stack.push(Frame::PlayPick { p, src: PlaySrc::AnyDisc(disc) }),
        Power::EggsThenPlay => push(s, PFrame::ForestEggs { p, left: 2, min_slot: 0 }),
        Power::BonusDraw4Keep1 => {
            push(s, PFrame::BonusKeepN { p, left: 1, min: 0 });
            for _ in 0..4 {
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
            }
        }
        pw => super::asia::push_asia_yellow(s, p, h, c, pw),
    }
}

/// Forest egg removals for Magpie-Lark in slot order (they commute), keeping
/// the rest completable and some grassland play possible afterwards.
fn forest_eggs_options(s: &GameState, p: Seat, left: u8, min_slot: u8) -> SmallVec<[u8; 5]> {
    let pl = s.player(p);
    let mut out = SmallVec::new();
    for b in 0..pl.birds_in(Habitat::Forest) {
        let i = slot_index(Habitat::Forest, b);
        if i < min_slot || pl.slot(Habitat::Forest, b).eggs == 0 {
            continue;
        }
        let rest: u32 = (b..pl.birds_in(Habitat::Forest)).map(|x| pl.slot(Habitat::Forest, x).eggs as u32).sum();
        if rest < left as u32 {
            continue;
        }
        if left == 1 {
            let mut t = *s;
            t.player_mut(p).slot_mut(Habitat::Forest, b).eggs -= 1;
            if !magpie_lark_can_play(&t, p) {
                continue;
            }
        } else if !magpie_lark_can_play(s, p) {
            continue;
        }
        out.push(b as u8);
    }
    out
}

/// Take every die showing `food` from the feeder (no reset), then `mode`.
fn gain_all_x(s: &mut GameState, p: Seat, slot: u8, food: Food, mode: AllMode, pred: bool) {
    let mut k = 0u8;
    for face in FACES {
        if face.gives(food) {
            k += s.feeder[face as usize];
            s.feeder[face as usize] = 0;
        }
    }
    if k > 0 {
        gain(s, p, food, k);
        fed(s, p, food);
        if pred {
            predator_succeeded_by(s, p);
        }
        match mode {
            AllMode::MayCache => push(s, PFrame::CacheSome { p, slot, food, left: k }),
            AllMode::Tuck => {
                if deck_nonempty(s) {
                    push(s, PFrame::ConvertTuck { p, slot, food, left: k, n: 0 });
                }
            }
            AllMode::Share => {
                // Keep half, rounded up; the rest must go to the others.
                let give = k / 2;
                if give > 0 {
                    push(s, PFrame::ShareGive { p, food, left: give, min: 0 });
                }
            }
        }
    }
    if s.feeder_count() == 0 {
        s.stack.push(Frame::RollFeeder); // refill; the power is over (Q7)
    }
}

fn tucks_from_deck(s: &mut GameState, p: Seat, slot: u8, n: u8) {
    for _ in 0..n {
        s.stack.push(Frame::DrawDeck { dest: DrawDest::Tuck { p, slot } });
    }
}

fn discard_each_finish(s: &mut GameState, p: Seat, slot: u8, n: u8, per: PerDiscard) {
    if n == 0 {
        return;
    }
    match per {
        PerDiscard::Nectar => gain(s, p, Food::Nectar, n),
        PerDiscard::LayThis => lay_up_to(s, p, slot, n),
        PerDiscard::Draw => s.stack.push(draw_cards(p, n)),
        PerDiscard::TuckDeck => tucks_from_deck(s, p, slot, n),
        PerDiscard::Bonus => {
            for _ in 0..n {
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
            }
        }
        PerDiscard::Bonus2 => {
            for _ in 0..2 * n as u32 {
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
            }
        }
        PerDiscard::TuckDeckDie => {
            push(s, fg(p, ANY_FOOD, false));
            tucks_from_deck(s, p, slot, n);
        }
    }
}

/// Keep/discard picks in ascending id that never strand the rest: after
/// picking `x`, at least `need - 1` candidates above it remain.
fn ascending_picks(cands: &[u8], left: u8, min: u8) -> SmallVec<[u8; 16]> {
    let avail: SmallVec<[u8; 16]> = cands.iter().copied().filter(|&b| b >= min).collect();
    let need = (left as usize).min(avail.len()).saturating_sub(1);
    avail.iter().copied().filter(|&b| avail.iter().filter(|&&d| d > b).count() >= need).collect()
}

pub(super) fn oceania_legal(s: &GameState, pf: &PFrame, out: &mut SmallVec<[Step; 32]>) {
    match *pf {
        PFrame::ChooseOther { p, .. } | PFrame::GiveCard { p, .. } | PFrame::GiveNectarTo { p, .. } => {
            for q in s.seats().filter(|&q| q != p) {
                out.push(Step::Seat(q));
            }
        }
        PFrame::GainOrTrade { p, gain: g, give, get } => {
            out.push(Step::Food(g));
            if avail(s, p, give) > 0 && get != g {
                out.push(Step::Food(get));
            }
        }
        PFrame::DiscardEach { p, mask, left, min, n, zero_ok, .. } => {
            if left > 0 {
                for f in foods_in(s, mask) {
                    if f as u8 >= min && avail(s, p, f) > 0 {
                        out.push(Step::Food(f));
                    }
                }
            }
            if n > 0 || zero_ok {
                out.push(Step::Stop);
            }
        }
        PFrame::ShareAsk { .. } => {
            if s.feeder_uniform() {
                out.push(Step::Reset);
            }
            out.push(Step::Yes);
        }
        PFrame::ShareGive { p, min, .. } => {
            for q in s.seats().filter(|&q| q != p && q.0 >= min) {
                out.push(Step::Seat(q));
            }
        }
        PFrame::ConvertTuck { p, food, left, n, .. } => {
            if left > 0 && s.player(p).food[food as usize] > 0 && s.deck.len() + s.discard.len() > n as u32 {
                out.push(Step::Food(food));
            }
            out.push(Step::Stop);
        }
        PFrame::CacheSome { p, food, left, .. } => {
            if left > 0 && s.player(p).food[food as usize] > 0 {
                out.push(Step::Food(food));
            }
            out.push(Step::Stop);
        }
        PFrame::LapwingPick { p, got } => {
            let inplay = s.cfg.food_mask();
            for face in FACES {
                if s.feeder[face as usize] == 0 {
                    continue;
                }
                let (a, b) = face.foods();
                let new = |f: Food| inplay >> f as u8 & 1 == 1 && got >> f as u8 & 1 == 0;
                if new(a) || b.is_some_and(new) {
                    out.push(Step::Die(face, a));
                }
                // [DECISION] O28 (Q11): gaining [nectar] opens another
                // player's Spangled Drongo, so the nectar half of a dual die
                // may be declined: `Die(face, other)` takes the other food only.
                if let Some(o) = b {
                    if a == Food::Nectar && new(a) && new(o) && other_drongo(s, p) {
                        out.push(Step::Die(face, o));
                    }
                }
            }
            out.push(Step::Stop);
        }
        PFrame::DrawnChoose { mode, .. } => {
            for cd in s.drawn.iter() {
                if let DrawnMode::Living(h) = mode {
                    if !bird(cd).lives_in(h) {
                        continue;
                    }
                }
                out.push(Step::Card(cd));
            }
        }
        PFrame::HandOrTuck { .. } => {
            out.push(Step::Yes);
            out.push(Step::No);
        }
        PFrame::TrayPrep { .. } => {
            // With deck and discard empty, a reset only reshuffles the same
            // cards back into the tray: dominated, pruned ([DECISION] O6).
            if deck_nonempty(s) {
                out.push(Step::Reset);
            }
            if s.tray.iter().any(|&b| b == NO_BIRD) && deck_nonempty(s) {
                out.push(Step::Deck);
            }
            out.push(Step::Stop);
        }
        PFrame::TrayNestPick { nests, .. } => {
            for cd in s.tray_cards() {
                if nest_ok(bird(cd).nest, nests) {
                    out.push(Step::Card(cd));
                }
            }
        }
        PFrame::TrayTuck { kind, .. } => {
            let tray: SmallVec<[CardId; 3]> = s.tray_cards().collect();
            let min_ws = tray.iter().map(|c| bird(*c).wingspan).filter(|&w| w > 0).min();
            for &cd in &tray {
                let w = bird(cd).wingspan;
                let ok = match kind {
                    // A star wingspan may be treated as the smallest (B:Budgerigar 20231010).
                    TrayKind::Smallest => w == 0 || Some(w) == min_ws,
                    TrayKind::Below(below) => small(cd.0, below),
                    TrayKind::Any => true,
                    TrayKind::CostHas(mask) => (0..N_FOOD).any(|i| mask >> i & 1 == 1 && bird(cd).cost.food[i] > 0),
                };
                if ok {
                    out.push(Step::Card(cd));
                }
            }
        }
        PFrame::EggsForTucksPick { p, nests, .. } => {
            for (h, c, sl) in s.player(p).birds() {
                if sl.eggs > 0 && nest_ok(bird(CardId(sl.bird)).nest, nests) {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            out.push(Step::Stop);
        }
        PFrame::TuckSelfSeed { p, min_id, n, .. } => {
            for cd in s.player(p).hand.iter().filter(|cd| cd.0 >= min_id) {
                out.push(Step::Card(cd));
            }
            if n > 0 {
                out.push(Step::Stop);
            }
        }
        PFrame::EggForWildOpt { p, h, .. } => {
            let pl = s.player(p);
            for c in 0..pl.birds_in(h) {
                if pl.slot(h, c).eggs > 0 {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        PFrame::LayWhere { p, cond } => {
            for (h, c) in lay_where_targets(s, p, cond) {
                out.push(Step::Slot(h, c as u8));
            }
        }
        PFrame::CopyPick { p, h, c, left, row, depth } => {
            for t in copy_targets(s, p, h, c as usize, left, row, depth) {
                out.push(Step::Slot(row, t));
            }
        }
        PFrame::GiveFood { p, food, .. } => {
            if s.player(p).food[food as usize] > 0 {
                for q in s.seats().filter(|&q| q != p) {
                    out.push(Step::Seat(q));
                }
            }
            out.push(Step::Stop);
        }
        PFrame::ParrotChoice { p, slot } => {
            let (h, c) = slot_of(slot);
            if room_at(s.player(p), h, c) > 0 {
                out.push(Step::Action(2));
            }
            out.push(Step::Action(1));
        }
        PFrame::BonusDiscard1 { p } => {
            for b in s.player(p).bonus.iter() {
                out.push(Step::Bonus(b));
            }
            out.push(Step::Stop);
        }
        PFrame::BonusKeepN { left, min, .. } => {
            let cands: SmallVec<[u8; 16]> = s.bonus_limbo.iter().map(|b| b.0).collect();
            for b in ascending_picks(&cands, left, min) {
                out.push(Step::Bonus(BonusId(b)));
            }
        }
        PFrame::BonusDiscardN { p, left, min } => {
            let cands: SmallVec<[u8; 16]> = s.player(p).bonus.iter().map(|b| b.0).collect();
            for b in ascending_picks(&cands, left, min) {
                out.push(Step::Bonus(BonusId(b)));
            }
        }
        PFrame::BonusFromDiscard { .. } => {
            for b in s.bonus_discard.iter() {
                out.push(Step::Bonus(b));
            }
        }
        PFrame::ForestEggs { p, left, min_slot } => {
            for b in forest_eggs_options(s, p, left, min_slot) {
                out.push(Step::Slot(Habitat::Forest, b));
            }
        }
        PFrame::CacheFromSupply { p, mask, left, min, .. } => {
            if left > 0 {
                for f in foods_in(s, mask) {
                    if f as u8 >= min && s.player(p).food[f as usize] > 0 {
                        out.push(Step::Food(f));
                    }
                }
            }
            out.push(Step::Stop);
        }
        PFrame::GainAllX { .. } | PFrame::PredCheck { .. } => {}
        _ => super::asia::asia_legal(s, pf, out),
    }
}

/// `p` hands 1 `food` from their supply to `q`, who gains it (B:Red-Winged
/// Parrot 20201206: receiving counts as gaining; giving is not spending).
fn give_food(s: &mut GameState, p: Seat, q: Seat, food: Food) {
    s.player_mut(p).food[food as usize] -= 1;
    gain(s, q, food, 1);
}

pub(super) fn oceania_apply(s: &mut GameState, pf: PFrame, step: Step) {
    match (pf, step) {
        (PFrame::ChooseOther { p, slot, kind }, Step::Seat(q)) => match kind {
            OtherKind::BothGain(f) => {
                gain(s, p, f, 1);
                gain(s, q, f, 1);
            }
            OtherKind::LayDraw2 => {
                s.stack.push(draw_cards(p, 2));
                // They may decline the egg (B:Brolga 20221121; [DECISION] O22).
                push(s, PFrame::LayNest { p: q, nests: 0, exclude: NOSLOT, second: false, decline: Decline::Always });
            }
            OtherKind::BothDrawDeck => push_in_order(
                s,
                &[Frame::DrawDeck { dest: DrawDest::Hand(p) }, Frame::DrawDeck { dest: DrawDest::Hand(q) }],
            ),
            OtherKind::BothLay => push_in_order(
                s,
                &[
                    Frame::Power(PFrame::LayNest { p, nests: 0, exclude: NOSLOT, second: false, decline: Decline::IfHurt }),
                    Frame::Power(PFrame::LayNest { p: q, nests: 0, exclude: NOSLOT, second: false, decline: Decline::IfHurt }),
                ],
            ),
            OtherKind::Galah => {
                // They reset and may take a [seed]; then you tuck 2 (the
                // clauses are independent, B:Galah 20240115). Taking a die
                // affects others, so they may decline it (Q11).
                let seed = 1 << Food::Seed as u8;
                if s.cfg.americas() {
                    s.actor = q; // they reset (reset pinks, RULES-AMERICAS §AM-6.10)
                }
                push_in_order(
                    s,
                    &[
                        Frame::RollFeeder,
                        Frame::Power(PFrame::FeederGain { p: q, mask: seed, slot: NOSLOT, mode: GainMode::Normal, decline: true, pred: false }),
                        Frame::DrawDeck { dest: DrawDest::Tuck { p, slot } },
                        Frame::DrawDeck { dest: DrawDest::Tuck { p, slot } },
                    ],
                );
            }
        },
        (PFrame::GainOrTrade { p, gain: g, give, get }, Step::Food(f)) => {
            if f == g {
                gain(s, p, g, 1);
            } else {
                // `give` is a named food, never nectar: the row is irrelevant.
                spend(s, p, give, Habitat::Forest);
                gain(s, p, get, 1);
            }
        }
        (PFrame::DiscardEach { p, slot, mask, left, n, per, zero_ok, .. }, Step::Food(f)) => {
            spend(s, p, f, slot_of(slot).0);
            if left > 1 {
                push(s, PFrame::DiscardEach { p, slot, mask, left: left - 1, min: f as u8, n: n + 1, per, zero_ok });
            } else {
                discard_each_finish(s, p, slot, n + 1, per);
            }
        }
        (PFrame::DiscardEach { p, slot, n, per, .. }, Step::Stop) => discard_each_finish(s, p, slot, n, per),
        (PFrame::ShareAsk { p, food }, Step::Reset) => {
            push(s, PFrame::GainAllX { p, slot: NOSLOT, food, mode: AllMode::Share, pred: false });
            s.stack.push(Frame::RollFeeder);
        }
        (PFrame::ShareAsk { p, food }, Step::Yes) => gain_all_x(s, p, NOSLOT, food, AllMode::Share, false),
        (PFrame::ShareGive { p, food, left, .. }, Step::Seat(q)) => {
            give_food(s, p, q, food);
            if left > 1 {
                push(s, PFrame::ShareGive { p, food, left: left - 1, min: q.0 });
            }
        }
        (PFrame::ConvertTuck { p, slot, food, left, n }, Step::Food(_)) => {
            s.player_mut(p).food[food as usize] -= 1;
            if left > 1 {
                push(s, PFrame::ConvertTuck { p, slot, food, left: left - 1, n: n + 1 });
            } else {
                tucks_from_deck(s, p, slot, n + 1);
            }
        }
        (PFrame::ConvertTuck { p, slot, n, .. }, Step::Stop) => tucks_from_deck(s, p, slot, n),
        (PFrame::CacheSome { p, slot, food, left }, Step::Food(_)) => {
            let (h, c) = slot_of(slot);
            let pl = s.player_mut(p);
            pl.food[food as usize] -= 1;
            pl.slot_mut(h, c).cached[food as usize] += 1;
            super::note_cache(s, p);
            if left > 1 {
                push(s, PFrame::CacheSome { p, slot, food, left: left - 1 });
            }
        }
        (PFrame::CacheSome { .. }, Step::Stop) => {}
        (PFrame::LapwingPick { p, mut got }, Step::Die(face, pick)) => {
            s.feeder[face as usize] -= 1;
            let inplay = s.cfg.food_mask();
            let (a, b) = face.foods();
            // `pick` is the first food: take what is new; otherwise the other
            // food alone (the [nectar] declined, O28).
            let take = if pick == a { [Some(a), b] } else { [Some(pick), None] };
            for f in take.into_iter().flatten() {
                if inplay >> f as u8 & 1 == 1 && got >> f as u8 & 1 == 0 {
                    got |= 1 << f as u8;
                    gain(s, p, f, 1);
                    fed(s, p, f);
                }
            }
            if s.feeder_count() == 0 {
                // The dice are rolled once; a refill does not extend the power.
                s.stack.push(Frame::RollFeeder);
            } else {
                push(s, PFrame::LapwingPick { p, got });
            }
        }
        (PFrame::LapwingPick { .. }, Step::Stop) => {}
        (PFrame::DrawnChoose { p, slot, mode }, Step::Card(cd)) => match mode {
            DrawnMode::KeepGive => {
                let public = s.held_public.contains(cd);
                s.drawn.remove(cd);
                s.held_public.remove(cd);
                s.player_mut(p).hand.insert(cd);
                if public {
                    s.player_mut(p).hand_public.insert(cd);
                }
                if !s.drawn.is_empty() {
                    push(s, PFrame::GiveCard { p });
                }
            }
            _ => {
                // The others are discarded now (face up); the chosen card waits
                // alone in `drawn` for the hand-or-tuck choice.
                let rest = s.drawn.minus(&CardSet::from_one(cd));
                s.drawn = CardSet::from_one(cd);
                s.held_public = s.held_public.minus(&rest);
                s.discard_all(rest);
                push(s, PFrame::HandOrTuck { p, slot });
            }
        },
        (PFrame::HandOrTuck { p, slot }, st) => {
            let cd = s.drawn.iter().next().expect("held card");
            let public = s.held_public.contains(cd);
            s.drawn = CardSet::EMPTY;
            s.held_public.remove(cd);
            if st == Step::Yes {
                s.player_mut(p).hand.insert(cd);
                if public {
                    s.player_mut(p).hand_public.insert(cd);
                }
            } else {
                let (h, c) = slot_of(slot);
                s.player_mut(p).slot_mut(h, c).tucked += 1;
                s.tucked.insert(cd);
                if public {
                    s.tucked_public.insert(cd);
                } else {
                    s.player_mut(p).seen.insert(cd);
                }
                tucked_by(s, p);
            }
        }
        (PFrame::GiveCard { p }, Step::Seat(q)) => {
            let cd = s.drawn.iter().next().expect("card to give");
            let public = s.held_public.contains(cd);
            s.drawn.remove(cd);
            s.held_public.remove(cd);
            s.player_mut(q).hand.insert(cd);
            if public {
                s.player_mut(q).hand_public.insert(cd);
            } else {
                // Giver and receiver know it; nobody else does.
                s.player_mut(p).seen.insert(cd);
            }
        }
        (PFrame::TrayPrep { .. }, st) => {
            if st == Step::Reset {
                for k in 0..3 {
                    if s.tray[k] != NO_BIRD {
                        s.discard_push(CardId(s.tray[k]));
                        s.tray[k] = NO_BIRD;
                    }
                }
            }
            if st != Step::Stop {
                for k in (0..3).rev() {
                    if s.tray[k] == NO_BIRD {
                        s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k as u8) });
                    }
                }
            }
        }
        (PFrame::TrayNestPick { p, .. }, Step::Card(cd)) => {
            let k = s.tray.iter().position(|&b| b == cd.0).expect("tray card");
            s.tray[k] = NO_BIRD;
            let pl = s.player_mut(p);
            pl.hand.insert(cd);
            pl.hand_public.insert(cd);
        }
        (PFrame::TrayTuck { p, slot, kind }, Step::Card(cd)) => {
            let k = s.tray.iter().position(|&b| b == cd.0).expect("tray card");
            s.tray[k] = NO_BIRD;
            let (h, c) = slot_of(slot);
            s.player_mut(p).slot_mut(h, c).tucked += 1;
            s.tucked.insert(cd);
            s.tucked_public.insert(cd);
            if matches!(kind, TrayKind::Below(_)) {
                predator_succeeded_by(s, p);
            }
            tucked_by(s, p);
        }
        (PFrame::EggsForTucksPick { p, slot, .. }, Step::Slot(h, c)) => {
            let sl = s.player_mut(p).slot_mut(h, c as usize);
            let k = sl.eggs;
            sl.eggs = 0;
            tucks_from_deck(s, p, slot, 2 * k);
        }
        (PFrame::EggsForTucksPick { .. }, Step::Stop) => {}
        (PFrame::TuckSelfSeed { p, slot, left, n, .. }, Step::Card(cd)) => {
            if left > 1 {
                push(s, PFrame::TuckSelfSeed { p, slot, left: left - 1, min_id: cd.0 + 1, n: n + 1 });
            } else {
                gain(s, p, Food::Seed, 1);
            }
            tuck_from_hand(s, p, slot, cd);
        }
        (PFrame::TuckSelfSeed { p, .. }, Step::Stop) => gain(s, p, Food::Seed, 1),
        (PFrame::EggForWildOpt { p, h, mask }, Step::Slot(_, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs -= 1;
            push(s, PFrame::GainChoice { p, left: 1, mask, min: 0 });
        }
        (PFrame::EggForWildOpt { .. }, Step::Stop) => {}
        (PFrame::LayWhere { p, .. }, Step::Slot(h, c)) => add_egg(s, p, h, c as usize, 1),
        (PFrame::CopyPick { p, h, c, left, row, depth }, Step::Slot(_, t)) => {
            let q = neighbor(s, p, left);
            let pw = power_of(CardId(s.player(q).slot(row, t as usize).bird));
            push_brown_power(s, p, h, c as usize, pw, depth + 1);
        }
        (PFrame::GiveFood { p, slot, food }, Step::Seat(q)) => {
            give_food(s, p, q, food);
            offer_lay(s, p, slot, 3, true);
        }
        (PFrame::GiveFood { .. }, Step::Stop) => {}
        (PFrame::GiveNectarTo { p, slot }, Step::Seat(q)) => {
            give_food(s, p, q, Food::Nectar);
            push(s, PFrame::ParrotChoice { p, slot });
        }
        (PFrame::ParrotChoice { p, slot }, Step::Action(a)) => {
            if a == 2 {
                offer_lay(s, p, slot, 2, true);
            } else {
                push(s, fg(p, ANY_FOOD, false));
                push(s, fg(p, ANY_FOOD, false));
            }
        }
        (PFrame::BonusDiscard1 { p }, Step::Bonus(b)) => {
            s.player_mut(p).bonus.remove(b);
            s.bonus_left_hand(b);
            s.bonus_public.remove(b);
            s.bonus_discard.insert(b);
            push(s, PFrame::BonusKeepN { p, left: 2, min: 0 });
            for _ in 0..4 {
                s.stack.push(Frame::DrawBonus { p, to_limbo: true });
            }
        }
        (PFrame::BonusDiscard1 { .. }, Step::Stop) => {}
        (PFrame::BonusKeepN { p, left, .. }, Step::Bonus(b)) => {
            s.bonus_limbo.remove(b);
            s.player_mut(p).bonus.insert(b);
            if left > 1 && !s.bonus_limbo.is_empty() {
                push(s, PFrame::BonusKeepN { p, left: left - 1, min: b.0 + 1 });
            } else {
                bonus_limbo_discard(s, p);
            }
        }
        (PFrame::BonusDiscardN { p, left, .. }, Step::Bonus(b)) => {
            s.player_mut(p).bonus.remove(b);
            s.bonus_left_hand(b);
            s.bonus_public.remove(b);
            s.bonus_discard.insert(b);
            if left > 1 && !s.player(p).bonus.is_empty() {
                push(s, PFrame::BonusDiscardN { p, left: left - 1, min: b.0 + 1 });
            }
        }
        (PFrame::BonusFromDiscard { p }, Step::Bonus(b)) => {
            s.bonus_discard.remove(b);
            s.player_mut(p).bonus.insert(b);
            s.bonus_public.insert(b);
        }
        (PFrame::ForestEggs { p, left, .. }, Step::Slot(h, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs -= 1;
            if left > 1 {
                push(s, PFrame::ForestEggs { p, left: left - 1, min_slot: slot_index(h, c as usize) });
            } else {
                s.stack.push(Frame::PlayPick { p, src: PlaySrc::Paid(Habitat::Grassland, 255) });
            }
        }
        (PFrame::CacheFromSupply { p, slot, mask, left, .. }, Step::Food(f)) => {
            let (h, c) = slot_of(slot);
            let pl = s.player_mut(p);
            pl.food[f as usize] -= 1;
            pl.slot_mut(h, c).cached[f as usize] += 1;
            super::note_cache(s, p);
            if left > 1 {
                push(s, PFrame::CacheFromSupply { p, slot, mask, left: left - 1, min: f as u8 });
            }
        }
        (PFrame::CacheFromSupply { .. }, Step::Stop) => {}
        (pf, st) => super::asia::asia_apply(s, pf, st),
    }
}

/// The bonus cards still held aside are discarded (public, Q9).
fn bonus_limbo_discard(s: &mut GameState, p: Seat) {
    s.bonus_discard.0 |= s.bonus_limbo.0;
    s.bonus_limbo = Default::default();
    s.player_mut(p).bonus_seen = Default::default();
}

/// Automatic Oceania frames and decisions with nothing to choose. Returns
/// None if `pf` is not an Oceania frame handled here.
pub(super) fn oceania_settle(s: &mut GameState, pf: PFrame) -> Option<bool> {
    Some(match pf {
        PFrame::GainAllX { p, slot, food, mode, pred } => {
            s.stack.pop();
            gain_all_x(s, p, slot, food, mode, pred);
            true
        }
        PFrame::PredCheck { p, slot, food, before } => {
            s.stack.pop();
            let (h, c) = slot_of(slot);
            if s.player(p).slot(h, c).cached[food as usize] > before {
                predator_succeeded_by(s, p);
            }
            true
        }
        PFrame::ShareAsk { p, food } if !s.feeder_uniform() => {
            s.stack.pop();
            gain_all_x(s, p, NOSLOT, food, AllMode::Share, false);
            true
        }
        pf => return super::asia::asia_settle(s, pf),
    })
}

/// A decision frame with no legal step was popped: finish what was done.
pub(super) fn oceania_empty(s: &mut GameState, pf: PFrame) {
    match pf {
        PFrame::DiscardEach { p, slot, n, per, .. } => discard_each_finish(s, p, slot, n, per),
        PFrame::TuckSelfSeed { p, n, .. } if n > 0 => gain(s, p, Food::Seed, 1),
        PFrame::DrawnChoose { .. } => {
            // Nothing qualifies (Grey Teal) or nothing was drawn: discard them.
            let rest = s.drawn;
            s.drawn = CardSet::EMPTY;
            s.held_public = s.held_public.minus(&rest);
            s.discard_all(rest);
        }
        PFrame::BonusKeepN { p, .. } => bonus_limbo_discard(s, p),
        pf => super::asia::asia_empty(s, pf),
    }
}

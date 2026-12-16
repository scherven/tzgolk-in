//! Rules: the search contract (`node`, `legal_steps`, `apply_step`, chance)
//! and every rule behind it. Rule citations are to the Roxley rulebook
//! (v2018.11) page and section, as in RULES.md.

use crate::data::*;
use crate::describe::{describe, slot_name, tile_name, SEAT_NAME};
use crate::state::*;
use crate::trace::note;
use rand::Rng;

/// One sub-decision. Which frame is on top says what it means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Step {
    /// Act: discard `card`, build industry `ind` on `slot` (empty or overbuilt).
    Build { card: u8, slot: u8, ind: u8 },
    /// Act: Network action, first Link on line `link`.
    /// NetworkMore: the second rail Link.
    Network { link: u8 },
    /// Act: Develop action, first tile. DevelopMore: the second tile.
    /// Gloucester: the Merchant Beer Bonus develop.
    Develop { ind: u8 },
    /// Act / SellMore: sell the tile on `slot` to a Merchant at `mloc`.
    Sell { slot: u8, mloc: u8 },
    Loan,
    Scout,
    Pass,
    /// NetworkMore / DevelopMore / SellMore / Gloucester: finish.
    Stop,
    /// Discard: one card of this kind.
    Discard { card: u8 },
    CoalFrom { slot: u8 },
    IronFrom { slot: u8 },
    /// A Brewery slot, or `MERCHANT_BEER + merchant space`.
    BeerFrom { src: u8 },
    /// Shortfall: sell this Industry tile back for half its cost.
    RemoveTile { slot: u8 },
}

pub const MERCHANT_BEER: u8 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Outcome(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    Decision(u8),
    Chance,
    Terminal,
}

// =================================================================== setup

/// Board Setup and Player Area Setup (p.4-5). Merchant tiles, turn order and
/// the opening deal are chance events still on the stack.
pub fn new_game(cfg: Config) -> GameState {
    let n = cfg.n_players;
    let p0 = Player {
        money: START_MONEY,
        vp: 0,
        inc: START_INCOME_SPACE,
        spent: 0,
        mat: [0; N_IND],
        hand: [0; N_CARD],
        facedown: NONE,
        vp_src: [0; N_VP_SRC],
    };
    let mut s = GameState {
        n,
        era: 0,
        round: 1,
        order: [0, 1, 2, 3],
        turn: 0,
        actions: 0,
        players: [p0; MAX_P],
        slots: [Slot::EMPTY; N_SLOT],
        links: [NONE; N_LINK],
        mtile: [M_NONE; N_MSPACE],
        mbeer: [false; N_MSPACE],
        coal: COAL_START,
        iron: IRON_START,
        deck: DECK[n as usize - 2],
        discards: [0; N_CARD],
        mpool: MERCHANT_TILES[n as usize - 2],
        opool: (1u8 << n) - 1,
        stack: Stack::new(),
        over: false,
    };
    s.stack.push(Frame::StartRound);
    for p in (0..n).rev() {
        s.stack.push(Frame::DealFacedown { p });
        s.stack.push(Frame::Deal { p, n: HAND_SIZE });
    }
    for pos in (0..n).rev() {
        s.stack.push(Frame::SetupOrder { pos });
    }
    for sp in (0..N_MSPACE as u8).rev() {
        if MSPACES[sp as usize].1 <= n {
            s.stack.push(Frame::SetupMerchant { space: sp });
        }
    }
    settle(&mut s);
    s
}

// ================================================================ contract

pub fn node(s: &GameState) -> Node {
    if s.over {
        return Node::Terminal;
    }
    match s.stack.top() {
        Some(Frame::SetupMerchant { .. } | Frame::SetupOrder { .. } | Frame::Deal { .. } | Frame::DealFacedown { .. }) => {
            Node::Chance
        }
        Some(_) => Node::Decision(s.current()),
        None => panic!("empty stack in a live game"),
    }
}

pub fn legal_steps(s: &GameState) -> Vec<Step> {
    let mut out = Vec::new();
    if s.over {
        return out;
    }
    let p = s.current();
    match s.stack.top() {
        Some(Frame::Act) => act_steps(s, p, &mut out),
        Some(Frame::Discard { .. }) => {
            for c in 0..N_CARD as u8 {
                if s.players[p as usize].hand[c as usize] > 0 {
                    out.push(Step::Discard { card: c });
                }
            }
        }
        Some(Frame::Coal { locs, nt, .. }) => {
            for slot in coal_candidates(s, &locs[..nt as usize]) {
                out.push(Step::CoalFrom { slot });
            }
        }
        Some(Frame::Iron { .. }) => {
            for slot in iron_candidates(s) {
                out.push(Step::IronFrom { slot });
            }
        }
        Some(Frame::Beer { tgt, .. }) => {
            for src in beer_candidates(s, p, tgt) {
                out.push(Step::BeerFrom { src });
            }
        }
        Some(Frame::NetworkMore) => {
            network_steps(s, p, true, &mut out);
            out.push(Step::Stop);
        }
        Some(Frame::DevelopMore) => {
            develop_steps(s, p, false, &mut out);
            out.push(Step::Stop);
        }
        Some(Frame::Gloucester) => {
            develop_steps(s, p, true, &mut out);
            out.push(Step::Stop);
        }
        Some(Frame::SellMore) => {
            sell_steps(s, p, &mut out);
            out.push(Step::Stop);
        }
        Some(Frame::Shortfall { p, .. }) => {
            for slot in 0..N_SLOT as u8 {
                if shortfall_removable(s, p, slot as usize) {
                    out.push(Step::RemoveTile { slot });
                }
            }
        }
        _ => {}
    }
    out
}

pub fn apply_step(s: &mut GameState, step: Step) {
    apply_core(s, step);
    settle(s);
}

pub fn chance_outcomes(s: &GameState) -> Vec<(Outcome, f64)> {
    let mut v = Vec::new();
    match s.stack.top() {
        Some(Frame::SetupMerchant { .. }) => {
            let tot: u32 = s.mpool.iter().map(|&x| x as u32).sum();
            for k in 0..N_MKIND as u8 {
                if s.mpool[k as usize] > 0 {
                    v.push((Outcome(k), s.mpool[k as usize] as f64 / tot as f64));
                }
            }
        }
        Some(Frame::SetupOrder { .. }) => {
            let tot = s.opool.count_ones() as f64;
            for p in 0..s.n {
                if s.opool & (1 << p) != 0 {
                    v.push((Outcome(p), 1.0 / tot));
                }
            }
        }
        Some(Frame::Deal { .. } | Frame::DealFacedown { .. }) => {
            let tot = s.deck_size() as f64;
            for c in 0..N_CARD as u8 {
                if s.deck[c as usize] > 0 {
                    v.push((Outcome(c), s.deck[c as usize] as f64 / tot));
                }
            }
        }
        _ => panic!("not a chance node"),
    }
    v
}

pub fn sample_chance<R: Rng>(s: &GameState, rng: &mut R) -> Outcome {
    let os = chance_outcomes(s);
    let mut x: f64 = rng.gen();
    for (o, p) in &os {
        if x < *p {
            return *o;
        }
        x -= p;
    }
    os.last().unwrap().0
}

pub fn apply_chance(s: &mut GameState, o: Outcome) {
    let k = o.0;
    match s.stack.pop() {
        Some(Frame::SetupMerchant { space }) => {
            assert!(s.mpool[k as usize] > 0);
            s.mpool[k as usize] -= 1;
            s.mtile[space as usize] = k;
            // Board Setup 6: beer beside each non-blank Merchant tile.
            s.mbeer[space as usize] = k != M_BLANK;
        }
        Some(Frame::SetupOrder { pos }) => {
            assert!(s.opool & (1 << k) != 0);
            s.order[pos as usize] = k;
            s.opool &= !(1 << k);
        }
        Some(Frame::Deal { p, n }) => {
            draw(s, k);
            s.players[p as usize].hand[k as usize] += 1;
            if n > 1 {
                s.stack.push(Frame::Deal { p, n: n - 1 });
            }
        }
        Some(Frame::DealFacedown { p }) => {
            draw(s, k);
            s.players[p as usize].facedown = k;
        }
        f => panic!("apply_chance on {f:?}"),
    }
    settle(s);
}

fn draw(s: &mut GameState, c: u8) {
    assert!(s.deck[c as usize] > 0, "drew a card not in the deck");
    s.deck[c as usize] -= 1;
}

// ================================================================== settle

/// Resolve automatic frames until a decision, a chance event or the end.
/// A decision with exactly one legal step is taken automatically.
pub fn settle(s: &mut GameState) {
    loop {
        if s.over {
            return;
        }
        let f = s.stack.top().expect("empty stack in a live game");
        match f {
            Frame::SetupMerchant { .. } | Frame::SetupOrder { .. } | Frame::DealFacedown { .. } => return,
            Frame::Deal { n, .. } => {
                if n == 0 || s.deck_size() == 0 {
                    s.stack.pop();
                } else {
                    return;
                }
            }
            Frame::StartRound => {
                s.stack.pop();
                s.turn = 0;
                begin_turn(s);
            }
            Frame::Act => {
                let p = s.current() as usize;
                if s.actions == 0 || s.players[p].hand_size() == 0 {
                    s.stack.pop();
                    end_turn(s);
                } else if !auto_single(s) {
                    return;
                }
            }
            Frame::NextTurn => {
                s.stack.pop();
                if s.turn + 1 < s.n {
                    s.turn += 1;
                    begin_turn(s);
                } else {
                    s.stack.push(Frame::RoundEnd);
                }
            }
            Frame::RoundEnd => {
                s.stack.pop();
                round_end(s);
            }
            Frame::Income { idx } => {
                s.stack.pop();
                pay_income(s, idx);
            }
            Frame::EraCheck => {
                s.stack.pop();
                let empty = s.seats().all(|p| s.players[p as usize].hand_size() == 0);
                if empty && s.deck_size() == 0 {
                    era_end(s);
                } else {
                    s.round += 1;
                    s.stack.push(Frame::StartRound);
                }
            }
            Frame::Coal { locs, nt, n } => {
                if n == 0 {
                    s.stack.pop();
                    continue;
                }
                let c = coal_candidates(s, &locs[..nt as usize]);
                if c.is_empty() {
                    // Consuming Coal 2: the market, which needs a connection
                    // to a Merchant location (checked when the action was legal).
                    debug_assert!(merchant_reachable(&bfs(s, &locs[..nt as usize])));
                    let price = market_buy_price(s.coal, COAL_CAP, COAL_EMPTY_PRICE);
                    let p = s.current();
                    note(|| format!("{} buys 1 coal from the Coal Market for £{price}", SEAT_NAME[p as usize]));
                    pay(s, p, price);
                    s.coal = s.coal.saturating_sub(1);
                    dec_top(s);
                } else if c.len() == 1 {
                    take_cube(s, c[0]);
                    dec_top(s);
                } else {
                    return;
                }
            }
            Frame::Iron { n } => {
                if n == 0 {
                    s.stack.pop();
                    continue;
                }
                let c = iron_candidates(s);
                if c.is_empty() {
                    let price = market_buy_price(s.iron, IRON_CAP, IRON_EMPTY_PRICE);
                    let p = s.current();
                    note(|| format!("{} buys 1 iron from the Iron Market for £{price}", SEAT_NAME[p as usize]));
                    pay(s, p, price);
                    s.iron = s.iron.saturating_sub(1);
                    dec_top(s);
                } else if c.len() == 1 {
                    take_cube(s, c[0]);
                    dec_top(s);
                } else {
                    return;
                }
            }
            Frame::Beer { n, .. } => {
                if n == 0 {
                    s.stack.pop();
                } else if !auto_single(s) {
                    return;
                }
            }
            Frame::FinishBuild { slot, ind, tix } => {
                s.stack.pop();
                finish_build(s, slot, ind, tix);
            }
            Frame::FlipSold { slot } => {
                s.stack.pop();
                flip(s, slot);
            }
            Frame::GainWilds => {
                s.stack.pop();
                let p = s.current() as usize;
                s.players[p].hand[WILD_LOC as usize] += 1;
                s.players[p].hand[WILD_IND as usize] += 1;
            }
            Frame::Discard { n } => {
                if n == 0 {
                    s.stack.pop();
                } else if !auto_single(s) {
                    return;
                }
            }
            Frame::NetworkMore | Frame::DevelopMore | Frame::SellMore | Frame::Gloucester | Frame::Shortfall { .. } => {
                if !auto_single(s) {
                    return;
                }
            }
        }
    }
}

/// Apply the only legal step, if there is exactly one.
fn auto_single(s: &mut GameState) -> bool {
    if crate::trace::manual() {
        return false;
    }
    let ls = legal_steps(s);
    assert!(!ls.is_empty(), "decision with no legal step: {:?}", s.stack.top());
    if ls.len() == 1 {
        note(|| format!("{} (forced): {}", SEAT_NAME[s.current() as usize], describe(s, ls[0])));
        apply_core(s, ls[0]);
        true
    } else {
        false
    }
}

/// Decrement the `n` of the Coal / Iron / Beer / Discard frame on top, popping it at 0.
fn dec_top(s: &mut GameState) {
    let done = match s.stack.top_mut() {
        Some(Frame::Coal { n, .. } | Frame::Iron { n } | Frame::Beer { n, .. } | Frame::Discard { n }) => {
            *n -= 1;
            *n == 0
        }
        f => panic!("dec_top on {f:?}"),
    };
    if done {
        s.stack.pop();
    }
}

// ========================================================== rounds & eras

fn begin_turn(s: &mut GameState) {
    let p = s.order[s.turn as usize] as usize;
    if s.players[p].hand_size() == 0 {
        s.stack.push(Frame::NextTurn);
    } else {
        // Player Turns, exception: 1 action each in the first Canal round.
        s.actions = if s.era == 0 && s.round == 1 { 1 } else { 2 };
        s.stack.push(Frame::Act);
    }
}

/// After your actions, refill your Hand to 8 from the Draw Deck (p.6).
fn end_turn(s: &mut GameState) {
    let p = s.current();
    let need = HAND_SIZE.saturating_sub(s.players[p as usize].hand_size()).min(s.deck_size());
    s.stack.push(Frame::NextTurn);
    if need > 0 {
        s.stack.push(Frame::Deal { p, n: need });
    }
}

/// End of Round (p.6): turn order by money spent, then income.
fn round_end(s: &mut GameState) {
    let n = s.n as usize;
    let mut ord: Vec<u8> = s.order[..n].to_vec();
    // Least spent goes first; ties keep their relative order (stable sort).
    ord.sort_by_key(|&p| s.players[p as usize].spent);
    note(|| {
        let v: Vec<String> = ord.iter().map(|&p| format!("{} (spent £{})", SEAT_NAME[p as usize], s.players[p as usize].spent)).collect();
        format!("End of round: new turn order {}", v.join(", "))
    });
    s.order[..n].copy_from_slice(&ord);
    for p in 0..n {
        s.players[p].spent = 0;
    }
    // Income is not collected at the end of the final round of the game.
    let final_round = s.era == 1 && s.seats().all(|p| s.players[p as usize].hand_size() == 0) && s.deck_size() == 0;
    s.stack.push(Frame::EraCheck);
    if !final_round {
        for idx in (0..s.n).rev() {
            s.stack.push(Frame::Income { idx });
        }
    }
}

/// Take Income (p.6), with the shortfall rule.
fn pay_income(s: &mut GameState, idx: u8) {
    let p = s.order[idx as usize];
    let lvl = s.players[p as usize].income();
    note(|| format!("{} takes income {lvl} (had £{})", SEAT_NAME[p as usize], s.players[p as usize].money));
    let pl = &mut s.players[p as usize];
    if lvl >= 0 {
        pl.money += lvl;
        return;
    }
    let owed = -lvl;
    if pl.money >= owed {
        pl.money -= owed;
    } else if can_raise_money(s, p) {
        s.stack.push(Frame::Shortfall { p, owed: owed as u8 });
    } else {
        lose_vp_for_shortfall(s, p, owed);
    }
}

fn lose_vp_for_shortfall(s: &mut GameState, p: u8, owed: i32) {
    let pl = &mut s.players[p as usize];
    let short = owed - pl.money;
    pl.money = 0;
    let lost = pl.vp.min(short);
    pl.vp -= lost;
    pl.vp_src[VP_OTHER] -= lost as i16;
    note(|| format!("{} is £{short} short and loses up to {short} VP", SEAT_NAME[p as usize]));
}

/// End of Canal & Rail Era (p.7).
fn era_end(s: &mut GameState) {
    score_era(s);
    if s.era == 1 {
        s.over = true;
        return;
    }
    // 3. Remove Obsolete Industries: level 1 tiles leave the board.
    let mut gone = 0;
    for slot in s.slots.iter_mut() {
        if !slot.is_empty() && slot.tile().level == 1 {
            *slot = Slot::EMPTY;
            gone += 1;
        }
    }
    note(|| format!("End of Canal Era: {gone} level I tiles removed, merchant beer reset, deck reshuffled"));
    // 4. Reset Merchant Beer.
    for sp in 0..N_MSPACE {
        if s.mtile[sp] != M_NONE && s.mtile[sp] != M_BLANK {
            s.mbeer[sp] = true;
        }
    }
    // 5. Shuffle all Discard Piles into the Draw Deck. Hands are empty, so
    //    the deck is the whole composition again; wild cards are not in it.
    s.deck = *s.composition();
    s.discards = [0; N_CARD];
    for p in 0..s.n as usize {
        s.players[p].facedown = NONE;
    }
    s.era = 1;
    s.round = 1;
    // 6. Draw New Hands.
    s.stack.push(Frame::StartRound);
    for p in (0..s.n).rev() {
        s.stack.push(Frame::Deal { p, n: HAND_SIZE });
    }
}

/// Link-VP value of a location: merchants show 2; towns sum the link icons
/// of their flipped Industry tiles.
pub fn link_value(s: &GameState, loc: u8) -> i32 {
    if is_merchant(loc) {
        return MERCHANT_LINK_VP as i32;
    }
    let mut v = 0;
    for (i, sl) in s.slots.iter().enumerate() {
        if SLOTS[i].0 == loc && !sl.is_empty() && sl.flipped {
            v += sl.tile().link as i32;
        }
    }
    v
}

/// Scoring steps 1-2: Links (removed as scored), then flipped Industry tiles.
pub fn score_era(s: &mut GameState) {
    let vals: Vec<i32> = (0..N_LOC as u8).map(|l| link_value(s, l)).collect();
    for l in 0..N_LINK {
        let o = s.links[l];
        if o != NONE {
            let pts: i32 = line_locs(l as u8).iter().map(|&x| vals[x as usize]).sum();
            note(|| format!("  {} link {}: {pts} VP", SEAT_NAME[o as usize], crate::describe::line_name(l as u8)));
            s.players[o as usize].vp += pts;
            s.players[o as usize].vp_src[VP_LINKS] += pts as i16;
            s.links[l] = NONE;
        }
    }
    for sl in s.slots.iter() {
        if !sl.is_empty() && sl.flipped {
            note(|| format!("  {} {}: {} VP", SEAT_NAME[sl.owner as usize], tile_name(sl.ind, sl.tix), sl.tile().vp));
            s.players[sl.owner as usize].vp += sl.tile().vp as i32;
            s.players[sl.owner as usize].vp_src[sl.ind as usize] += sl.tile().vp as i16;
        }
    }
}

// ================================================================= helpers

fn pay(s: &mut GameState, p: u8, amt: i32) {
    let pl = &mut s.players[p as usize];
    pl.money -= amt;
    pl.spent += amt;
    debug_assert!(pl.money >= 0, "paid more than seat {p} had");
}

fn advance_income(s: &mut GameState, p: u8, spaces: u8) {
    let pl = &mut s.players[p as usize];
    pl.inc = (pl.inc as u16 + spaces as u16).min(MAX_INCOME_SPACE as u16) as u8;
}

/// Flip a tile and advance its owner's Income Marker (p.8).
fn flip(s: &mut GameState, slot: u8) {
    let sl = &mut s.slots[slot as usize];
    debug_assert!(!sl.is_empty() && !sl.flipped);
    sl.flipped = true;
    let (owner, inc) = (sl.owner, sl.tile().income);
    let name = tile_name(sl.ind, sl.tix);
    advance_income(s, owner, inc);
    note(|| format!("{}'s {name} at {} flips: income +{inc} spaces -> {}", SEAT_NAME[owner as usize], slot_name(slot), s.players[owner as usize].income()));
}

/// Remove one resource from a tile; the last one flips it.
fn take_cube(s: &mut GameState, slot: u8) {
    let sl = &mut s.slots[slot as usize];
    assert!(sl.cubes > 0 && !sl.flipped);
    sl.cubes -= 1;
    let left = sl.cubes;
    note(|| format!("1 {} taken from {}'s {} at {} ({left} left)", ["", "coal", "iron", "", "", "beer"][sl.ind as usize], SEAT_NAME[sl.owner as usize], tile_name(sl.ind, sl.tix), slot_name(slot)));
    if sl.cubes == 0 {
        flip(s, slot);
    }
}

fn discard_card(s: &mut GameState, p: u8, card: u8) {
    let pl = &mut s.players[p as usize];
    assert!(pl.hand[card as usize] > 0, "seat {p} has no {}", card_name(card));
    pl.hand[card as usize] -= 1;
    // Wild cards go back to their draw areas, not the Discard Pile.
    if !is_wild(card) {
        s.discards[card as usize] += 1;
    }
}

/// Link distances (number of Link tiles) from `src` over all built Links.
pub fn bfs(s: &GameState, src: &[u8]) -> [u8; N_LOC] {
    let mut d = [255u8; N_LOC];
    let mut q = [0u8; N_LOC];
    let (mut h, mut t) = (0, 0);
    for &x in src {
        if d[x as usize] == 255 {
            d[x as usize] = 0;
            q[t] = x;
            t += 1;
        }
    }
    while h < t {
        let u = q[h];
        h += 1;
        for l in 0..N_LINK {
            if s.links[l] == NONE {
                continue;
            }
            let ls = line_locs(l as u8);
            if !ls.contains(&u) {
                continue;
            }
            for &v in ls {
                if d[v as usize] == 255 {
                    d[v as usize] = d[u as usize] + 1;
                    q[t] = v;
                    t += 1;
                }
            }
        }
    }
    d
}

pub fn merchant_reachable(d: &[u8; N_LOC]) -> bool {
    (FIRST_MERCHANT..N_LOC as u8).any(|m| d[m as usize] != 255)
}

/// Your network (p.8): locations with your Industry tiles or adjacent to your Links.
pub fn network(s: &GameState, p: u8) -> [bool; N_LOC] {
    let mut net = [false; N_LOC];
    for (i, sl) in s.slots.iter().enumerate() {
        if sl.owner == p {
            net[SLOTS[i].0 as usize] = true;
        }
    }
    for l in 0..N_LINK {
        if s.links[l] == p {
            for &x in line_locs(l as u8) {
                net[x as usize] = true;
            }
        }
    }
    net
}

pub fn has_industry(s: &GameState, p: u8) -> bool {
    s.slots.iter().any(|sl| sl.owner == p)
}

/// Shortfall: `p` owns `slot` and removing it raises money (half its cost,
/// rounded down, is above £0). Ruling 13: £0 tiles (Pottery II / IV) are
/// never removed for a shortfall.
pub fn shortfall_removable(s: &GameState, p: u8, slot: usize) -> bool {
    let sl = &s.slots[slot];
    sl.owner == p && sl.tile().cost / 2 > 0
}

fn can_raise_money(s: &GameState, p: u8) -> bool {
    (0..N_SLOT).any(|i| shortfall_removable(s, p, i))
}

/// Industry or Link tiles on the board (the "no tiles" build/network exceptions).
pub fn has_any_tile(s: &GameState, p: u8) -> bool {
    has_industry(s, p) || s.links.iter().any(|&o| o == p)
}

/// Unflipped tiles of `ind` with cubes, optionally ignoring one slot.
fn resource_slots(s: &GameState, ind: u8) -> impl Iterator<Item = (u8, &Slot)> {
    s.slots
        .iter()
        .enumerate()
        .filter(move |(_, sl)| !sl.is_empty() && sl.ind == ind && !sl.flipped && sl.cubes > 0)
        .map(|(i, sl)| (i as u8, sl))
}

/// Closest connected Coal Mines with coal (Consuming Coal 1). Empty = market.
pub fn coal_candidates(s: &GameState, locs: &[u8]) -> Vec<u8> {
    let d = bfs(s, locs);
    let mut best = 255u8;
    let mut out = Vec::new();
    for (i, _) in resource_slots(s, COAL) {
        let dist = d[slot_loc(i) as usize];
        if dist == 255 {
            continue;
        }
        if dist < best {
            best = dist;
            out.clear();
        }
        if dist == best {
            out.push(i);
        }
    }
    out
}

/// Any unflipped Iron Works with iron (Consuming Iron 1). Empty = market.
pub fn iron_candidates(s: &GameState) -> Vec<u8> {
    resource_slots(s, IRON).map(|(i, _)| i).collect()
}

/// Beer sources for a sale or a second rail Link (Consuming Beer 1-3).
pub fn beer_candidates(s: &GameState, p: u8, tgt: BeerFor) -> Vec<u8> {
    let d = match tgt {
        BeerFor::Sell { slot, .. } => bfs(s, &[slot_loc(slot)]),
        BeerFor::Rail { link } => bfs(s, line_locs(link)),
    };
    let mut out = Vec::new();
    for (i, sl) in resource_slots(s, BREWERY) {
        if sl.owner == p || d[slot_loc(i) as usize] != 255 {
            out.push(i);
        }
    }
    if let BeerFor::Sell { slot, mloc, mused: false } = tgt {
        if let Some(sp) = merchant_beer_space(s, mloc, s.slots[slot as usize].ind) {
            out.push(MERCHANT_BEER + sp);
        }
    }
    out
}

/// A merchant space at `mloc` that buys `ind` and still has its beer.
fn merchant_beer_space(s: &GameState, mloc: u8, ind: u8) -> Option<u8> {
    (0..N_MSPACE as u8).find(|&sp| {
        MSPACES[sp as usize].0 == mloc && s.mbeer[sp as usize] && merchant_buys(s.mtile[sp as usize], ind)
    })
}

fn market_cost(count: u8, r: u8, cap: u8, empty: i32) -> i32 {
    let mut c = count;
    let mut sum = 0;
    for _ in 0..r {
        sum += market_buy_price(c, cap, empty);
        c = c.saturating_sub(1);
    }
    sum
}

/// Money needed for `n` coal at a place with distances `d` (None: impossible).
/// `skip` is a slot whose cubes don't count (the tile being overbuilt).
fn coal_cost(s: &GameState, d: &[u8; N_LOC], n: u8, skip: u8) -> Option<i32> {
    if n == 0 {
        return Some(0);
    }
    let avail: u32 = resource_slots(s, COAL)
        .filter(|(i, _)| *i != skip && d[slot_loc(*i) as usize] != 255)
        .map(|(_, sl)| sl.cubes as u32)
        .sum();
    let r = n.saturating_sub(avail.min(255) as u8);
    if r == 0 {
        return Some(0);
    }
    if !merchant_reachable(d) {
        return None;
    }
    Some(market_cost(s.coal, r, COAL_CAP, COAL_EMPTY_PRICE))
}

fn iron_cost(s: &GameState, n: u8, skip: u8) -> i32 {
    let avail: u32 = resource_slots(s, IRON).filter(|(i, _)| *i != skip).map(|(_, sl)| sl.cubes as u32).sum();
    let r = n.saturating_sub(avail.min(255) as u8);
    market_cost(s.iron, r, IRON_CAP, IRON_EMPTY_PRICE)
}

fn own_beer(s: &GameState, p: u8) -> u32 {
    resource_slots(s, BREWERY).filter(|(_, sl)| sl.owner == p).map(|(_, sl)| sl.cubes as u32).sum()
}

fn other_beer_connected(s: &GameState, p: u8, d: &[u8; N_LOC]) -> u32 {
    resource_slots(s, BREWERY)
        .filter(|(i, sl)| sl.owner != p && d[slot_loc(*i) as usize] != 255)
        .map(|(_, sl)| sl.cubes as u32)
        .sum()
}

/// No cubes of this resource anywhere on the board, market included (Overbuilding).
fn resource_exhausted(s: &GameState, ind: u8) -> bool {
    let market = if ind == COAL { s.coal } else { s.iron };
    market == 0 && resource_slots(s, ind).next().is_none()
}

// ============================================================ legal actions

fn act_steps(s: &GameState, p: u8, out: &mut Vec<Step>) {
    build_steps(s, p, out);
    network_steps(s, p, false, out);
    develop_steps(s, p, false, out);
    sell_steps(s, p, out);
    let pl = &s.players[p as usize];
    // Loan: can't take income below -10.
    if pl.income() - 3 >= -10 {
        out.push(Step::Loan);
    }
    // Scout: 3 cards, and no Wild card already in hand.
    if !pl.has_wild() && pl.hand_size() >= 3 {
        out.push(Step::Scout);
    }
    out.push(Step::Pass);
}

/// Whether `card` permits building `ind` at `loc` (Build Action 1, Farm Breweries,
/// Building If You Have No Tiles on the Board).
fn card_allows(card: u8, loc: u8, ind: u8, net: &[bool; N_LOC], any_tile: bool) -> bool {
    if card < N_TOWN as u8 {
        loc == card
    } else if card == WILD_LOC {
        (loc as usize) < N_TOWN
    } else {
        card_industries(card) & (1 << ind) != 0 && loc < FIRST_MERCHANT && (net[loc as usize] || !any_tile)
    }
}

/// Everything about building `ind` on `slot` except the card.
pub fn build_ok(s: &GameState, p: u8, slot: u8, ind: u8, dist: &mut [Option<[u8; N_LOC]>; N_LOC]) -> bool {
    let pl = &s.players[p as usize];
    let Some(tix) = pl.next_tile(ind) else { return false };
    let t = tile(ind, tix);
    if (s.era == 0 && !t.canal) || (s.era == 1 && !t.rail) {
        return false;
    }
    if slot_mask(slot) & (1 << ind) == 0 {
        return false;
    }
    let loc = slot_loc(slot);
    let sl = s.slots[slot as usize];
    let mut skip = NONE;
    if sl.is_empty() {
        // Build Action 2: a space showing only this icon, if one is free.
        if slot_mask(slot) != 1 << ind {
            let single_free = (0..N_SLOT as u8)
                .any(|o| o != slot && slot_loc(o) == loc && slot_mask(o) == 1 << ind && s.slots[o as usize].is_empty());
            if single_free {
                return false;
            }
        }
    } else {
        // Overbuilding (p.10).
        if sl.ind != ind || t.level <= sl.tile().level {
            return false;
        }
        if sl.owner != p && (!(ind == COAL || ind == IRON) || !resource_exhausted(s, ind)) {
            return false;
        }
        skip = slot;
    }
    // Canal Era Building: at most 1 of your tiles per location.
    if s.era == 0 && (0..N_SLOT as u8).any(|o| o != slot && slot_loc(o) == loc && s.slots[o as usize].owner == p) {
        return false;
    }
    let d = dist[loc as usize].get_or_insert_with(|| bfs(s, &[loc]));
    let Some(coal) = coal_cost(s, d, t.coal, skip) else { return false };
    let iron = iron_cost(s, t.iron, skip);
    pl.money >= t.cost as i32 + coal + iron
}

fn build_steps(s: &GameState, p: u8, out: &mut Vec<Step>) {
    let pl = &s.players[p as usize];
    let net = network(s, p);
    let any = has_any_tile(s, p);
    let mut dist: [Option<[u8; N_LOC]>; N_LOC] = [None; N_LOC];
    let mut ok = [[false; N_IND]; N_SLOT];
    for slot in 0..N_SLOT as u8 {
        for ind in 0..N_IND as u8 {
            ok[slot as usize][ind as usize] = build_ok(s, p, slot, ind, &mut dist);
        }
    }
    for card in 0..N_CARD as u8 {
        if pl.hand[card as usize] == 0 {
            continue;
        }
        for slot in 0..N_SLOT as u8 {
            for ind in 0..N_IND as u8 {
                if ok[slot as usize][ind as usize] && card_allows(card, slot_loc(slot), ind, &net, any) {
                    out.push(Step::Build { card, slot, ind });
                }
            }
        }
    }
}

/// Network action (p.11). `second`: the second rail Link of the same action.
fn network_steps(s: &GameState, p: u8, second: bool, out: &mut Vec<Step>) {
    let pl = &s.players[p as usize];
    let net = network(s, p);
    let any = has_any_tile(s, p);
    // Each player has 14 Link tiles (p.1 Components); none left, no Network.
    if s.links.iter().filter(|&&o| o == p).count() >= LINK_TILES {
        return;
    }
    for l in 0..N_LINK as u8 {
        if s.links[l as usize] != NONE {
            continue;
        }
        let line = &LINES[l as usize];
        let locs = line_locs(l);
        if !(!any || locs.iter().any(|&x| net[x as usize])) {
            continue;
        }
        if s.era == 0 {
            if line.canal && !second && pl.money >= CANAL_LINK_COST {
                out.push(Step::Network { link: l });
            }
            continue;
        }
        if !line.rail {
            continue;
        }
        // The Link must be connected to coal after it is placed.
        let mut t = *s;
        t.links[l as usize] = p;
        let d = bfs(&t, locs);
        let Some(coal) = coal_cost(&t, &d, 1, NONE) else { continue };
        let base = if second { RAIL_SECOND_COST } else { RAIL_LINK_COST };
        if pl.money < base + coal {
            continue;
        }
        // Two rail Links: 1 beer from a Brewery (yours, or a connected one).
        if second && own_beer(s, p) + other_beer_connected(s, p, &d) == 0 {
            continue;
        }
        out.push(Step::Network { link: l });
    }
}

/// Develop (p.11), or Gloucester's free develop (`free`: no iron).
fn develop_steps(s: &GameState, p: u8, free: bool, out: &mut Vec<Step>) {
    let pl = &s.players[p as usize];
    let iron = if free { 0 } else { iron_cost(s, 1, NONE) };
    for ind in 0..N_IND as u8 {
        if let Some(tix) = pl.next_tile(ind) {
            if tile(ind, tix).dev && pl.money >= iron {
                out.push(Step::Develop { ind });
            }
        }
    }
}

/// Why seat `p` couldn't sell the tile in `slot` now, for analysis:
/// 0 = it could (a linked Merchant buys it and there is enough beer),
/// 1 = no linked Merchant buys it, 2 = a linked Merchant buys it but the beer
/// is short. Same tests as `sell_steps`, ignoring whose turn it is.
pub fn sell_blocker(s: &GameState, p: u8, slot: u8) -> u8 {
    let sl = s.slots[slot as usize];
    let d = bfs(s, &[slot_loc(slot)]);
    let need = sl.tile().beer as u32;
    let have = own_beer(s, p) + other_beer_connected(s, p, &d);
    let mut linked = false;
    for mloc in FIRST_MERCHANT..N_LOC as u8 {
        if d[mloc as usize] == 255 || !(0..N_MSPACE).any(|sp| MSPACES[sp].0 == mloc && merchant_buys(s.mtile[sp], sl.ind)) {
            continue;
        }
        linked = true;
        let mb = (need > 0 && merchant_beer_space(s, mloc, sl.ind).is_some()) as u32;
        if have + mb >= need {
            return 0;
        }
    }
    if linked { 2 } else { 1 }
}

/// Sell (p.10): one unflipped Cotton/Manufacturer/Pottery tile to a connected
/// Merchant that buys it, with the beer it needs.
fn sell_steps(s: &GameState, p: u8, out: &mut Vec<Step>) {
    let own = own_beer(s, p);
    for slot in 0..N_SLOT as u8 {
        let sl = s.slots[slot as usize];
        if sl.owner != p || sl.flipped || !is_sellable(sl.ind) {
            continue;
        }
        let d = bfs(s, &[slot_loc(slot)]);
        let need = sl.tile().beer as u32;
        let other = other_beer_connected(s, p, &d);
        for mloc in FIRST_MERCHANT..N_LOC as u8 {
            if d[mloc as usize] == 255 {
                continue;
            }
            let buys = (0..N_MSPACE).any(|sp| MSPACES[sp].0 == mloc && merchant_buys(s.mtile[sp], sl.ind));
            if !buys {
                continue;
            }
            let mb = (need > 0 && merchant_beer_space(s, mloc, sl.ind).is_some()) as u32;
            if own + other + mb >= need {
                out.push(Step::Sell { slot, mloc });
            }
        }
    }
}

// ==================================================================== apply

fn apply_core(s: &mut GameState, step: Step) {
    let top = s.stack.top().expect("apply on empty stack");
    let p = s.current();
    match (top, step) {
        (Frame::Act, _) => {
            s.actions -= 1;
            apply_action(s, p, step);
        }
        (Frame::Discard { .. }, Step::Discard { card }) => {
            discard_card(s, p, card);
            dec_top(s);
        }
        (Frame::Coal { .. }, Step::CoalFrom { slot }) => {
            take_cube(s, slot);
            dec_top(s);
        }
        (Frame::Iron { .. }, Step::IronFrom { slot }) => {
            take_cube(s, slot);
            dec_top(s);
        }
        (Frame::Beer { tgt, .. }, Step::BeerFrom { src }) => {
            if src >= MERCHANT_BEER {
                let sp = src - MERCHANT_BEER;
                s.mbeer[sp as usize] = false;
                if let Some(Frame::Beer { tgt: BeerFor::Sell { mused, .. }, .. }) = s.stack.top_mut() {
                    *mused = true;
                }
                dec_top(s);
                let ind = match tgt {
                    BeerFor::Sell { slot, .. } => s.slots[slot as usize].ind,
                    BeerFor::Rail { .. } => unreachable!("merchant beer for a rail link"),
                };
                merchant_bonus_apply(s, p, MSPACES[sp as usize].0, ind);
            } else {
                take_cube(s, src);
                dec_top(s);
            }
        }
        (Frame::NetworkMore, Step::Network { link }) => {
            s.stack.pop();
            s.links[link as usize] = p;
            pay(s, p, RAIL_SECOND_COST);
            s.stack.push(Frame::Beer { tgt: BeerFor::Rail { link }, n: 1 });
            push_coal(s, line_locs(link), 1);
        }
        (Frame::DevelopMore, Step::Develop { ind }) => {
            s.stack.pop();
            develop_one(s, p, ind, true);
        }
        (Frame::Gloucester, Step::Develop { ind }) => {
            s.stack.pop();
            develop_one(s, p, ind, false);
        }
        (Frame::SellMore, Step::Sell { slot, mloc }) => push_sale(s, slot, mloc),
        (Frame::NetworkMore | Frame::DevelopMore | Frame::SellMore | Frame::Gloucester, Step::Stop) => {
            s.stack.pop();
        }
        (Frame::Shortfall { p, owed }, Step::RemoveTile { slot }) => {
            let sl = s.slots[slot as usize];
            assert_eq!(sl.owner, p);
            s.slots[slot as usize] = Slot::EMPTY;
            s.players[p as usize].money += sl.tile().cost as i32 / 2;
            note(|| format!("{} removes {} for £{} (now £{}, owes £{owed})", SEAT_NAME[p as usize], tile_name(sl.ind, sl.tix), sl.tile().cost / 2, s.players[p as usize].money));
            let pl = &mut s.players[p as usize];
            if pl.money >= owed as i32 {
                pl.money -= owed as i32;
                s.stack.pop();
            } else if !can_raise_money(s, p) {
                s.stack.pop();
                lose_vp_for_shortfall(s, p, owed as i32);
            }
        }
        (f, st) => panic!("step {st:?} is not legal on frame {f:?}"),
    }
}

fn apply_action(s: &mut GameState, p: u8, step: Step) {
    match step {
        Step::Build { card, slot, ind } => {
            discard_card(s, p, card);
            let tix = s.players[p as usize].mat[ind as usize];
            s.players[p as usize].mat[ind as usize] += 1;
            let t = tile(ind, tix);
            pay(s, p, t.cost as i32);
            // An overbuilt tile goes back to the box with anything on it.
            if !s.slots[slot as usize].is_empty() {
                let old = s.slots[slot as usize];
                note(|| format!("{}'s {} is overbuilt and leaves the game", SEAT_NAME[old.owner as usize], tile_name(old.ind, old.tix)));
            }
            s.slots[slot as usize] = Slot::EMPTY;
            s.stack.push(Frame::FinishBuild { slot, ind, tix });
            if t.iron > 0 {
                s.stack.push(Frame::Iron { n: t.iron });
            }
            if t.coal > 0 {
                push_coal(s, &[slot_loc(slot)], t.coal);
            }
        }
        Step::Network { link } => {
            s.stack.push(Frame::Discard { n: 1 });
            s.links[link as usize] = p;
            if s.era == 0 {
                pay(s, p, CANAL_LINK_COST);
            } else {
                pay(s, p, RAIL_LINK_COST);
                s.stack.push(Frame::NetworkMore);
                push_coal(s, line_locs(link), 1);
            }
        }
        Step::Develop { ind } => {
            s.stack.push(Frame::Discard { n: 1 });
            s.stack.push(Frame::DevelopMore);
            develop_one(s, p, ind, true);
        }
        Step::Sell { slot, mloc } => {
            s.stack.push(Frame::Discard { n: 1 });
            s.stack.push(Frame::SellMore);
            push_sale(s, slot, mloc);
        }
        Step::Loan => {
            s.stack.push(Frame::Discard { n: 1 });
            let pl = &mut s.players[p as usize];
            pl.money += LOAN;
            pl.inc = top_space(pl.income() - 3);
        }
        Step::Scout => {
            s.stack.push(Frame::GainWilds);
            s.stack.push(Frame::Discard { n: 3 });
        }
        Step::Pass => s.stack.push(Frame::Discard { n: 1 }),
        st => panic!("{st:?} is not an action"),
    }
}

fn push_coal(s: &mut GameState, locs: &[u8], n: u8) {
    let mut a = [NONE; 3];
    a[..locs.len()].copy_from_slice(locs);
    s.stack.push(Frame::Coal { locs: a, nt: locs.len() as u8, n });
}

fn develop_one(s: &mut GameState, p: u8, ind: u8, with_iron: bool) {
    let pl = &mut s.players[p as usize];
    let tix = pl.next_tile(ind).expect("develop from an empty stack");
    assert!(tile(ind, tix).dev, "lightbulb Pottery can't be developed");
    pl.mat[ind as usize] += 1;
    if with_iron {
        s.stack.push(Frame::Iron { n: 1 });
    }
}

fn push_sale(s: &mut GameState, slot: u8, mloc: u8) {
    s.stack.push(Frame::FlipSold { slot });
    let need = s.slots[slot as usize].tile().beer;
    if need > 0 {
        s.stack.push(Frame::Beer { tgt: BeerFor::Sell { slot, mloc, mused: false }, n: need });
    }
}

fn merchant_bonus_apply(s: &mut GameState, p: u8, mloc: u8, ind: u8) {
    note(|| format!("{} takes the merchant beer at {}: {:?}", SEAT_NAME[p as usize], LOC_NAME[mloc as usize], merchant_bonus(mloc)));
    match merchant_bonus(mloc) {
        Bonus::Develop => s.stack.push(Frame::Gloucester),
        Bonus::Income(k) => advance_income(s, p, k),
        Bonus::Vp(k) => {
            s.players[p as usize].vp += k as i32;
            s.players[p as usize].vp_src[ind as usize] += k as i16;
        }
        Bonus::Money(k) => s.players[p as usize].money += k as i32,
    }
}

/// Build Action 4 and Moving Coal and Iron to the Market (p.9).
fn finish_build(s: &mut GameState, slot: u8, ind: u8, tix: u8) {
    let p = s.current();
    let t = tile(ind, tix);
    let cubes = match ind {
        COAL | IRON => t.cubes,
        BREWERY => brewery_beer(s.era),
        _ => 0,
    };
    s.slots[slot as usize] = Slot { owner: p, ind, tix, flipped: false, cubes };
    let to_market = match ind {
        COAL => merchant_reachable(&bfs(s, &[slot_loc(slot)])),
        IRON => true,
        _ => false,
    };
    if to_market {
        loop {
            let sl = s.slots[slot as usize];
            let (count, cap) = if ind == COAL { (s.coal, COAL_CAP) } else { (s.iron, IRON_CAP) };
            if sl.cubes == 0 || count >= cap {
                break;
            }
            let price = market_sell_price(count, cap);
            note(|| format!("{} moves 1 {} to the market for £{price}", SEAT_NAME[p as usize], if ind == COAL { "coal" } else { "iron" }));
            s.players[p as usize].money += price;
            if ind == COAL {
                s.coal += 1;
            } else {
                s.iron += 1;
            }
            take_cube(s, slot);
        }
    }
}

// =================================================================== result

/// Final VPs.
pub fn scores(s: &GameState) -> Vec<i32> {
    s.seats().map(|p| s.players[p as usize].vp).collect()
}

/// Winning the Game (p.7): most VPs; ties by income level, then money.
/// Returns every seat sharing the best (vp, income, money).
pub fn winners(s: &GameState) -> Vec<u8> {
    let key = |p: u8| {
        let pl = &s.players[p as usize];
        (pl.vp, pl.income(), pl.money)
    };
    let best = s.seats().map(key).max().unwrap();
    s.seats().filter(|&p| key(p) == best).collect()
}

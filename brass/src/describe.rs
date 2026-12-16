//! Human-readable text for steps and states (for checking the rules by eye).

use crate::data::*;
use crate::engine::{self, Step, MERCHANT_BEER};
use crate::state::*;

pub const SEAT_NAME: [&str; MAX_P] = ["Red", "Yellow", "Purple", "White"];

pub fn slot_name(slot: u8) -> String {
    let loc = slot_loc(slot);
    let idx = (0..slot).filter(|&o| slot_loc(o) == loc).count();
    let icons: Vec<&str> = (0..N_IND as u8).filter(|&i| slot_mask(slot) & (1 << i) != 0).map(|i| IND_SHORT[i as usize]).collect();
    format!("{} #{} [{}]", LOC_NAME[loc as usize], idx + 1, icons.join("/"))
}

pub fn line_name(l: u8) -> String {
    let names: Vec<&str> = line_locs(l).iter().map(|&x| LOC_NAME[x as usize]).collect();
    names.join(" - ")
}

pub fn tile_name(ind: u8, tix: u8) -> String {
    format!("{} {}", IND_NAME[ind as usize], roman(tile(ind, tix).level))
}

pub fn roman(n: u8) -> &'static str {
    ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII"][n as usize]
}

fn slot_tile(s: &GameState, slot: u8) -> String {
    let sl = s.slots[slot as usize];
    if sl.is_empty() {
        "empty".into()
    } else {
        format!("{}'s {}", SEAT_NAME[sl.owner as usize], tile_name(sl.ind, sl.tix))
    }
}

/// Describe `step` as taken in state `s` (before it is applied).
pub fn describe(s: &GameState, step: Step) -> String {
    let p = s.current();
    let pl = &s.players[p as usize];
    match step {
        Step::Build { card, slot, ind } => {
            let tix = pl.mat[ind as usize];
            let t = tile(ind, tix);
            let over = if s.slots[slot as usize].is_empty() {
                String::new()
            } else {
                format!(" (overbuilding {})", slot_tile(s, slot))
            };
            let mut res = Vec::new();
            if t.coal > 0 {
                res.push(format!("{} coal", t.coal));
            }
            if t.iron > 0 {
                res.push(format!("{} iron", t.iron));
            }
            let res = if res.is_empty() { String::new() } else { format!(" + {}", res.join(" + ")) };
            format!("Build {} on {}{} with {} (£{}{})", tile_name(ind, tix), slot_name(slot), over, card_name(card), t.cost, res)
        }
        Step::Network { link } => {
            let more = matches!(s.stack.top(), Some(Frame::NetworkMore));
            let kind = if s.era == 0 { "canal" } else { "rail" };
            if more {
                format!("Second rail link {} (£10 + 1 coal + 1 beer)", line_name(link))
            } else {
                let cost = if s.era == 0 { "£3" } else { "£5 + 1 coal" };
                format!("Network: {kind} link {} ({cost})", line_name(link))
            }
        }
        Step::Develop { ind } => {
            let tix = pl.mat[ind as usize];
            match s.stack.top() {
                Some(Frame::Gloucester) => format!("Gloucester bonus: develop away {}", tile_name(ind, tix)),
                Some(Frame::DevelopMore) => format!("Also develop away {} (1 iron)", tile_name(ind, tix)),
                _ => format!("Develop away {} (1 iron)", tile_name(ind, tix)),
            }
        }
        Step::Sell { slot, mloc } => {
            let t = s.slots[slot as usize].tile();
            format!("Sell {} at {} to {} ({} beer)", tile_name(s.slots[slot as usize].ind, s.slots[slot as usize].tix), slot_name(slot), LOC_NAME[mloc as usize], t.beer)
        }
        Step::Loan => format!("Loan: +£30, income {} -> {}", pl.income(), pl.income() - 3),
        Step::Scout => "Scout: discard 3, take both Wild cards".into(),
        Step::Pass => "Pass".into(),
        Step::Stop => "Stop".into(),
        Step::Discard { card } => format!("Discard {}", card_name(card)),
        Step::CoalFrom { slot } => format!("Take coal from {} at {}", slot_tile(s, slot), slot_name(slot)),
        Step::IronFrom { slot } => format!("Take iron from {} at {}", slot_tile(s, slot), slot_name(slot)),
        Step::BeerFrom { src } => {
            if src >= MERCHANT_BEER {
                let loc = MSPACES[(src - MERCHANT_BEER) as usize].0;
                format!("Take the merchant beer at {} (bonus: {:?})", LOC_NAME[loc as usize], merchant_bonus(loc))
            } else {
                format!("Take beer from {} at {}", slot_tile(s, src), slot_name(src))
            }
        }
        Step::RemoveTile { slot } => {
            let sl = s.slots[slot as usize];
            format!("Shortfall: remove {} at {} for £{}", tile_name(sl.ind, sl.tix), slot_name(slot), sl.tile().cost / 2)
        }
    }
}

/// A text picture of the whole public state (plus hands).
pub fn render(s: &GameState) -> String {
    let mut o = String::new();
    let era = if s.era == 0 { "Canal" } else { "Rail" };
    o += &format!(
        "== {era} Era, round {} | coal market {}/14 (next £{}) | iron market {}/10 (next £{}) | deck {}\n",
        s.round,
        s.coal,
        market_buy_price(s.coal, COAL_CAP, COAL_EMPTY_PRICE),
        s.iron,
        market_buy_price(s.iron, IRON_CAP, IRON_EMPTY_PRICE),
        s.deck_size()
    );
    let ord: Vec<&str> = s.order[..s.n as usize].iter().map(|&p| SEAT_NAME[p as usize]).collect();
    o += &format!("Turn order: {}\n", ord.join(", "));
    for p in 0..s.n {
        let pl = &s.players[p as usize];
        let mut hand = Vec::new();
        for c in 0..N_CARD as u8 {
            for _ in 0..pl.hand[c as usize] {
                hand.push(card_name(c));
            }
        }
        let mat: Vec<String> = (0..N_IND as u8)
            .map(|i| match pl.next_tile(i) {
                Some(t) => format!("{} {}({} left)", IND_SHORT[i as usize], roman(tile(i, t).level), MAT[i as usize].len() - t as usize),
                None => format!("{} -", IND_SHORT[i as usize]),
            })
            .collect();
        o += &format!(
            "{:<6} £{:<3} income {:>3} (space {:>2}) VP {:>3} spent £{:<3} | mat: {}\n        hand: {}\n",
            SEAT_NAME[p as usize],
            pl.money,
            pl.income(),
            pl.inc,
            pl.vp,
            pl.spent,
            mat.join(", "),
            hand.join(", ")
        );
    }
    o += "Board:\n";
    for loc in 0..N_LOC as u8 {
        let slots: Vec<u8> = (0..N_SLOT as u8).filter(|&i| slot_loc(i) == loc).collect();
        let mut parts = Vec::new();
        for &i in &slots {
            let sl = s.slots[i as usize];
            if sl.is_empty() {
                continue;
            }
            let st = if sl.flipped {
                "flipped".to_string()
            } else if is_resource(sl.ind) {
                format!("{} left", sl.cubes)
            } else {
                "unsold".into()
            };
            parts.push(format!("{} {} ({st})", SEAT_NAME[sl.owner as usize], tile_name(sl.ind, sl.tix)));
        }
        if is_merchant(loc) {
            for sp in 0..N_MSPACE {
                if MSPACES[sp].0 == loc && s.mtile[sp] != M_NONE {
                    parts.push(format!("[{}{}]", MKIND_NAME[s.mtile[sp] as usize], if s.mbeer[sp] { " +beer" } else { "" }));
                }
            }
        }
        if !parts.is_empty() {
            o += &format!("  {:<28} {}\n", LOC_NAME[loc as usize], parts.join("; "));
        }
    }
    let links: Vec<String> = (0..N_LINK as u8)
        .filter(|&l| s.links[l as usize] != NONE)
        .map(|l| format!("{} {}", SEAT_NAME[s.links[l as usize] as usize], line_name(l)))
        .collect();
    if !links.is_empty() {
        o += &format!("Links: {}\n", links.join("; "));
    }
    if s.over {
        let w: Vec<&str> = engine::winners(s).iter().map(|&p| SEAT_NAME[p as usize]).collect();
        o += &format!("GAME OVER. Winner: {}\n", w.join(" & "));
    }
    o
}

//! The fixed action table: every engine `Step` <-> one id in `0..N_ACTIONS`.
//!
//! Build is keyed by (slot, industry, card class). The class pins down the
//! card exactly: a location card must be the slot's town, and an industry
//! card is the one for that industry, so no engine change is needed.
//! Network / Develop / Sell ids are shared by the main action and its
//! "more" sub-decision; the observation says which frame is on top.

use brass::data::*;
use brass::engine::{Step, MERCHANT_BEER};

pub const CLASS_LOC: u16 = 0;
pub const CLASS_IND: u16 = 1;
pub const CLASS_WILD_LOC: u16 = 2;
pub const CLASS_WILD_IND: u16 = 3;

pub const BUILD: u16 = 0;
pub const NETWORK: u16 = BUILD + (N_SLOT * N_IND * 4) as u16;
pub const DEVELOP: u16 = NETWORK + N_LINK as u16;
pub const SELL: u16 = DEVELOP + N_IND as u16;
pub const N_MLOC: usize = N_LOC - FIRST_MERCHANT as usize;
pub const LOAN: u16 = SELL + (N_SLOT * N_MLOC) as u16;
pub const SCOUT: u16 = LOAN + 1;
pub const PASS: u16 = SCOUT + 1;
pub const STOP: u16 = PASS + 1;
pub const DISCARD: u16 = STOP + 1;
pub const COAL_FROM: u16 = DISCARD + N_CARD as u16;
pub const IRON_FROM: u16 = COAL_FROM + N_SLOT as u16;
pub const BEER_FROM: u16 = IRON_FROM + N_SLOT as u16;
pub const REMOVE: u16 = BEER_FROM + (N_SLOT + N_MSPACE) as u16;
pub const N_ACTIONS: usize = REMOVE as usize + N_SLOT;

/// The industry card that builds `ind`.
pub fn industry_card(ind: u8) -> u8 {
    match ind {
        IRON => CARD_IRON,
        COAL => CARD_COAL,
        POTTERY => CARD_POTTERY,
        BREWERY => CARD_BREWERY,
        _ => CARD_COTTON_MANU,
    }
}

pub fn encode(step: Step) -> u16 {
    match step {
        Step::Build { card, slot, ind } => {
            let class = if card < N_TOWN as u8 {
                debug_assert_eq!(card, slot_loc(slot));
                CLASS_LOC
            } else if card == WILD_LOC {
                CLASS_WILD_LOC
            } else if card == WILD_IND {
                CLASS_WILD_IND
            } else {
                debug_assert_eq!(card, industry_card(ind));
                CLASS_IND
            };
            BUILD + ((slot as u16 * N_IND as u16 + ind as u16) * 4 + class)
        }
        Step::Network { link } => NETWORK + link as u16,
        Step::Develop { ind } => DEVELOP + ind as u16,
        Step::Sell { slot, mloc } => SELL + slot as u16 * N_MLOC as u16 + (mloc - FIRST_MERCHANT) as u16,
        Step::Loan => LOAN,
        Step::Scout => SCOUT,
        Step::Pass => PASS,
        Step::Stop => STOP,
        Step::Discard { card } => DISCARD + card as u16,
        Step::CoalFrom { slot } => COAL_FROM + slot as u16,
        Step::IronFrom { slot } => IRON_FROM + slot as u16,
        Step::BeerFrom { src } => {
            if src >= MERCHANT_BEER {
                BEER_FROM + N_SLOT as u16 + (src - MERCHANT_BEER) as u16
            } else {
                BEER_FROM + src as u16
            }
        }
        Step::RemoveTile { slot } => REMOVE + slot as u16,
    }
}

pub fn decode(id: u16) -> Step {
    assert!((id as usize) < N_ACTIONS, "action id {id} out of range");
    if id < NETWORK {
        let k = id - BUILD;
        let class = k % 4;
        let ind = ((k / 4) % N_IND as u16) as u8;
        let slot = (k / 4 / N_IND as u16) as u8;
        let card = match class {
            CLASS_LOC => slot_loc(slot),
            CLASS_IND => industry_card(ind),
            CLASS_WILD_LOC => WILD_LOC,
            _ => WILD_IND,
        };
        Step::Build { card, slot, ind }
    } else if id < DEVELOP {
        Step::Network { link: (id - NETWORK) as u8 }
    } else if id < SELL {
        Step::Develop { ind: (id - DEVELOP) as u8 }
    } else if id < LOAN {
        let k = id - SELL;
        Step::Sell { slot: (k / N_MLOC as u16) as u8, mloc: FIRST_MERCHANT + (k % N_MLOC as u16) as u8 }
    } else if id == LOAN {
        Step::Loan
    } else if id == SCOUT {
        Step::Scout
    } else if id == PASS {
        Step::Pass
    } else if id == STOP {
        Step::Stop
    } else if id < COAL_FROM {
        Step::Discard { card: (id - DISCARD) as u8 }
    } else if id < IRON_FROM {
        Step::CoalFrom { slot: (id - COAL_FROM) as u8 }
    } else if id < BEER_FROM {
        Step::IronFrom { slot: (id - IRON_FROM) as u8 }
    } else if id < REMOVE {
        let k = id - BEER_FROM;
        if k < N_SLOT as u16 {
            Step::BeerFrom { src: k as u8 }
        } else {
            Step::BeerFrom { src: MERCHANT_BEER + (k - N_SLOT as u16) as u8 }
        }
    } else {
        Step::RemoveTile { slot: (id - REMOVE) as u8 }
    }
}

/// Named groups for the trainer's per-iteration action-mix log.
pub fn groups() -> Vec<(String, Vec<u16>)> {
    let all: Vec<(u16, Step)> = (0..N_ACTIONS as u16).map(|i| (i, decode(i))).collect();
    let pick = |f: &dyn Fn(&Step) -> bool| -> Vec<u16> { all.iter().filter(|(_, s)| f(s)).map(|(i, _)| *i).collect() };
    let mut g = vec![
        ("pass_loan_scout".to_string(), pick(&|s| matches!(s, Step::Pass | Step::Loan | Step::Scout))),
        ("pass".to_string(), pick(&|s| matches!(s, Step::Pass))),
        ("loan".to_string(), pick(&|s| matches!(s, Step::Loan))),
        ("scout".to_string(), pick(&|s| matches!(s, Step::Scout))),
        ("network".to_string(), pick(&|s| matches!(s, Step::Network { .. }))),
        ("develop".to_string(), pick(&|s| matches!(s, Step::Develop { .. }))),
        ("sell".to_string(), pick(&|s| matches!(s, Step::Sell { .. }))),
    ];
    for ind in 0..N_IND as u8 {
        g.push((format!("build_{}", IND_SHORT[ind as usize]), pick(&|s| matches!(s, Step::Build { ind: i, .. } if *i == ind))));
    }
    g
}

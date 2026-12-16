//! Game state as JSON for the page: the static board, a position, and the
//! legal actions with the board target each one points at.

use crate::actions;
use crate::{encode, vp_if_era_ended, BrassGame};
use brass::data::*;
use brass::engine::{self, Step, MERCHANT_BEER};
use brass::state::*;
use selfplay::Game;
use serde_json::{json, Value};

fn tile_json(ind: u8, tix: u8) -> Value {
    let t = tile(ind, tix);
    json!({"level": t.level, "cost": t.cost, "coal": t.coal, "iron": t.iron, "beer": t.beer, "vp": t.vp,
           "income": t.income, "link": t.link, "canal": t.canal, "rail": t.rail, "dev": t.dev, "cubes": t.cubes})
}

fn bonus_text(loc: u8) -> String {
    match merchant_bonus(loc) {
        Bonus::Develop => "free develop".into(),
        Bonus::Income(n) => format!("+{n} income"),
        Bonus::Vp(n) => format!("+{n} VP"),
        Bonus::Money(n) => format!("+£{n}"),
    }
}

/// Everything that never changes: locations, build spaces, lines, merchant
/// spaces, the tile mats, card names.
pub fn static_json() -> Value {
    let locs: Vec<Value> = (0..N_LOC as u8)
        .map(|l| {
            let kind = if is_merchant(l) { "merchant" } else if l == FARM_N || l == FARM_S { "farm" } else { "town" };
            let bonus = if is_merchant(l) { bonus_text(l) } else { String::new() };
            json!({"name": LOC_NAME[l as usize], "kind": kind, "bonus": bonus})
        })
        .collect();
    let slots: Vec<Value> = SLOTS
        .iter()
        .map(|&(loc, mask)| json!({"loc": loc, "inds": (0..N_IND as u8).filter(|i| mask & (1 << i) != 0).collect::<Vec<_>>()}))
        .collect();
    let lines: Vec<Value> = (0..N_LINK as u8)
        .map(|l| json!({"locs": line_locs(l), "canal": LINES[l as usize].canal, "rail": LINES[l as usize].rail}))
        .collect();
    let msp: Vec<Value> = MSPACES.iter().map(|&(loc, minp)| json!({"loc": loc, "minp": minp})).collect();
    let mats: Vec<Value> = (0..N_IND as u8).map(|i| json!((0..MAT[i as usize].len() as u8).map(|t| tile_json(i, t)).collect::<Vec<_>>())).collect();
    json!({
        "locs": locs, "slots": slots, "lines": lines, "mspaces": msp, "mats": mats,
        "ind_names": IND_NAME, "ind_short": IND_SHORT, "mkind_names": MKIND_NAME,
        "cards": (0..N_CARD as u8).map(card_name).collect::<Vec<_>>(),
        "seat_names": brass::describe::SEAT_NAME, "kind_names": encode::KIND_NAMES,
        "coal_cap": COAL_CAP, "iron_cap": IRON_CAP,
    })
}

/// One position. `hide`: seats whose hands are shown only as a count.
pub fn state_json(g: &BrassGame, hide: &[bool]) -> Value {
    let s = &g.s;
    let n = s.n as usize;
    let mut gg = *g;
    let mover = gg.to_move();
    let era_vp = vp_if_era_ended(s);
    let players: Vec<Value> = (0..n)
        .map(|p| {
            let pl = &s.players[p];
            let hand: Vec<Value> = if hide[p] {
                vec![]
            } else {
                (0..N_CARD).filter(|&c| pl.hand[c] > 0).map(|c| json!({"card": c, "n": pl.hand[c]})).collect()
            };
            let mat: Vec<Value> = (0..N_IND as u8)
                .map(|i| {
                    let gone = pl.mat[i as usize];
                    let total = MAT[i as usize].len() as u8;
                    let next = pl.next_tile(i).map(|t| tile_json(i, t)).unwrap_or(Value::Null);
                    json!({"gone": gone, "left": total - gone, "next": next})
                })
                .collect();
            let links = s.links.iter().filter(|&&o| o as usize == p).count();
            let net = engine::network(s, p as u8);
            json!({
                "money": pl.money, "vp": pl.vp, "inc": pl.inc, "income": pl.income(), "spent": pl.spent,
                "hand": hand, "hand_size": pl.hand_size(), "mat": mat, "links": links,
                "facedown": if pl.facedown == NONE || hide[p] { Value::Null } else { json!(pl.facedown) },
                "vp_if_era_ended": era_vp[p], "vp_src": pl.vp_src,
                "network": (0..N_LOC).filter(|&l| net[l]).collect::<Vec<_>>(),
            })
        })
        .collect();
    let slots: Vec<Value> = s
        .slots
        .iter()
        .map(|sl| {
            if sl.is_empty() {
                Value::Null
            } else {
                let t = sl.tile();
                json!({"owner": sl.owner, "ind": sl.ind, "level": t.level, "flipped": sl.flipped, "cubes": sl.cubes,
                       "vp": t.vp, "income": t.income, "link": t.link, "beer": t.beer})
            }
        })
        .collect();
    json!({
        "n": n, "era": s.era, "round": s.round, "order": &s.order[..n], "turn": s.turn, "actions": s.actions,
        "over": s.over, "mover": mover, "kind": if mover.is_some() { json!(encode::KIND_NAMES[gg.decision_kind() as usize]) } else { Value::Null },
        "frame": format!("{:?}", s.stack.top()),
        "players": players, "slots": slots,
        "links": s.links.iter().map(|&o| if o == NONE { Value::Null } else { json!(o) }).collect::<Vec<_>>(),
        "mtile": s.mtile, "mbeer": s.mbeer, "coal": s.coal, "iron": s.iron,
        "coal_price": market_buy_price(s.coal, COAL_CAP, COAL_EMPTY_PRICE),
        "iron_price": market_buy_price(s.iron, IRON_CAP, IRON_EMPTY_PRICE),
        "deck": s.deck_size(),
        "scores": if s.over { json!(engine::scores(s)) } else { Value::Null },
    })
}

/// Where on the board an action points, and its family for grouping.
pub fn target(s: &GameState, id: u16) -> (Value, &'static str) {
    let top = s.stack.top();
    match actions::decode(id) {
        Step::Build { slot, ind, card } => (json!({"slot": slot, "ind": ind, "card": card}), "build"),
        Step::Network { link } => (json!({"link": link}), "network"),
        Step::Develop { ind } => (json!({"ind": ind}), if top == Some(Frame::Gloucester) { "gloucester" } else { "develop" }),
        Step::Sell { slot, mloc } => (json!({"slot": slot, "loc": mloc}), "sell"),
        Step::Loan => (json!({}), "loan"),
        Step::Scout => (json!({}), "scout"),
        Step::Pass => (json!({}), "pass"),
        Step::Stop => (json!({}), "stop"),
        Step::Discard { card } => (json!({"card": card}), "discard"),
        Step::CoalFrom { slot } => (json!({"slot": slot}), "coal"),
        Step::IronFrom { slot } => (json!({"slot": slot}), "iron"),
        Step::BeerFrom { src } => {
            if src >= MERCHANT_BEER {
                (json!({"mspace": src - MERCHANT_BEER, "loc": MSPACES[(src - MERCHANT_BEER) as usize].0}), "beer")
            } else {
                (json!({"slot": src}), "beer")
            }
        }
        Step::RemoveTile { slot } => (json!({"slot": slot}), "shortfall"),
    }
}

/// The legal actions at `g` (which must be at a decision): id, text, target.
pub fn legal_json(g: &BrassGame, legal: &[u16]) -> Vec<Value> {
    legal
        .iter()
        .map(|&a| {
            let (t, fam) = target(&g.s, a);
            json!({"id": a, "text": g.action_name(a), "target": t, "fam": fam})
        })
        .collect()
}

//! The observation: the mover's public view as one small integer per byte
//! (feature = byte x scale). Seats are relative to the mover (0 = mover,
//! 1 = next seat, ...), padded to 4. Built with a `Layout` that records each
//! feature's name and scale, so the spec, the Python side and the leakage
//! tests all come from the same code.
//!
//! Public information only. The other players' hands, every face-down
//! discard (the owner's included, ruling 8) and the deck order never enter.
//! The unseen-card counts are what the mover can work out: the era's deck
//! composition minus the public discards minus their own hand.
//!
//! `ENCODER_VERSION` must be bumped whenever any feature, the action table
//! or the aux targets change.

use brass::data::*;
use brass::engine::{self, bfs, link_value, network};
use brass::state::*;

pub const ENCODER_VERSION: u32 = 1;
pub const MAXP: usize = 4;

/// Decision kinds (spec.kind_names). 0 = turn-level.
pub const KIND_NAMES: [&str; 10] =
    ["act", "discard", "coal", "iron", "beer", "network_more", "develop_more", "sell_more", "gloucester", "shortfall"];

pub fn decision_kind(s: &GameState) -> u8 {
    match s.stack.top() {
        Some(Frame::Act) => 0,
        Some(Frame::Discard { .. }) => 1,
        Some(Frame::Coal { .. }) => 2,
        Some(Frame::Iron { .. }) => 3,
        Some(Frame::Beer { .. }) => 4,
        Some(Frame::NetworkMore) => 5,
        Some(Frame::DevelopMore) => 6,
        Some(Frame::SellMore) => 7,
        Some(Frame::Gloucester) => 8,
        Some(Frame::Shortfall { .. }) => 9,
        _ => 255,
    }
}

/// Writes features in order. In `names` mode it also records names/scales.
pub struct Layout<'a> {
    pub out: &'a mut [u8],
    pub k: usize,
    pub names: Option<(Vec<String>, Vec<f32>)>,
}

impl<'a> Layout<'a> {
    #[inline]
    fn put(&mut self, v: i32, max: i32, name: impl FnOnce() -> String) {
        if let Some((n, s)) = &mut self.names {
            n.push(name());
            s.push(1.0 / max as f32);
        }
        if self.k < self.out.len() {
            self.out[self.k] = v.clamp(0, 255) as u8;
        }
        self.k += 1;
    }
    fn flag(&mut self, b: bool, name: impl FnOnce() -> String) {
        self.put(b as i32, 1, name)
    }
}

fn rel(abs: u8, mover: u8, n: u8) -> usize {
    ((abs + n - mover) % n) as usize
}

/// The deck composition the mover reasons about this era.
fn unseen(s: &GameState, mover: u8) -> [i32; N_CARD] {
    let comp = s.composition();
    let mut u = [0i32; N_CARD];
    for c in 0..N_CARD {
        if is_wild(c as u8) {
            continue;
        }
        u[c] = comp[c] as i32 - s.discards[c] as i32 - s.players[mover as usize].hand[c] as i32;
    }
    u
}

/// Encode the public view of `mover`. With `out` empty and `names` set,
/// only records the layout.
pub fn encode_into(s: &GameState, mover: u8, l: &mut Layout) {
    let n = s.n;
    let me = &s.players[mover as usize];
    // ---- global
    l.flag(s.era == 1, || "era_rail".into());
    l.put(s.round as i32, 10, || "round".into());
    l.put(s.actions as i32, 2, || "actions_left".into());
    for k in 2..=4 {
        l.flag(n == k, || format!("players_{k}"));
    }
    l.put(s.deck_size() as i32, 64, || "deck_size".into());
    l.put(s.coal as i32, COAL_CAP as i32, || "coal_market".into());
    l.put(s.iron as i32, IRON_CAP as i32, || "iron_market".into());
    for k in 0..MAXP {
        l.flag(s.turn as usize == k, || format!("turn_pos_{k}"));
    }
    // ---- players (relative seats)
    let mut by_rel = [None; MAXP];
    for p in 0..n {
        by_rel[rel(p, mover, n)] = Some(p);
    }
    for (r, who) in by_rel.iter().enumerate() {
        let pl = who.map(|p| &s.players[p as usize]);
        l.flag(pl.is_some(), || format!("p{r}_present"));
        let z = |f: fn(&Player) -> i32| pl.map_or(0, f);
        l.put(z(|p| p.money), 100, || format!("p{r}_money"));
        l.put(z(|p| p.vp), 100, || format!("p{r}_vp"));
        l.put(z(|p| p.income() + 10), 40, || format!("p{r}_income_level+10"));
        l.put(z(|p| p.inc as i32), 100, || format!("p{r}_income_space"));
        l.put(z(|p| p.spent), 50, || format!("p{r}_spent"));
        for ind in 0..N_IND {
            let left = pl.map_or(0, |p| MAT[ind].len() as i32 - p.mat[ind] as i32);
            let lvl = pl.and_then(|p| p.next_tile(ind as u8)).map_or(0, |t| tile(ind as u8, t).level as i32);
            l.put(left, 11, || format!("p{r}_{}_left", IND_SHORT[ind]));
            l.put(lvl, 8, || format!("p{r}_{}_next_level", IND_SHORT[ind]));
        }
        l.put(z(|p| p.hand_size() as i32), 8, || format!("p{r}_hand_size"));
        let links = who.map_or(0, |p| s.links.iter().filter(|&&o| o == p).count() as i32);
        l.put(links, 14, || format!("p{r}_links"));
        let pos = who.and_then(|p| s.order[..n as usize].iter().position(|&o| o == p));
        for k in 0..MAXP {
            l.flag(pos == Some(k), || format!("p{r}_order_{k}"));
        }
        l.put(z(|p| p.hand[WILD_LOC as usize] as i32), 1, || format!("p{r}_wild_loc"));
        l.put(z(|p| p.hand[WILD_IND as usize] as i32), 1, || format!("p{r}_wild_ind"));
        let beer: i32 = who.map_or(0, |p| {
            s.slots.iter().filter(|sl| sl.owner == p && sl.ind == BREWERY && !sl.flipped).map(|sl| sl.cubes as i32).sum()
        });
        l.put(beer, 4, || format!("p{r}_own_beer"));
    }
    // ---- slots
    for i in 0..N_SLOT {
        let sl = &s.slots[i];
        let occ = !sl.is_empty();
        let sn = || format!("slot{i}_{}", LOC_NAME[SLOTS[i].0 as usize]);
        l.flag(occ, || format!("{}_occupied", sn()));
        let r = if occ { rel(sl.owner, mover, n) } else { 99 };
        for k in 0..MAXP {
            l.flag(r == k, || format!("{}_owner{k}", sn()));
        }
        for ind in 0..N_IND {
            l.flag(occ && sl.ind as usize == ind, || format!("{}_{}", sn(), IND_SHORT[ind]));
        }
        let t = if occ { Some(sl.tile()) } else { None };
        l.put(t.map_or(0, |t| t.level as i32), 8, || format!("{}_level", sn()));
        l.flag(occ && sl.flipped, || format!("{}_flipped", sn()));
        l.put(sl.cubes as i32, 6, || format!("{}_cubes", sn()));
        l.put(t.map_or(0, |t| t.vp as i32), 20, || format!("{}_vp", sn()));
        l.put(t.map_or(0, |t| t.link as i32), 2, || format!("{}_link_icons", sn()));
        l.put(t.map_or(0, |t| t.beer as i32), 2, || format!("{}_beer_to_sell", sn()));
    }
    // ---- links
    for li in 0..N_LINK {
        let o = s.links[li];
        let r = if o == NONE { 99 } else { rel(o, mover, n) };
        for k in 0..MAXP {
            l.flag(r == k, || format!("link{li}_owner{k}"));
        }
    }
    // ---- merchants
    for sp in 0..N_MSPACE {
        for kind in 0..N_MKIND {
            l.flag(s.mtile[sp] as usize == kind, || format!("mspace{sp}_{}", MKIND_NAME[kind]));
        }
        l.flag(s.mbeer[sp], || format!("mspace{sp}_beer"));
    }
    // ---- cards
    for c in 0..N_CARD {
        l.put(me.hand[c] as i32, 4, || format!("hand_{}", card_name(c as u8)));
    }
    let u = unseen(s, mover);
    for c in 0..N_CARD {
        l.put(u[c], 8, || format!("unseen_{}", card_name(c as u8)));
    }
    // ---- connectivity per location
    let nets: Vec<[bool; N_LOC]> = (0..MAXP).map(|r| by_rel[r].map_or([false; N_LOC], |p| network(s, p))).collect();
    let mut buys = [[false; 3]; N_LOC];
    for sp in 0..N_MSPACE {
        let loc = MSPACES[sp].0 as usize;
        for (k, ind) in [COTTON, MANU, POTTERY].into_iter().enumerate() {
            if merchant_buys(s.mtile[sp], ind) {
                buys[loc][k] = true;
            }
        }
    }
    let coal_d = {
        let srcs: Vec<u8> = (0..N_SLOT)
            .filter(|&i| {
                let sl = &s.slots[i];
                !sl.is_empty() && sl.ind == COAL && !sl.flipped && sl.cubes > 0
            })
            .map(|i| SLOTS[i].0)
            .collect();
        bfs(s, &srcs)
    };
    for loc in 0..N_LOC {
        let ln = LOC_NAME[loc];
        for r in 0..MAXP {
            l.flag(nets[r][loc], || format!("loc_{ln}_in_net{r}"));
        }
        let d = bfs(s, &[loc as u8]);
        for k in 0..3 {
            let reach = (FIRST_MERCHANT as usize..N_LOC).any(|m| d[m] != 255 && buys[m][k]);
            l.flag(reach, || format!("loc_{ln}_sells_{}", ["cotton", "goods", "pottery"][k]));
        }
        let market = (FIRST_MERCHANT as usize..N_LOC).any(|m| d[m] != 255);
        l.flag(market, || format!("loc_{ln}_market_access"));
        let cd = if coal_d[loc] == 255 { 0 } else { coal_d[loc].min(7) as i32 + 1 };
        l.put(cd, 8, || format!("loc_{ln}_coal_dist+1"));
        let beer: i32 = (0..N_SLOT)
            .filter(|&i| {
                let sl = &s.slots[i];
                !sl.is_empty() && sl.ind == BREWERY && !sl.flipped && sl.owner != mover && d[SLOTS[i].0 as usize] != 255
            })
            .map(|i| s.slots[i].cubes as i32)
            .sum();
        l.put(beer, 4, || format!("loc_{ln}_other_beer_reach"));
        l.put(link_value(s, loc as u8), 10, || format!("loc_{ln}_link_value"));
    }
    // ---- the decision in progress
    let kind = decision_kind(s);
    for k in 0..KIND_NAMES.len() {
        l.flag(kind as usize == k, || format!("kind_{}", KIND_NAMES[k]));
    }
    let mut tgt = [false; N_LOC];
    let (mut need, mut owed, mut mused) = (0, 0, false);
    match s.stack.top() {
        Some(Frame::Coal { locs, nt, n }) => {
            for &x in &locs[..nt as usize] {
                tgt[x as usize] = true;
            }
            need = n as i32;
        }
        Some(Frame::Iron { n }) => need = n as i32,
        Some(Frame::Beer { tgt: t, n }) => {
            need = n as i32;
            match t {
                BeerFor::Sell { slot, mloc, mused: m } => {
                    tgt[slot_loc(slot) as usize] = true;
                    tgt[mloc as usize] = true;
                    mused = m;
                }
                BeerFor::Rail { link } => {
                    for &x in line_locs(link) {
                        tgt[x as usize] = true;
                    }
                }
            }
        }
        Some(Frame::Discard { n }) => need = n as i32,
        Some(Frame::Shortfall { owed: o, .. }) => owed = o as i32,
        _ => {}
    }
    for loc in 0..N_LOC {
        l.flag(tgt[loc], || format!("target_{}", LOC_NAME[loc]));
    }
    l.put(need, 4, || "need".into());
    l.put(owed, 30, || "owed".into());
    l.flag(mused, || "merchant_beer_used".into());
    // What the frames below the top are doing (the action in progress).
    let mut below = [false; 6];
    for f in s.stack.iter() {
        match f {
            Frame::FinishBuild { .. } => below[0] = true,
            Frame::NetworkMore => below[1] = true,
            Frame::DevelopMore => below[2] = true,
            Frame::SellMore | Frame::FlipSold { .. } => below[3] = true,
            Frame::Gloucester => below[4] = true,
            Frame::GainWilds => below[5] = true,
            _ => {}
        }
    }
    for (k, name) in ["building", "networking", "developing", "selling", "gloucester", "scouting"].iter().enumerate() {
        l.flag(below[k], || format!("in_progress_{name}"));
    }
    let _ = engine::MERCHANT_BEER;
}

/// Hidden information for the critic: other seats' hands (relative seats
/// 1..3) and all face-down discards, as counts.
pub fn encode_hidden_into(s: &GameState, mover: u8, l: &mut Layout) {
    let n = s.n;
    for r in 1..MAXP {
        let who = if r < n as usize { Some(((mover as usize + r) % n as usize) as u8) } else { None };
        for c in 0..N_CARD {
            let v = who.map_or(0, |p| s.players[p as usize].hand[c] as i32);
            l.put(v, 4, || format!("p{r}_hand_{}", card_name(c as u8)));
        }
    }
    let mut fd = [0i32; N_CARD];
    for p in 0..n as usize {
        if s.players[p].facedown != NONE {
            fd[s.players[p].facedown as usize] += 1;
        }
    }
    for c in 0..N_CARD {
        l.put(fd[c], 2, || format!("facedown_{}", card_name(c as u8)));
    }
}

fn layout(f: fn(&GameState, u8, &mut Layout)) -> (Vec<String>, Vec<f32>) {
    let s = engine::new_game(Config::new(4));
    let mut buf = [0u8; 0];
    let mut l = Layout { out: &mut buf, k: 0, names: Some((Vec::new(), Vec::new())) };
    f(&s, 0, &mut l);
    l.names.unwrap()
}

pub fn obs_layout() -> (Vec<String>, Vec<f32>) {
    layout(encode_into)
}

pub fn hidden_layout() -> (Vec<String>, Vec<f32>) {
    layout(encode_hidden_into)
}

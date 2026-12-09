//! State invariants, checked after every step by the fuzz tests.

use crate::data::*;
use crate::engine::{node, Node};
use crate::state::*;

pub fn validate(s: &GameState) -> Result<(), String> {
    let n = s.n as usize;
    // Cards: deck + hands + face-down + discards = the composition.
    let comp = s.composition();
    for c in 0..N_CARD {
        if is_wild(c as u8) {
            continue;
        }
        let mut tot = s.deck[c] as u32 + s.discards[c] as u32;
        for p in 0..n {
            tot += s.players[p].hand[c] as u32;
            if s.players[p].facedown == c as u8 {
                tot += 1;
            }
        }
        if tot != comp[c] as u32 {
            return Err(format!("card {} count {} != {}", card_name(c as u8), tot, comp[c]));
        }
    }
    let wl: u32 = (0..n).map(|p| s.players[p].hand[WILD_LOC as usize] as u32).sum();
    let wi: u32 = (0..n).map(|p| s.players[p].hand[WILD_IND as usize] as u32).sum();
    if wl > 4 || wi > 4 {
        return Err("more than 4 wild cards out".into());
    }
    for p in 0..n {
        let pl = &s.players[p];
        if pl.hand_size() > HAND_SIZE {
            return Err(format!("seat {p} holds {} cards", pl.hand_size()));
        }
        if pl.hand[WILD_LOC as usize] > 1 || pl.hand[WILD_IND as usize] > 1 {
            return Err(format!("seat {p} holds two of one wild card"));
        }
        if pl.money < 0 {
            return Err(format!("seat {p} money {}", pl.money));
        }
        if pl.vp < 0 {
            return Err(format!("seat {p} vp {}", pl.vp));
        }
        if pl.inc > MAX_INCOME_SPACE {
            return Err(format!("seat {p} income space {}", pl.inc));
        }
        for i in 0..N_IND {
            if pl.mat[i] as usize > MAT[i].len() {
                return Err(format!("seat {p} mat overflow"));
            }
        }
        if s.era == 1 && pl.facedown != NONE {
            return Err("face-down card in the Rail Era".into());
        }
    }
    // Turn order is a permutation once set up.
    if s.opool == 0 {
        let mut seen = 0u8;
        for &q in &s.order[..n] {
            if q as usize >= n || seen & (1 << q) != 0 {
                return Err(format!("bad turn order {:?}", &s.order[..n]));
            }
            seen |= 1 << q;
        }
    }
    if s.coal > COAL_CAP || s.iron > IRON_CAP {
        return Err("market overflow".into());
    }
    // Tiles.
    for (i, sl) in s.slots.iter().enumerate() {
        if sl.is_empty() {
            if sl.cubes != 0 || sl.flipped {
                return Err(format!("empty slot {i} has state"));
            }
            continue;
        }
        if sl.owner as usize >= n {
            return Err(format!("slot {i} owner {}", sl.owner));
        }
        if SLOTS[i].1 & (1 << sl.ind) == 0 {
            return Err(format!("slot {i} holds {}", IND_NAME[sl.ind as usize]));
        }
        let t = sl.tile();
        if s.era == 1 && t.level == 1 && sl.ind != POTTERY && !s.over {
            // Level 1 tiles leave at the end of the Canal Era and can't be built after.
            return Err(format!("level 1 {} in the Rail Era", IND_NAME[sl.ind as usize]));
        }
        if is_resource(sl.ind) {
            if sl.flipped != (sl.cubes == 0) {
                return Err(format!("slot {i}: flipped={} cubes={}", sl.flipped, sl.cubes));
            }
        } else if sl.cubes != 0 {
            return Err(format!("slot {i}: cubes on a {}", IND_NAME[sl.ind as usize]));
        }
        if s.mat_index_ok(sl) == false {
            return Err(format!("slot {i}: tile index out of range"));
        }
    }
    if s.era == 0 {
        for p in 0..n as u8 {
            for loc in 0..N_LOC as u8 {
                let k = (0..N_SLOT).filter(|&i| SLOTS[i].0 == loc && s.slots[i].owner == p).count();
                if k > 1 {
                    return Err(format!("seat {p} has {k} tiles in {} in the Canal Era", LOC_NAME[loc as usize]));
                }
            }
        }
    }
    for p in 0..n as u8 {
        if s.links.iter().filter(|&&o| o == p).count() > LINK_TILES {
            return Err(format!("seat {p} has more than {LINK_TILES} Links"));
        }
    }
    for p in 0..n {
        let pl = &s.players[p];
        if pl.vp_src.iter().map(|&x| x as i32).sum::<i32>() != pl.vp {
            return Err(format!("seat {p}: vp_src {:?} doesn't sum to vp {}", pl.vp_src, pl.vp));
        }
    }
    // Links match the era.
    for l in 0..N_LINK {
        let o = s.links[l];
        if o == NONE {
            continue;
        }
        if o as usize >= n {
            return Err(format!("link {l} owner {o}"));
        }
        let ok = if s.era == 0 { LINES[l].canal } else { LINES[l].rail };
        if !ok {
            return Err(format!("link {l} is the wrong type for the era"));
        }
    }
    // Merchants.
    for sp in 0..N_MSPACE {
        let used = MSPACES[sp].1 <= s.n;
        if s.opool == 0 && used != (s.mtile[sp] != M_NONE) {
            return Err(format!("merchant space {sp} tile {}", s.mtile[sp]));
        }
        if s.mbeer[sp] && (s.mtile[sp] == M_NONE || s.mtile[sp] == M_BLANK) {
            return Err(format!("beer beside merchant space {sp} without a tile"));
        }
    }
    // The node is well formed.
    match node(s) {
        Node::Terminal => {
            if !s.over {
                return Err("terminal but not over".into());
            }
        }
        Node::Chance => {}
        Node::Decision(_) => {
            if crate::engine::legal_steps(s).len() < 2 {
                return Err(format!("decision with {} legal steps", crate::engine::legal_steps(s).len()));
            }
        }
    }
    Ok(())
}

impl GameState {
    fn mat_index_ok(&self, sl: &Slot) -> bool {
        (sl.tix as usize) < MAT[sl.ind as usize].len()
    }
}

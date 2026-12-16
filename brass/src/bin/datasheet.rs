//! Print the engine's static data in the form it appears on the physical
//! components, to check against a real set (see CHECKLIST.md).
//!
//!     cargo run --release --bin datasheet
use brass::data::*;

fn main() {
    println!("## Player mat (one row per physical tile, lowest first)\n");
    println!("| Industry | Lvl | £ | Coal | Iron | Beer to sell | VP | Income spaces | Link icons | Canal | Rail | Lightbulb (no develop) | Cubes/beer |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for ind in 0..N_IND {
        let mut i = 0;
        let mat = MAT[ind];
        while i < mat.len() {
            let t = mat[i];
            let k = mat[i..].iter().take_while(|u| **u == t).count();
            let cubes = if ind == BREWERY as usize { "1 canal / 2 rail".to_string() } else { t.cubes.to_string() };
            println!(
                "| {} ×{k} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                IND_NAME[ind], t.level, t.cost, t.coal, t.iron, t.beer, t.vp, t.income, t.link,
                yn(t.canal), yn(t.rail), yn(!t.dev), cubes
            );
            i += k;
        }
    }

    println!("\n## Build spaces per town (each line is one space; icons on that space)\n");
    for loc in 0..N_LOC as u8 {
        let spaces: Vec<String> = (0..N_SLOT as u8)
            .filter(|&s| slot_loc(s) == loc)
            .map(|s| {
                let m = slot_mask(s);
                (0..N_IND).filter(|&i| m & (1 << i) != 0).map(|i| IND_SHORT[i]).collect::<Vec<_>>().join("/")
            })
            .collect();
        if !spaces.is_empty() {
            println!("- {}: {}", LOC_NAME[loc as usize], spaces.join(" · "));
        }
    }

    println!("\n## Lines\n");
    for kind in [(true, true, "Canal and rail"), (true, false, "Canal only"), (false, true, "Rail only")] {
        println!("**{}**", kind.2);
        for l in 0..N_LINK as u8 {
            let ln = &LINES[l as usize];
            if (ln.canal, ln.rail) == (kind.0, kind.1) {
                let names: Vec<&str> = line_locs(l).iter().map(|&x| LOC_NAME[x as usize]).collect();
                println!("- {}", names.join(" – "));
            }
        }
        println!();
    }

    println!("## Merchant spaces\n");
    for &(loc, min) in MSPACES.iter() {
        println!("- {} (in play at {min}+ players)", LOC_NAME[loc as usize]);
    }
    println!("\n## Merchant tiles by player count\n");
    for n in 2..=4 {
        let c = MERCHANT_TILES[n - 2];
        let parts: Vec<String> = (1..N_MKIND).filter(|&k| c[k] > 0).map(|k| format!("{}× {}", c[k], MKIND_NAME[k])).collect();
        println!("- {n}p: {}", parts.join(", "));
    }

    println!("\n## Draw deck by player count\n");
    println!("| Card | 2p | 3p | 4p |\n|---|---|---|---|");
    for c in 0..N_CARD {
        if DECK.iter().any(|d| d[c] > 0) {
            println!("| {} | {} | {} | {} |", card_name(c as u8), DECK[0][c], DECK[1][c], DECK[2][c]);
        }
    }
    for n in 0..3 {
        println!("\n{}p total: {}", n + 2, DECK[n].iter().map(|&x| x as u32).sum::<u32>());
    }
}

fn yn(b: bool) -> &'static str {
    if b { "yes" } else { "–" }
}

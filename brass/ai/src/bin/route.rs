//! Does a net know the develop route to Pottery III, and is the route good?
//! (LEAGUE.md, the Pottery restart test.)
//!
//!     route --net NET.safetensors [--starts FILE.jsonl] [--games 2000]
//!           [--threads 6] [--seed 5] [--out FILE.jsonl] [--agent SPEC]
//!           [--cells CELL,CELL...]
//!           [--save-forced RUN_DIR]
//!
//! For each cell of the archive, and for `fresh` (whole games from the deal),
//! the net plays every seat at temperature 1 from the same --games positions
//! twice:
//! - free: every seat chooses its own moves;
//! - forced: the followed seat is on plan 3 ("pottery", `Game::plan_moves`).
//!
//! The followed seat is the one whose event made the position (for
//! `pottery_III_legal`, the seat to move); in `fresh`, seats rotate.
//!
//! --save-forced writes the forced games of the archive's cells (not `fresh`)
//! to RUN_DIR/games/i00000.bin.zst, so `starts` can cut positions from them:
//! Pottery III built from positions the net reached itself.
//!
//! One line per cell: the seat's mean margin (VP, 95% CI) free and forced and
//! their paired difference; and for the free games the share that could ever
//! build Pottery III, that built it, the net's mean probability of building
//! it at the decisions where it was legal, and the seat's Pottery VP.
//! forced - free >= 0 on `fresh` means the whole route pays for this net.
//!
//! --cells runs only those cells (`fresh` included only if named).
//! --agent SPEC plays the followed seat with another agent (e.g.
//! `search:NET@sims=64`); the other seats stay the net. Under a forced plan it
//! picks among the plan's moves by the net's odds, as a net seat does.
//! Also per cell, for free games: the share ending with a Pottery III+ tile,
//! of those the share with one sold, with one sellable at some decision of
//! the seat, and, for unsold ones at game end, what blocked a sale: no
//! linked Merchant that buys Pottery, or short of beer (`sell_blocker`).

use brass::data::POTTERY;
use brass::Step;
use brass_ai::{actions, BrassGame};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use selfplay::cli::{margin, mean_ci, run_parallel, Agent, Args};
use selfplay::nn::{softmax, Net, Scratch};
use selfplay::records::GameLogWriter;
use selfplay::runner::{GameResult, Setup};
use selfplay::Game;
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Mutex;

#[derive(Clone)]
struct Start {
    deal: u64,
    prefix: Vec<u16>,
    seat: usize,
}

/// What the followed seat did with Pottery III after the start position.
#[derive(Clone, Copy, Default)]
struct Seen {
    legal: u32,
    prob: f64,
    built: bool,
    /// Ends with a Pottery III+ tile; one of them flipped; one was sellable
    /// at a decision of the seat; an unsold one at the end was blocked by
    /// links / beer / nothing.
    has3: bool,
    sold3: bool,
    sellable3: bool,
    block: [bool; 3],
}

fn pot3(s: &brass::GameState, seat: usize, slot: usize) -> bool {
    let sl = s.slots[slot];
    sl.owner as usize == seat && sl.ind == POTTERY && sl.tile().level >= 3
}

fn is_pottery(a: u16) -> bool {
    matches!(actions::decode(a), Step::Build { ind: POTTERY, .. })
}

/// The seat a start position is about.
fn seat_of(cell: &str, n: u8, deal: u64, prefix: &[u16]) -> usize {
    let mut g = BrassGame::new(n, deal);
    let k = if cell == "pottery_III_legal" { prefix.len() } else { prefix.len() - 1 };
    // to_move() also steps past forced decisions, so call it before each move.
    for &a in &prefix[..k] {
        g.to_move();
        g.apply(a);
    }
    g.to_move();
    g.s.current() as usize
}

fn look(net: &Net, r: &GameResult, seat: usize) -> Seen {
    let mut g = BrassGame::new(r.setup.n_players, r.setup.deal);
    let mut out = Seen::default();
    let (mut sc, mut logits, mut value, mut probs, mut legal) = (Scratch::default(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, &a) in r.actions.iter().enumerate() {
        g.to_move();
        if i >= r.setup.prefix.len() && g.s.current() as usize == seat && !out.sellable3 {
            legal.clear();
            g.legal(&mut legal);
            out.sellable3 = legal.iter().any(|&x| matches!(actions::decode(x), Step::Sell { slot, .. } if pot3(&g.s, seat, slot as usize) && !g.s.slots[slot as usize].flipped));
        }
        let s = &g.s;
        if i >= r.setup.prefix.len() && s.current() as usize == seat && s.players[seat].mat[POTTERY as usize] == 2 {
            legal.clear();
            g.legal(&mut legal);
            if legal.iter().any(|&x| is_pottery(x)) {
                net.evaluate(&[&g], &[&legal], &mut sc, &mut logits, &mut value);
                softmax(&logits, 1.0, &mut probs);
                out.legal += 1;
                out.prob += legal.iter().zip(&probs).filter(|(&x, _)| is_pottery(x)).map(|(_, &p)| p as f64).sum::<f64>();
                out.built |= is_pottery(a);
            }
        }
        g.apply(a);
    }
    g.to_move();
    for slot in 0..g.s.slots.len() {
        if pot3(&g.s, seat, slot) {
            out.has3 = true;
            if g.s.slots[slot].flipped {
                out.sold3 = true;
            }
        }
    }
    if out.has3 && !out.sold3 {
        for slot in 0..g.s.slots.len() {
            if pot3(&g.s, seat, slot) {
                out.block[brass::engine::sell_blocker(&g.s, seat as u8, slot as u8) as usize] = true;
            }
        }
    }
    out
}

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let a = Args::parse(&v);
    let spec = BrassGame::spec();
    let path = a.req("net").to_string();
    let games: usize = a.num("games", 2000);
    let threads: usize = a.num("threads", 6);
    let seed: u64 = a.num("seed", 5);
    let net = Net::load(&path, &spec).expect("net");
    let agent = Agent::<BrassGame>::parse(&format!("net:{path}@1"), &spec);
    let follow = a.get("agent").map(|x| Agent::<BrassGame>::parse(x, &spec));
    let agents: Vec<&Agent<BrassGame>> = match &follow { Some(f) => vec![&agent, f], None => vec![&agent] };
    let mut cells: BTreeMap<String, Vec<Start>> = BTreeMap::new();
    if let Some(f) = a.get("starts") {
        for l in std::fs::read_to_string(f).expect("starts file").lines() {
            let j: serde_json::Value = serde_json::from_str(l).expect("starts line");
            if j["n"] != 4 {
                continue;
            }
            let cell = j["cell"].as_str().unwrap().to_string();
            let deal = j["deal"].as_u64().unwrap();
            let prefix: Vec<u16> = j["prefix"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u16).collect();
            let seat = seat_of(&cell, 4, deal, &prefix);
            cells.entry(cell).or_default().push(Start { deal, prefix, seat });
        }
    }
    let mut rng = SmallRng::seed_from_u64(seed);
    cells.insert("fresh".into(), (0..games).map(|i| Start { deal: rng.gen(), prefix: Vec::new(), seat: i % 4 }).collect());
    if let Some(keep) = a.get("cells") {
        let keep: Vec<&str> = keep.split(',').collect();
        cells.retain(|c, _| keep.contains(&c.as_str()));
        assert!(!cells.is_empty(), "--cells matched nothing");
    }
    let save = a.get("save-forced").map(|d| {
        let dir = std::path::Path::new(d).join("games");
        std::fs::create_dir_all(&dir).expect("--save-forced");
        Mutex::new(GameLogWriter::create(&dir.join("i00000.bin.zst")).expect("--save-forced"))
    });
    println!("{:20} {:>6}  {:>14} {:>14} {:>14}  {:>6} {:>6} {:>9} {:>7}", "cell", "starts", "free", "forced", "forced-free", "legal", "built", "p(build)", "pot VP");
    let pot = spec.aux_names.iter().position(|n| n == "vp_pottery").unwrap();
    for (cell, ps) in &cells {
        let mut marg = Vec::new();
        let seen = Mutex::new(vec![Seen::default(); games]);
        let vp = Mutex::new(0.0f64);
        for plan in [0u8, 3] {
            let setups: Vec<Setup> = (0..games)
                .map(|i| {
                    let p = &ps[i % ps.len()];
                    let mut pol = vec![0u8; 4];
                    if follow.is_some() {
                        pol[p.seat] = 1;
                    }
                    let mut s = Setup::new(p.deal, 4, pol, vec![false; 4], i as u64);
                    s.prefix = p.prefix.clone();
                    s.plan[p.seat] = plan;
                    s
                })
                .collect();
            let m = Mutex::new(vec![0.0f64; games]);
            run_parallel::<BrassGame>(&spec, &agents, setups, threads, 64, seed, &|_, r| {
                let i = r.setup.tag as usize;
                let seat = ps[i % ps.len()].seat;
                m.lock().unwrap()[i] = margin(&r.scores, seat);
                if plan != 0 && cell != "fresh" {
                    if let Some(w) = &save {
                        w.lock().unwrap().add(&r).expect("--save-forced");
                    }
                }
                if plan == 0 {
                    let x = look(&net, &r, seat);
                    seen.lock().unwrap()[i] = x;
                    *vp.lock().unwrap() += r.aux[seat][pot] as f64;
                }
            });
            marg.push(m.into_inner().unwrap());
        }
        let d: Vec<f64> = marg[1].iter().zip(&marg[0]).map(|(x, y)| x - y).collect();
        let ((f, fc), (p, pc), (dm, dc)) = (mean_ci(&marg[0]), mean_ci(&marg[1]), mean_ci(&d));
        let seen = seen.into_inner().unwrap();
        let n = games as f64;
        let legal = seen.iter().filter(|s| s.legal > 0).count() as f64 / n;
        let built = seen.iter().filter(|s| s.built).count() as f64 / n;
        let opp: u32 = seen.iter().map(|s| s.legal).sum();
        let prob = seen.iter().map(|s| s.prob).sum::<f64>() / opp.max(1) as f64;
        let vp = vp.into_inner().unwrap() / n;
        let has3 = seen.iter().filter(|s| s.has3).count() as f64;
        let of3 = |f: &dyn Fn(&Seen) -> bool| seen.iter().filter(|s| s.has3 && f(s)).count() as f64 / has3.max(1.0);
        let (sold3, sellable3) = (of3(&|s| s.sold3), of3(&|s| s.sellable3));
        let (b_link, b_beer, b_none) = (of3(&|s| s.block[1]), of3(&|s| s.block[2]), of3(&|s| s.block[0]));
        println!("{cell:20} {:>6}  {f:>+7.2} ±{pc0:>4.2} {p:>+8.2} ±{pc:>4.2} {dm:>+8.2} ±{dc:>4.2}  {legal:>6.3} {built:>6.3} {prob:>9.5} {vp:>7.2}", ps.len(), pc0 = fc);
        println!("{:20} III+ held {:.3}; of those sold {sold3:.3}, sellable at some point {sellable3:.3}; unsold at end: no linked merchant {b_link:.3}, short of beer {b_beer:.3}, sellable {b_none:.3}", "", has3 / n);
        if let Some(o) = a.get("out") {
            let j = serde_json::json!({"net": path, "cell": cell, "games": games, "seed": seed, "free": f, "free_ci": fc, "forced": p, "forced_ci": pc,
                "diff": dm, "diff_ci": dc, "legal": legal, "built": built, "p_build": prob, "decisions": opp, "vp_pottery": vp,
                "agent": a.get("agent").unwrap_or("net"), "has3": has3 / n, "sold3": sold3, "sellable3": sellable3,
                "unsold_no_link": b_link, "unsold_no_beer": b_beer, "unsold_sellable": b_none});
            let mut w = std::fs::OpenOptions::new().create(true).append(true).open(o).expect("open --out");
            writeln!(w, "{j}").expect("write");
        }
    }
    if let Some(w) = save {
        w.into_inner().unwrap().finish().expect("--save-forced");
    }
}

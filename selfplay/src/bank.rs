//! `<bin> bank`: a bank of decisions with their options played out, to measure
//! what search could gain and how noisy its estimates are at any budget.
//!
//! ```text
//! <bin> bank --net NET --out FILE.jsonl --games N [--rates R0,R1,...]
//!            [--k 8] [--worlds 64] [--horizon 8] [--threads 8] [--seed 1]
//!            [--world-batch 8]
//! ```
//!
//! Plays N games of NET against itself (moves sampled at temperature 1). Each
//! decision of kind i with a real choice becomes a root with probability Ri (the
//! last rate covers the remaining kinds). At a root, the K likeliest moves are
//! each played out in the same W sampled worlds, every seat then playing the
//! net's likeliest move to the end of the game.
//!
//! One JSON line per root:
//! - `game`, `step`, `kind`, `phase`, `rate`, `n_legal`, `value` (the net's
//!   margin for the mover), `prior` and `names` of the moves tried, `played` (the
//!   move the game went on with: its index among those tried, or null);
//! - `z[move][world]`: the mover's final margin;
//! - `n[move][world]`: decisions played;
//! - `v[move][world][d-1]`: the net's margin at the mover's first decision of
//!   phase (turn) root + d, for d = 1..horizon; null if there was none.
//!
//! A game's last line is `{"game": i, "done": true}`. Running the same
//! command again skips the games that have one and replaces the others.

use crate::cli::{die, Args};
use crate::game::{Game, Spec};
use crate::nn::{softmax, Net, Scratch};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::collections::HashSet;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

struct Cfg {
    k: usize,
    worlds: usize,
    batch: usize,
    horizon: usize,
    rates: Vec<f64>,
}

fn margin_row(net: &Net, g: &impl Game, row: &[f32], mover: usize) -> f32 {
    let n = g.n_players() as usize;
    let mut v = row[..n].to_vec();
    if net.residual {
        let mut base = vec![0.0f32; n];
        g.baseline(&mut base);
        for (r, x) in v.iter_mut().enumerate() {
            *x += base[(mover + r) % n];
        }
    }
    v[0] - v[1..].iter().sum::<f32>() / (n - 1).max(1) as f32
}

/// One playout in progress.
struct Sim<G> {
    g: G,
    slot: usize,
    steps: u32,
    seen: u32,
}

/// Play out `cands` of the root `g` (seat `p`) in `cfg.worlds` shared worlds.
/// Returns z, n and v, indexed [cand * worlds + world] (v also by horizon).
fn play_out<G: Game>(spec: &Spec, net: &Net, g: &G, p: u8, cands: &[u16], cfg: &Cfg, rng: &mut SmallRng, sc: &mut Scratch) -> (Vec<f32>, Vec<u32>, Vec<f32>) {
    let (k, w, h) = (cands.len(), cfg.worlds, cfg.horizon);
    let (mut z, mut n, mut v) = (vec![0f32; k * w], vec![0u32; k * w], vec![f32::NAN; k * w * h]);
    let (mut logits, mut value, mut legal) = (Vec::new(), Vec::new(), Vec::<Vec<u16>>::new());
    let start = g.phase();
    let mut from = 0;
    while from < w {
        let to = (from + cfg.batch).min(w);
        let mut sims: Vec<Sim<G>> = Vec::new();
        for wi in from..to {
            let world = crate::search::imagined(net, g, p, rng);
            for (c, &a) in cands.iter().enumerate() {
                let mut s = world.clone();
                s.to_move();
                s.apply(a);
                sims.push(Sim { g: s, slot: c * w + wi, steps: 0, seen: start });
            }
        }
        while !sims.is_empty() {
            let mut i = 0;
            while i < sims.len() {
                if sims[i].g.to_move().is_some() {
                    i += 1;
                    continue;
                }
                let s = sims.swap_remove(i);
                let sc = s.g.scores();
                let others: f32 = sc.iter().enumerate().filter(|&(j, _)| j != p as usize).map(|(_, &x)| x).sum();
                z[s.slot] = sc[p as usize] - others / (sc.len() - 1).max(1) as f32;
                n[s.slot] = s.steps;
            }
            if sims.is_empty() {
                break;
            }
            legal.resize_with(sims.len(), Vec::new);
            for (s, l) in sims.iter().zip(legal.iter_mut()) {
                l.clear();
                s.g.legal(l);
            }
            {
                let gs: Vec<&G> = sims.iter().map(|s| &s.g).collect();
                let ls: Vec<&[u16]> = legal[..sims.len()].iter().map(Vec::as_slice).collect();
                net.evaluate(&gs, &ls, sc, &mut logits, &mut value);
            }
            let mut o = 0;
            for (i, s) in sims.iter_mut().enumerate() {
                let l = &legal[i];
                let lg = &logits[o..o + l.len()];
                o += l.len();
                let now = s.g.phase();
                if now > s.seen && s.g.mover() == Some(p) {
                    s.seen = now;
                    let d = (now - start) as usize;
                    if d <= h {
                        v[s.slot * h + d - 1] = margin_row(net, &s.g, &value[i * spec.max_players..(i + 1) * spec.max_players], p as usize);
                    }
                }
                let best = (0..lg.len()).fold(0, |b, j| if lg[j] > lg[b] { j } else { b });
                s.g.apply(l[best]);
                s.steps += 1;
            }
        }
        from = to;
    }
    (z, n, v)
}

fn round(x: f32) -> serde_json::Value {
    if x.is_nan() {
        serde_json::Value::Null
    } else {
        ((x as f64 * 1000.0).round() / 1000.0).into()
    }
}

pub fn main<G: Game>(a: &Args) {
    let spec = G::spec();
    let net = Net::load_for::<G>(a.req("net"), &spec).unwrap_or_else(|e| die(&e.to_string()));
    let games: usize = a.num("games", 100);
    let threads: usize = a.num("threads", 8);
    let seed: u64 = a.num("seed", 1);
    let players: u8 = a.num("players", 2);
    let rates: Vec<f64> = a.get("rates").unwrap_or("0.03").split(',').map(|x| x.parse().unwrap_or_else(|_| die("bad --rates"))).collect();
    let cfg = Cfg { k: a.num("k", 8), worlds: a.num("worlds", 64), batch: a.num("world-batch", 8usize).max(1), horizon: a.num("horizon", 8), rates };
    let out = std::path::PathBuf::from(a.req("out"));

    // Keep the games already finished.
    let old = std::fs::read_to_string(&out).unwrap_or_default();
    let game_of = |l: &str| serde_json::from_str::<serde_json::Value>(l).ok().map(|v| (v["game"].as_u64().unwrap_or(u64::MAX) as usize, v["done"] == true));
    let done: HashSet<usize> = old.lines().filter_map(game_of).filter(|x| x.1).map(|x| x.0).collect();
    let tmp = out.with_extension("tmp");
    {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp).unwrap_or_else(|e| die(&e.to_string())));
        for l in old.lines().filter(|l| game_of(l).is_some_and(|(g, _)| done.contains(&g))) {
            writeln!(f, "{l}").unwrap_or_else(|e| die(&e.to_string()));
        }
        f.flush().unwrap_or_else(|e| die(&e.to_string()));
    }
    std::fs::rename(&tmp, &out).unwrap_or_else(|e| die(&e.to_string()));
    let file = Mutex::new(std::fs::OpenOptions::new().append(true).open(&out).unwrap_or_else(|e| die(&e.to_string())));
    let next = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            std::thread::Builder::new().stack_size(crate::cli::STACK).spawn_scoped(sc, || {
                let mut scratch = Scratch::default();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= games {
                        break;
                    }
                    if done.contains(&i) {
                        continue;
                    }
                    let mut lines = one_game::<G>(&spec, &net, i, players, seed, &cfg, &mut scratch);
                    lines.push_str(&format!("{}\n", serde_json::json!({"game": i, "done": true})));
                    let mut f = file.lock().unwrap();
                    f.write_all(lines.as_bytes()).and_then(|_| f.flush()).unwrap_or_else(|e| die(&e.to_string()));
                }
            }).expect("spawn");
        }
    });
}

fn one_game<G: Game>(spec: &Spec, net: &Net, i: usize, players: u8, seed: u64, cfg: &Cfg, sc: &mut Scratch) -> String {
    // The game's own streams, so its roots don't depend on how they are searched.
    let mut rng = SmallRng::seed_from_u64(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (i as u64).wrapping_mul(0xd134_2543_de82_ef95));
    let mut g = G::new(players, rng.gen());
    for s in 0..players {
        g.set_mode(s, net.mode);
    }
    let (mut legal, mut logits, mut value, mut probs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut out = String::new();
    let mut step = 0;
    while let Some(p) = g.to_move() {
        legal.clear();
        g.legal(&mut legal);
        net.evaluate(&[&g], &[&legal], sc, &mut logits, &mut value);
        softmax(&logits, 1.0, &mut probs);
        let root_value = margin_row(net, &g, &value, p as usize);
        let kind = g.decision_kind() as usize;
        let (pick, take, play_seed) = (rng.gen::<f32>(), rng.gen::<f64>(), rng.gen::<u64>());
        let mut x = pick;
        let j = probs.iter().position(|&q| { x -= q; x < 0.0 }).unwrap_or(probs.len() - 1);
        let rate = cfg.rates[kind.min(cfg.rates.len() - 1)];
        if take < rate {
            let mut order: Vec<usize> = (0..legal.len()).collect();
            order.sort_by(|&x, &y| probs[y].total_cmp(&probs[x]));
            order.truncate(cfg.k);
            let cands: Vec<u16> = order.iter().map(|&c| legal[c]).collect();
            let (z, n, v) = play_out(spec, net, &g, p, &cands, cfg, &mut SmallRng::seed_from_u64(play_seed), sc);
            let (w, h) = (cfg.worlds, cfg.horizon);
            let line = serde_json::json!({
                "game": i, "step": step, "kind": kind, "phase": g.phase(), "rate": rate, "n_legal": legal.len(), "value": round(root_value),
                "prior": order.iter().map(|&c| probs[c]).collect::<Vec<f32>>(),
                "names": cands.iter().map(|&c| g.action_name(c)).collect::<Vec<String>>(),
                "played": order.iter().position(|&c| c == j),
                "z": z.chunks(w).map(|c| c.iter().map(|&x| round(x)).collect::<Vec<_>>()).collect::<Vec<_>>(),
                "n": n.chunks(w).collect::<Vec<_>>(),
                "v": v.chunks(w * h).map(|c| c.chunks(h).map(|r| r.iter().map(|&x| round(x)).collect::<Vec<_>>()).collect::<Vec<_>>()).collect::<Vec<_>>(),
            });
            out.push_str(&format!("{line}\n"));
        }
        g.apply(legal[j]);
        step += 1;
    }
    out
}

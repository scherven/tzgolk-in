//! `birdrank` -- what the AI thinks of each bird: play games with an agent
//! and log, per bird, how its search treats the bird (tools/bird_rank.py
//! turns the log into 0-100 rankings for the GUI).
//!
//!     birdrank --agent SPEC --games N --out FILE.jsonl [--threads 2]
//!              [--players 4] [--sets all] [--seed 1]
//!
//! One JSON line per finished game, appended and flushed, so an interrupted
//! run keeps every finished game; rerunning the same command plays only the
//! games not yet in FILE (by game index). Ctrl-C finishes nothing more.
//!
//! Per game, per bird that came up (`b` maps card id -> counters, see BIRD
//! below), from the seat that faced the choice:
//! - play: decisions where it could be played (the action choice, where a
//!   bird is played by naming it, or a power's PlayPick): visit share, 1/options (the share a no-preference search would
//!   give), chosen or not, and its search value minus the root's;
//! - tray: draw decisions where it sat in the tray (DrawCards): same;
//! - setup: dealt at setup, kept or discarded;
//! - end: on a mat at the end, with that seat's utility and score margin.
//!
//! Agents that do not search (policy:NET) give the net's priors as shares.

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use wingspan::agent::{self, AgentSpec};
use wingspan::engine::{self, Node};
use wingspan::frame::{Frame, Step};
use wingspan::ids::*;
use wingspan::mcts::Utility;

/// Counters per bird per game (indices into the array).
const PLAY_N: usize = 0; // decisions where it could be played
const PLAY_SHARE: usize = 1; // sum of its visit share
const PLAY_UNIF: usize = 2; // sum of 1/options
const PLAY_CHOSEN: usize = 3; // times played from such a decision
const PLAY_QADV: usize = 4; // sum of (Q - root value), options with >= 5 visits
const PLAY_QN: usize = 5;
const TRAY_N: usize = 6;
const TRAY_SHARE: usize = 7;
const TRAY_UNIF: usize = 8;
const TRAY_TAKEN: usize = 9;
const DEALT: usize = 10;
const KEPT: usize = 11;
const ENDED: usize = 12; // on a mat at the end
const END_UTIL: usize = 13; // sum of the owner's final utility
const END_MARGIN: usize = 14; // sum of owner's score minus the table mean
const N: usize = 15;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    if args.iter().any(|a| a == "--cards") {
        // Card data for tools/bird_rank.py's ranking page (the GUI's /api/cards).
        println!("{}", wingspan::ui::session::cards_json());
        return;
    }
    let Some(spec) = get("--agent") else {
        eprintln!("usage: birdrank --agent SPEC --games N --out FILE.jsonl [--threads 2] [--players 4] [--sets all] [--seed 1]");
        std::process::exit(2)
    };
    let games: usize = get("--games").and_then(|v| v.parse().ok()).unwrap_or(200);
    let threads: usize = get("--threads").and_then(|v| v.parse().ok()).unwrap_or(2);
    let players: u8 = get("--players").and_then(|v| v.parse().ok()).unwrap_or(4);
    let seed: u64 = get("--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let sets = agent::parse_sets(&get("--sets").unwrap_or_else(|| "all".into())).unwrap_or_else(|e| {
        eprintln!("birdrank: {e}");
        std::process::exit(2)
    });
    let out = get("--out").unwrap_or_else(|| "birdrank.jsonl".into());
    let spec = AgentSpec::parse(&spec, Utility::default()).unwrap_or_else(|e| {
        eprintln!("birdrank: {e}");
        std::process::exit(2)
    });

    // Resume: game indices already in the file.
    let mut done = HashSet::new();
    if let Ok(t) = std::fs::read_to_string(&out) {
        for l in t.lines() {
            if let Some(i) = l.strip_prefix("{\"game\":").and_then(|r| r.split(',').next()).and_then(|x| x.parse::<usize>().ok()) {
                done.insert(i);
            }
        }
    }
    let todo: Vec<usize> = (0..games).filter(|i| !done.contains(i)).collect();
    eprintln!("birdrank: {} games in {out}, playing {} more on {threads} threads", done.len(), todo.len());
    let todo = Arc::new(todo);
    let next = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    {
        let stop = stop.clone();
        let _ = ctrlc_like(move || stop.store(true, Ordering::SeqCst));
    }
    let file = Arc::new(Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(&out).expect("open --out")));
    let t0 = std::time::Instant::now();
    let finished = Arc::new(AtomicUsize::new(0));
    let hs: Vec<_> = (0..threads)
        .map(|_| {
            let (todo, next, stop, file, spec, finished) = (todo.clone(), next.clone(), stop.clone(), file.clone(), spec.clone(), finished.clone());
            std::thread::spawn(move || loop {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let k = next.fetch_add(1, Ordering::SeqCst);
                let Some(&gi) = todo.get(k) else { return };
                let gseed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(gi as u64);
                let line = play(&spec, players, sets, gi, gseed);
                let mut f = file.lock().unwrap();
                f.write_all(line.as_bytes()).unwrap();
                f.flush().unwrap();
                let n = finished.fetch_add(1, Ordering::SeqCst) + 1;
                if n % 10 == 0 {
                    let el = t0.elapsed().as_secs_f64();
                    eprintln!("birdrank: {n}/{} games, {:.0} games/h", todo.len(), n as f64 / el * 3600.0);
                }
            })
        })
        .collect();
    for h in hs {
        let _ = h.join();
    }
    eprintln!("birdrank: done ({} new games)", finished.load(Ordering::SeqCst));
}

/// SIGINT/SIGTERM -> `f` (no dependency: a thread polling a flag set by libc).
fn ctrlc_like<F: Fn() + Send + 'static>(f: F) -> Option<()> {
    static HIT: AtomicBool = AtomicBool::new(false);
    extern "C" fn on(_: i32) {
        HIT.store(true, Ordering::SeqCst);
    }
    extern "C" {
        fn signal(sig: i32, h: extern "C" fn(i32)) -> usize;
    }
    unsafe {
        signal(2, on);
        signal(15, on);
    }
    std::thread::spawn(move || loop {
        if HIT.load(Ordering::SeqCst) {
            eprintln!("birdrank: stopping after the games in flight");
            f();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    });
    Some(())
}

fn play(spec: &AgentSpec, players: u8, sets: u16, gi: usize, gseed: u64) -> String {
    let mut rng = SmallRng::seed_from_u64(gseed);
    let mut ps: Vec<_> = (0..players).map(|p| spec.player(rng.gen::<u64>() ^ p as u64)).collect();
    let mut s = engine::new_game(agent::game_config(players, sets));
    let mut b: BTreeMap<u16, [f64; N]> = BTreeMap::new();
    let mut dealt: [Option<Vec<u16>>; MAX_PLAYERS] = Default::default();
    let mut kept_done = [false; MAX_PLAYERS];
    let searches = matches!(spec.kind, agent::Kind::MctsRollout | agent::Kind::MctsUniform | agent::Kind::MctsNet(_));
    loop {
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, o);
            }
            Node::Decision(m) => {
                let frame = *s.stack.top().unwrap();
                // Setup: remember the dealt hand; once setup is over, what stayed.
                if let Frame::SetupDiscardBird { p, .. } = frame {
                    if dealt[p.idx()].is_none() {
                        dealt[p.idx()] = Some(s.player(p).hand.iter().map(|c| c.0).collect());
                    }
                }
                if !s.stack.iter().any(|f| matches!(f, Frame::SetupDone)) {
                    for q in s.seats() {
                        if let (Some(d), false) = (&dealt[q.idx()], kept_done[q.idx()]) {
                            for &c in d {
                                let e = b.entry(c).or_insert([0.0; N]);
                                e[DEALT] += 1.0;
                                e[KEPT] += s.player(q).hand.iter().any(|x| x.0 == c) as u8 as f64;
                            }
                            kept_done[q.idx()] = true;
                        }
                    }
                }
                let legal = engine::legal_steps(&s);
                let kind = match frame {
                    // A bird is played by naming it at the action choice (or at a
                    // power's "play another bird").
                    Frame::ChooseAction | Frame::PlayPick { .. } => Some((PLAY_N, PLAY_SHARE, PLAY_UNIF, PLAY_CHOSEN)),
                    Frame::DrawCards { .. } => Some((TRAY_N, TRAY_SHARE, TRAY_UNIF, TRAY_TAKEN)),
                    _ => None,
                };
                let step = if legal.len() == 1 {
                    legal[0]
                } else if searches {
                    let sims = ps[m.idx()].default_sims();
                    let r = ps[m.idx()].search(&s, sims, false).unwrap();
                    let st = r.best();
                    if let Some((n_i, sh_i, un_i, ch_i)) = kind {
                        let tot: u32 = r.steps.iter().map(|x| x.1).sum();
                        let k = legal.len() as f64;
                        for &(x, v, q) in &r.steps {
                            if let Step::Card(c) = x {
                                let e = b.entry(c.0).or_insert([0.0; N]);
                                e[n_i] += 1.0;
                                e[sh_i] += if tot > 0 { v as f64 / tot as f64 } else { 0.0 };
                                e[un_i] += 1.0 / k;
                                e[ch_i] += (x == st) as u8 as f64;
                                if n_i == PLAY_N && v >= 5 {
                                    e[PLAY_QADV] += (q - r.root_value) as f64;
                                    e[PLAY_QN] += 1.0;
                                }
                            }
                        }
                    }
                    st
                } else {
                    let st = ps[m.idx()].act(&s);
                    if let (Some((n_i, _, un_i, ch_i)), agent::Kind::Policy(net)) = (kind, &spec.kind) {
                        let mut sc = wingspan::nn::Scratch::default();
                        let e = net.evaluate(&s, m, &legal, &mut sc);
                        let k = legal.len() as f64;
                        for (i, &x) in legal.iter().enumerate() {
                            if let Step::Card(c) = x {
                                let en = b.entry(c.0).or_insert([0.0; N]);
                                en[n_i] += 1.0;
                                en[n_i + 1] += e.priors[i] as f64;
                                en[un_i] += 1.0 / k;
                                en[ch_i] += (x == st) as u8 as f64;
                            }
                        }
                    }
                    st
                };
                engine::apply_step(&mut s, step);
            }
        }
    }
    let util = Utility::default().terminal(&s);
    let sc = wingspan::score::scores(&s);
    let n = s.n() as usize;
    let mean = sc[..n].iter().map(|&x| x as f64).sum::<f64>() / n as f64;
    for q in s.seats() {
        let pl = s.player(q);
        for h in 0..3 {
            for c in 0..pl.row_len[h] as usize {
                let e = b.entry(pl.mat[h][c].bird).or_insert([0.0; N]);
                e[ENDED] += 1.0;
                e[END_UTIL] += util[q.idx()] as f64;
                e[END_MARGIN] += sc[q.idx()] as f64 - mean;
            }
        }
    }
    let mut out = format!("{{\"game\":{gi},\"seed\":{gseed},\"players\":{n},\"scores\":{:?},\"b\":{{", &sc[..n]);
    let mut first = true;
    for (id, v) in &b {
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str(&format!("\"{id}\":["));
        for (j, x) in v.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            if x.fract() == 0.0 {
                out.push_str(&format!("{}", *x as i64));
            } else {
                out.push_str(&format!("{x:.4}"));
            }
        }
        out.push(']');
    }
    out.push_str("}}\n");
    out
}

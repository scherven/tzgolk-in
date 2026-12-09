//! PPO self-play collection: games played by sampling the network's policy
//! (no search), every seat the same net, one record per decision with a
//! choice. The record format is self-play's (train/replay.py reads it): the
//! policy target lists every legal step with 0 visits except the step taken
//! (1 visit), `sims` is 1, and `root_value` is the mover's value-head share.
//!
//!     ppo_collect --net NET.safetensors --out DIR --games N
//!                 [--threads 12] [--seed 1] [--temp 1.0] [--players 2] [--sets core]
//!                 [--past NET2.safetensors --past-prob 0.2] [--birds-only]
//!
//! --past: with probability --past-prob a game seats NET2 in one seat
//! (uniform); its decisions are not recorded (an opponent pool of earlier
//! nets). The directory is written complete or marked incomplete: DIR/done
//! appears only after every game is on disk, so a caller that finds no `done`
//! should delete DIR and collect again. Ctrl-C: stop after the games in flight.
//!
//! Bird log (for bird rankings, tools/bird_value.py): DIR/birds-SEED-TT.jsonl,
//! one line per game: {"seed","n","first","past":seat|null,"scores":[..],
//! "seats":[{"dealt":[..],"kept":[..],"drawn":[[bird,round,src]],"played":[[bird,round]]}]}
//! by absolute seat; card ids are bird ids; `dealt` = the setup hand (5),
//! `kept` = the hand after the setup discards; `drawn` = birds that entered
//! the hand after setup, src 0 = blind from the deck, 1 = from the tray;
//! `played` = birds that went onto the mat: [bird, round (0-3), habitat (0-2)].
//! Also (all small): game "goals" = the 4 round goals as GOAL_TILES index*2 +
//! side (birdrank --cards lists them); per seat "bd" = the 2 dealt bonus
//! cards, "bk" = the bonus card kept, "bx" = [[bonus, round]] gained later,
//! "food" = food tokens after setup (by type), "act" = the action of each
//! turn, 0 play / 1 food / 2 eggs / 3 cards, rounds separated by '|',
//! "v" = the net's predicted final margin (score head) at the seat's first
//! turn of each round, "pts" = final points [birds, bonus, goals, eggs,
//! cached, tucked], "gp" = round-goal points per round.
//! --birds-only: write only the bird log (no training records), for large
//! ranking runs; existing birds-*.jsonl games are not skipped, so use a new DIR.

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use wingspan::agent;
use wingspan::encode::{encode, rel_action_id};
use wingspan::cardset::CardSet;
use wingspan::engine::{self, Node};
use wingspan::frame::Frame;
use wingspan::state::GameState;
use wingspan::nn::{BatchScratch, Net};
use wingspan::record::{self, Pending, ShardWriter};
use wingspan::score;

/// Per-seat bird events of one game (the bird log).
#[derive(Default, Clone)]
struct SeatLog {
    dealt: Vec<u16>,
    kept: Vec<u16>,
    drawn: Vec<(u16, u8, u8)>,
    played: Vec<(u16, u8, u8)>,
    bdealt: Vec<u8>,
    bkept: Vec<u8>,
    bx: Vec<(u8, u8)>,
    food: Vec<u8>,
    act: Vec<(u8, u8)>,
    v: [Option<f32>; 4],
}

struct Snap {
    hand: Vec<CardSet>,
    mat: Vec<CardSet>,
    tray: [u16; 3],
    bonus: Vec<wingspan::cardset::BonusSet>,
}

fn snap(s: &GameState) -> Snap {
    let n = s.n() as usize;
    let mut mat = vec![CardSet::EMPTY; n];
    for p in 0..n {
        for row in s.players[p].mat.iter() {
            for slot in row.iter() {
                if slot.bird != wingspan::state::NO_BIRD {
                    mat[p].insert(wingspan::ids::CardId(slot.bird));
                }
            }
        }
    }
    Snap { hand: (0..n).map(|p| s.players[p].hand).collect(), mat, tray: s.tray, bonus: (0..n).map(|p| s.players[p].bonus).collect() }
}

fn in_setup(s: &GameState) -> bool {
    s.stack.iter().any(|f| matches!(f, Frame::SetupDone))
}

/// Record what changed between `prev` and the state now.
fn log_diff(prev: &Snap, s: &GameState, setup: bool, log: &mut [SeatLog]) {
    let now = snap(s);
    for p in 0..log.len() {
        for c in now.hand[p].iter() {
            if !prev.hand[p].contains(c) {
                if setup {
                    log[p].dealt.push(c.0);
                } else {
                    let src = prev.tray.contains(&c.0) as u8;
                    log[p].drawn.push((c.0, s.round.min(3), src));
                }
            }
        }
        for c in now.mat[p].iter() {
            if !prev.mat[p].contains(c) {
                let h = (0..3).find(|&h| s.players[p].mat[h].iter().any(|sl| sl.bird == c.0)).unwrap_or(3) as u8;
                log[p].played.push((c.0, s.round.min(3), h));
            }
        }
        for b in now.bonus[p].iter() {
            if !prev.bonus[p].contains(b) {
                if setup {
                    log[p].bdealt.push(b.0);
                } else {
                    log[p].bx.push((b.0, s.round.min(3)));
                }
            }
        }
    }
}

fn log_json(seed: u64, s: &GameState, past: Option<usize>, log: &[SeatLog]) -> String {
    let j = |v: &[u16]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    let seats: Vec<String> = log
        .iter()
        .map(|l| {
            let dr: Vec<String> = l.drawn.iter().map(|(b, r, src)| format!("[{b},{r},{src}]")).collect();
            let pl: Vec<String> = l.played.iter().map(|(b, r, h)| format!("[{b},{r},{h}]")).collect();
            let j8 = |v: &[u8]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
            let bx: Vec<String> = l.bx.iter().map(|(b, r)| format!("[{b},{r}]")).collect();
            let mut act = String::new();
            for r in 0..4u8 {
                if r > 0 {
                    act.push('|');
                }
                act.extend(l.act.iter().filter(|x| x.1 == r).map(|x| (b'0' + x.0) as char));
            }
            let v: Vec<String> = l.v.iter().map(|x| x.map(|f| format!("{f:.1}")).unwrap_or_else(|| "null".into())).collect();
            let p = log.iter().position(|x| std::ptr::eq(x, l)).unwrap();
            let bk = score::breakdown(s, wingspan::ids::Seat(p as u8));
            let gp = &s.players[p].goal_points;
            format!(
                "{{\"dealt\":[{}],\"kept\":[{}],\"drawn\":[{}],\"played\":[{}],\"bd\":[{}],\"bk\":[{}],\"bx\":[{}],\"food\":[{}],\"act\":\"{act}\",\"v\":[{}],\"pts\":[{},{},{},{},{},{}],\"gp\":[{},{},{},{}]}}",
                j(&l.dealt), j(&l.kept), dr.join(","), pl.join(","), j8(&l.bdealt), j8(&l.bkept), bx.join(","), j8(&l.food), v.join(","),
                bk.birds, bk.bonus, bk.goals, bk.eggs, bk.cached, bk.tucked, gp[0], gp[1], gp[2], gp[3]
            )
        })
        .collect();
    let sc = score::scores(s);
    let n = s.n() as usize;
    let goals: Vec<String> = s.goals.iter().map(|g| goal_index(*g).to_string()).collect();
    format!(
        "{{\"seed\":{seed},\"n\":{n},\"first\":{},\"past\":{},\"goals\":[{}],\"scores\":[{}],\"seats\":[{}]}}",
        s.first.0,
        past.map(|p| p.to_string()).unwrap_or_else(|| "null".into()),
        goals.join(","),
        sc[..n].iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","),
        seats.join(",")
    )
}

/// A round goal as GOAL_TILES index * 2 + side (0 = first goal of the tile).
fn goal_index(g: wingspan::data::Goal) -> i32 {
    for (i, t) in wingspan::data::GOAL_TILES.iter().enumerate() {
        if t.1 == g {
            return 2 * i as i32;
        }
        if t.2 == g {
            return 2 * i as i32 + 1;
        }
    }
    -1
}

fn main() {
    if let Err(e) = run() {
        eprintln!("ppo_collect: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    record::install_signal_handlers();
    if std::env::var_os("VECLIB_MAXIMUM_THREADS").is_none() {
        std::env::set_var("VECLIB_MAXIMUM_THREADS", "1");
    }
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let num = |k: &str, d: f64| -> Result<f64, String> {
        get(k).map(|v| v.parse().map_err(|_| format!("bad {k} {v:?}"))).unwrap_or(Ok(d))
    };
    let net = Arc::new(Net::load(get("--net").ok_or("--net required")?).map_err(|e| e.to_string())?);
    let past = match get("--past") {
        Some(p) => Some(Arc::new(Net::load(p).map_err(|e| e.to_string())?)),
        None => None,
    };
    let past_prob = num("--past-prob", 0.0)? as f32;
    let out = PathBuf::from(get("--out").ok_or("--out required")?);
    let games = num("--games", 1000.0)? as u64;
    let threads = num("--threads", 12.0)? as u64;
    let seed = num("--seed", 1.0)? as u64;
    let temp = num("--temp", 1.0)? as f32;
    let players = num("--players", 2.0)? as u8;
    let sets = agent::parse_sets(&get("--sets").unwrap_or_else(|| "core".into()))?;
    let cfg = agent::game_config(players, sets);
    let birds_only = a.iter().any(|x| x == "--birds-only");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    record::atomic_write(&out.join("schema.json"), &record::schema_json()).map_err(|e| e.to_string())?;
    let claimed = Arc::new(AtomicU64::new(0));
    let recs = Arc::new(AtomicU64::new(0));
    let done_games = Arc::new(AtomicU64::new(0));
    let t0 = Instant::now();
    let mut hs = Vec::new();
    for t in 0..threads {
        let (net, past, out) = (net.clone(), past.clone(), out.clone());
        let (claimed, recs, done_games) = (claimed.clone(), recs.clone(), done_games.clone());
        hs.push(std::thread::spawn(move || -> Result<(), String> {
            let mut rng = SmallRng::seed_from_u64(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ t);
            let mut sc = BatchScratch::default();
            let path = out.join(format!("shard-{seed}-{t:02}.wsr"));
            let mut w = ShardWriter::create(&path).map_err(|e| e.to_string())?;
            let bpath = out.join(format!("birds-{seed}-{t:02}.jsonl"));
            let mut bw = std::io::BufWriter::new(std::fs::File::create(&bpath).map_err(|e| e.to_string())?);
            loop {
                if record::stop_requested() || claimed.fetch_add(1, Ordering::SeqCst) >= games {
                    bw.flush().map_err(|e| e.to_string())?;
                    return Ok(());
                }
                let game_seed: u64 = rng.gen();
                let mut g = SmallRng::seed_from_u64(game_seed);
                let mut s = engine::new_game(cfg);
                let past_seat = match &past {
                    Some(_) if g.gen::<f32>() < past_prob => Some(g.gen_range(0..players as usize)),
                    _ => None,
                };
                let mut pend: Vec<Pending> = Vec::new();
                let mut blog = vec![SeatLog::default(); players as usize];
                let mut setup = true;
                let mut prev = snap(&s);
                loop {
                    let now_setup = in_setup(&s);
                    if setup && !now_setup {
                        for p in 0..players as usize {
                            blog[p].kept = s.players[p].hand.iter().map(|c| c.0).collect();
                            blog[p].bkept = s.players[p].bonus.iter().map(|b| b.0).collect();
                            blog[p].food = s.players[p].food[..5].to_vec();
                        }
                    }
                    setup = now_setup;
                    match engine::node(&s) {
                        Node::Terminal => break,
                        Node::Chance => {
                            let o = engine::sample_chance(&s, &mut g);
                            engine::apply_chance(&mut s, o);
                            log_diff(&prev, &s, setup, &mut blog);
                            prev = snap(&s);
                        }
                        Node::Decision(m) => {
                            let legal = engine::legal_steps(&s);
                            if legal.len() == 1 {
                                engine::apply_step(&mut s, legal[0]);
                                log_diff(&prev, &s, setup, &mut blog);
                                prev = snap(&s);
                                continue;
                            }
                            let use_past = past_seat == Some(m.idx());
                            let nn = if use_past { past.as_ref().unwrap() } else { &net };
                            let e = nn.evaluate_batch(&[(&s, m, &legal[..])], &mut sc).pop().unwrap();
                            let choose = matches!(s.stack.top(), Some(Frame::ChooseAction));
                            if choose {
                                let r = s.round.min(3) as usize;
                                if blog[m.idx()].v[r].is_none() {
                                    let n = players as usize;
                                    let others: f32 = (0..n).filter(|&q| q != m.idx()).map(|q| e.score[q]).sum::<f32>() / (n - 1) as f32;
                                    blog[m.idx()].v[r] = Some(e.score[m.idx()] - others);
                                }
                            }
                            // Sample from priors^(1/temp).
                            let w8: Vec<f32> = e.priors.iter().map(|&p| p.max(1e-12).powf(1.0 / temp)).collect();
                            let z: f32 = w8.iter().sum();
                            let mut x = g.gen::<f32>() * z;
                            let mut i = 0;
                            while i + 1 < legal.len() && x >= w8[i] {
                                x -= w8[i];
                                i += 1;
                            }
                            if !use_past {
                                pend.push(Pending {
                                    obs: encode(&s, m),
                                    n_players: s.n(),
                                    mover: m.0,
                                    sims: 1,
                                    root_value: e.value[m.idx()],
                                    policy: legal.iter().enumerate().map(|(j, &st)| (rel_action_id(st, m, s.n()), (j == i) as u32)).collect(),
                                });
                            }
                            if choose {
                                let a = match legal[i] {
                                    wingspan::frame::Step::Action(a) => a,
                                    _ => 0,
                                };
                                blog[m.idx()].act.push((a, s.round.min(3)));
                            }
                            engine::apply_step(&mut s, legal[i]);
                            log_diff(&prev, &s, setup, &mut blog);
                            prev = snap(&s);
                        }
                    }
                }
                if !pend.is_empty() && !birds_only {
                    let bytes = record::encode_game(game_seed, &pend, &score::win_share(&s), &score::scores(&s));
                    w.write_game(&bytes).map_err(|e| e.to_string())?;
                    recs.fetch_add(pend.len() as u64, Ordering::Relaxed);
                }
                writeln!(bw, "{}", log_json(game_seed, &s, past_seat, &blog)).map_err(|e| e.to_string())?;
                let d = done_games.fetch_add(1, Ordering::SeqCst) + 1;
                if d % 1000 == 0 {
                    eprintln!("  {d} games, {} records, {:.0}s", recs.load(Ordering::Relaxed), t0.elapsed().as_secs_f32());
                }
            }
        }));
    }
    for h in hs {
        h.join().map_err(|_| "a collector thread panicked".to_string())??;
    }
    let d = done_games.load(Ordering::SeqCst);
    let secs = t0.elapsed().as_secs_f64();
    let summary = format!(
        "{{\"games\":{d},\"records\":{},\"seconds\":{secs:.1},\"games_per_hour\":{:.0}}}",
        recs.load(Ordering::SeqCst),
        d as f64 / secs.max(1e-9) * 3600.0
    );
    if d >= games && !record::stop_requested() {
        record::atomic_write(&out.join("done"), &summary).map_err(|e| e.to_string())?;
    }
    eprintln!("ppo_collect: {summary}");
    Ok(())
}

//! Paired probes: what a choice or a resource is worth, in final points, under
//! one net's play. Each probe plays a self-play game to a random eligible
//! point, then plays the rest of the game once per arm from that same state
//! with the same random stream (common random numbers), so arms differ only
//! by the probed change. tools/probe_stats.py turns the arms into values.
//!
//!     probe --net NET.safetensors --kind KIND --probes N --out FILE.jsonl
//!           [--threads 12] [--seed 1] [--temp 1.0] [--players 4] [--sets core]
//!
//! Kinds (arms in brackets; "net" = the net's own unconstrained choice):
//!   action   a turn's action [net, play, food, eggs, cards]; a forced class
//!            is played by the net within it (which bird, which dice...).
//!   habitat  where a bird with two or more legal habitats goes [net, forest,
//!            grassland, wetland].
//!   draw     a card pick of the draw-cards action [net, deck, tray, stop].
//!   dice     a die pick of the gain-food action [net, die, reset, stop].
//!   bonus    the row's bonus conversions (bird for a die, food for an egg,
//!            egg for a card) [net, yes, no].
//!   brown    whether to use an optional brown power [net, yes, no].
//!   gift     at the start of a turn the seat gets one more resource [none,
//!            invertebrate, seed, fish, fruit, rodent, egg, card].
//! The probe point is uniform over the game's eligible points (the game is
//! played once to count them, then replayed, which is deterministic). Arms
//! that are not possible there are left out.
//!
//! Output, one line per probe: {"i","k","n","q" (probed seat),"r" (round 0-3),
//! "t" (turns taken this round, all seats),"f" (frame, bonus kind only),
//! "x":[forest,grassland,wetland birds, hand, food, eggs, cubes left],
//! "p":{class: the net's probability mass} (not for gift),"a":{arm: [final
//! scores by seat]}}. Probe i's game depends only on (--seed, i), so a rerun
//! with the same --out skips probes already in the file (resume); Ctrl-C
//! stops after the probes in flight.

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::collections::HashSet;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use wingspan::agent;
use wingspan::engine::{self, Node};
use wingspan::frame::{DrawDest, Frame, Step};
use wingspan::ids::{Food, Seat};
use wingspan::nn::{BatchScratch, Net};
use wingspan::record;
use wingspan::score;
use wingspan::state::{GameState, NO_BIRD};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Action,
    Habitat,
    Draw,
    Dice,
    Bonus,
    Brown,
    Gift,
}

const GIFTS: [&str; 8] = ["none", "invertebrate", "seed", "fish", "fruit", "rodent", "egg", "card"];

/// The class of `step` at the decision on top of `s`, for `kind`; None = the
/// decision is not one this kind probes.
fn class(kind: Kind, s: &GameState, step: Step) -> Option<&'static str> {
    let top = s.stack.top()?;
    match (kind, top) {
        (Kind::Action | Kind::Gift, Frame::ChooseAction) => Some(match step {
            Step::Card(_) => "play",
            Step::Action(1) => "food",
            Step::Action(2) => "eggs",
            Step::Action(3) => "cards",
            _ => "other",
        }),
        (Kind::Habitat, Frame::PlayHabitat { .. }) => match step {
            Step::Habitat(h) => Some(["forest", "grassland", "wetland"][h as usize]),
            _ => Some("other"),
        },
        (Kind::Draw, Frame::DrawCards { stop: true, .. }) => Some(match step {
            Step::Deck => "deck",
            Step::Card(_) => "tray",
            Step::Stop => "stop",
            _ => "other",
        }),
        (Kind::Dice, Frame::TakeDice { action: true, .. }) => Some(match step {
            Step::Die(..) => "die",
            Step::Reset => "reset",
            Step::Stop => "stop",
            _ => "other",
        }),
        (Kind::Bonus, Frame::FoodBonus { .. } | Frame::EggBonus { .. } | Frame::CardBonus { .. }) => Some(match step {
            Step::Stop | Step::No => "no",
            _ => "yes",
        }),
        (Kind::Brown, Frame::OfferBrown { .. }) => Some(match step {
            Step::No | Step::Stop => "no",
            _ => "yes",
        }),
        _ => None,
    }
}

fn frame_name(s: &GameState) -> &'static str {
    match s.stack.top() {
        Some(Frame::FoodBonus { .. }) => "food_bonus",
        Some(Frame::EggBonus { .. }) => "egg_bonus",
        Some(Frame::CardBonus { .. }) => "card_bonus",
        _ => "",
    }
}

/// Is the decision on top of `s` a probe point: two or more classes (gift:
/// any turn start).
fn eligible(kind: Kind, s: &GameState, legal: &[Step]) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for &st in legal {
        match class(kind, s, st) {
            None => return false,
            Some(c) if !seen.contains(&c) => seen.push(c),
            _ => {}
        }
    }
    kind == Kind::Gift || seen.len() >= 2
}

struct Ctx<'a> {
    net: &'a Net,
    sc: BatchScratch,
    temp: f32,
}

impl Ctx<'_> {
    fn priors(&mut self, s: &GameState, m: Seat, legal: &[Step]) -> Vec<f32> {
        self.net.evaluate_batch(&[(s, m, legal)], &mut self.sc).pop().unwrap().priors
    }
    /// Sample an index of `legal` from the priors^(1/temp), among `allowed`.
    fn sample(&self, pri: &[f32], allowed: &[bool], g: &mut SmallRng) -> usize {
        let w: Vec<f32> = pri.iter().zip(allowed).map(|(&p, &a)| if a { p.max(1e-12).powf(1.0 / self.temp) } else { 0.0 }).collect();
        let z: f32 = w.iter().sum();
        let mut x = g.gen::<f32>() * z;
        let mut i = 0;
        while i + 1 < w.len() && (x >= w[i] || w[i] == 0.0) {
            x -= w[i];
            i += 1;
        }
        while !allowed[i] {
            i -= 1; // float round-off at the end
        }
        i
    }
    /// One step of play: chance or a sampled decision. False at the end.
    fn step(&mut self, s: &mut GameState, g: &mut SmallRng) -> bool {
        match engine::node(s) {
            Node::Terminal => false,
            Node::Chance => {
                let o = engine::sample_chance(s, g);
                engine::apply_chance(s, o);
                true
            }
            Node::Decision(m) => {
                let legal = engine::legal_steps(s);
                let i = if legal.len() == 1 {
                    0
                } else {
                    let pri = self.priors(s, m, &legal);
                    self.sample(&pri, &vec![true; legal.len()], g)
                };
                engine::apply_step(s, legal[i]);
                true
            }
        }
    }
    fn finish(&mut self, mut s: GameState, g: &mut SmallRng) -> Vec<u32> {
        while self.step(&mut s, g) {}
        let n = s.n() as usize;
        score::scores(&s)[..n].to_vec()
    }
}

/// Is the current node an eligible probe point?
fn at_point(kind: Kind, s: &GameState) -> bool {
    match engine::node(s) {
        Node::Decision(_) => {
            let legal = engine::legal_steps(s);
            legal.len() >= 2 && eligible(kind, s, &legal)
        }
        _ => false,
    }
}

fn probe(ctx: &mut Ctx, kind: Kind, cfg: wingspan::Config, seed: u64, i: u64) -> Option<String> {
    let game_seed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ i.wrapping_mul(0xD1B5_4A32_D192_ED03);
    // Pass 1: count the eligible points.
    let mut s = engine::new_game(cfg);
    let mut g = SmallRng::seed_from_u64(game_seed);
    let mut e = 0u64;
    loop {
        if at_point(kind, &s) {
            e += 1;
        }
        if !ctx.step(&mut s, &mut g) {
            break;
        }
    }
    if e == 0 {
        return None;
    }
    let k = SmallRng::seed_from_u64(game_seed ^ 0x5151).gen_range(0..e);
    // Pass 2: replay to point k.
    let mut s = engine::new_game(cfg);
    let mut g = SmallRng::seed_from_u64(game_seed);
    let mut c = 0u64;
    loop {
        if at_point(kind, &s) {
            if c == k {
                break;
            }
            c += 1;
        }
        assert!(ctx.step(&mut s, &mut g), "probe: replay diverged");
    }
    let Node::Decision(m) = engine::node(&s) else { unreachable!() };
    let q = if kind == Kind::Gift { s.active } else { m };
    let legal = engine::legal_steps(&s);
    let n = s.n() as usize;
    let pl = s.player(q);
    let food: u32 = pl.food.iter().map(|&x| x as u32).sum();
    let eggs: u32 = pl.mat.iter().flatten().map(|sl| sl.eggs as u32).sum();
    let x = [pl.row_len[0] as u32, pl.row_len[1] as u32, pl.row_len[2] as u32, pl.hand.len(), food, eggs, pl.cubes as u32];
    let cont = game_seed ^ 0xC0FF_EE00_DEAD_BEEF;
    let mut arms: Vec<(String, Vec<u32>)> = Vec::new();
    let mut pmass: Vec<(&str, f32)> = Vec::new();
    if kind == Kind::Gift {
        for (j, name) in GIFTS.iter().enumerate() {
            let mut t = s;
            let mut gb = SmallRng::seed_from_u64(cont);
            match j {
                0 => {}
                1..=5 => t.player_mut(q).food[[Food::Invertebrate, Food::Seed, Food::Fish, Food::Fruit, Food::Rodent][j - 1] as usize] += 1,
                6 => {
                    // One egg on a random bird with room.
                    let mut room = Vec::new();
                    for h in 0..3 {
                        for col in 0..5 {
                            let sl = t.player(q).mat[h][col];
                            if sl.bird != NO_BIRD && sl.eggs < wingspan::data::bird(wingspan::ids::CardId(sl.bird)).egg_limit {
                                room.push((h, col));
                            }
                        }
                    }
                    if room.is_empty() {
                        continue;
                    }
                    let (h, col) = room[SmallRng::seed_from_u64(cont ^ 7).gen_range(0..room.len())];
                    t.player_mut(q).mat[h][col].eggs += 1;
                }
                _ => {
                    t.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(q) });
                    let o = engine::sample_chance(&t, &mut gb);
                    engine::apply_chance(&mut t, o);
                }
            }
            arms.push((name.to_string(), ctx.finish(t, &mut gb)));
        }
    } else {
        let pri = ctx.priors(&s, m, &legal);
        let cls: Vec<&str> = legal.iter().map(|&st| class(kind, &s, st).unwrap()).collect();
        let mut names: Vec<&str> = Vec::new();
        for (j, &c) in cls.iter().enumerate() {
            match pmass.iter_mut().find(|x| x.0 == c) {
                Some(x) => x.1 += pri[j],
                None => pmass.push((c, pri[j])),
            }
            if !names.contains(&c) {
                names.push(c);
            }
        }
        for arm in std::iter::once("net").chain(names.iter().copied()) {
            let allowed: Vec<bool> = cls.iter().map(|&c| arm == "net" || c == arm).collect();
            let mut gb = SmallRng::seed_from_u64(cont);
            let j = ctx.sample(&pri, &allowed, &mut gb);
            let mut t = s;
            engine::apply_step(&mut t, legal[j]);
            let sc = ctx.finish(t, &mut gb);
            let label = if arm == "net" { format!("net:{}", cls[j]) } else { arm.to_string() };
            arms.push((label, sc));
        }
    }
    let j = |v: &[u32]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    let a: Vec<String> = arms.iter().map(|(k, v)| format!("\"{k}\":[{}]", j(v))).collect();
    let p: Vec<String> = pmass.iter().map(|(k, v)| format!("\"{k}\":{v:.3}")).collect();
    let kind_s = ["action", "habitat", "draw", "dice", "bonus", "brown", "gift"][kind as usize];
    Some(format!(
        "{{\"i\":{i},\"k\":\"{kind_s}\",\"n\":{n},\"q\":{},\"r\":{},\"t\":{},\"f\":\"{}\",\"x\":[{}],\"p\":{{{}}},\"a\":{{{}}}}}",
        q.0,
        s.round.min(3),
        s.turns_this_round,
        frame_name(&s),
        j(&x),
        p.join(","),
        a.join(",")
    ))
}

fn main() {
    if let Err(e) = run() {
        eprintln!("probe: {e}");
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
    let kind = match get("--kind").ok_or("--kind required")?.as_str() {
        "action" => Kind::Action,
        "habitat" => Kind::Habitat,
        "draw" => Kind::Draw,
        "dice" => Kind::Dice,
        "bonus" => Kind::Bonus,
        "brown" => Kind::Brown,
        "gift" => Kind::Gift,
        k => return Err(format!("unknown --kind {k}")),
    };
    let probes = num("--probes", 1000.0)? as u64;
    let threads = num("--threads", 12.0)? as u64;
    let seed = num("--seed", 1.0)? as u64;
    let temp = num("--temp", 1.0)? as f32;
    let players = num("--players", 4.0)? as u8;
    let sets = agent::parse_sets(&get("--sets").unwrap_or_else(|| "core".into()))?;
    let cfg = agent::game_config(players, sets);
    let out = get("--out").ok_or("--out required")?;
    let mut done = HashSet::new();
    if let Ok(t) = std::fs::read_to_string(&out) {
        for l in t.lines() {
            if let Some(i) = l.strip_prefix("{\"i\":").and_then(|r| r.split(',').next()).and_then(|x| x.parse::<u64>().ok()) {
                done.insert(i);
            }
        }
    }
    let todo: Arc<Vec<u64>> = Arc::new((0..probes).filter(|i| !done.contains(i)).collect());
    eprintln!("probe: {} probes in {out}, {} to do on {threads} threads", done.len(), todo.len());
    let f = Arc::new(Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(&out).map_err(|e| e.to_string())?));
    let next = Arc::new(AtomicU64::new(0));
    let nd = Arc::new(AtomicU64::new(0));
    let t0 = std::time::Instant::now();
    let mut hs = Vec::new();
    for _ in 0..threads {
        let (net, todo, f, next, nd) = (net.clone(), todo.clone(), f.clone(), next.clone(), nd.clone());
        hs.push(std::thread::spawn(move || -> Result<(), String> {
            let mut ctx = Ctx { net: &net, sc: BatchScratch::default(), temp };
            loop {
                let k = next.fetch_add(1, Ordering::SeqCst) as usize;
                if record::stop_requested() || k >= todo.len() {
                    return Ok(());
                }
                if let Some(line) = probe(&mut ctx, kind, cfg, seed, todo[k]) {
                    let mut w = f.lock().unwrap();
                    writeln!(w, "{line}").map_err(|e| e.to_string())?;
                    w.flush().map_err(|e| e.to_string())?;
                }
                let d = nd.fetch_add(1, Ordering::SeqCst) + 1;
                if d % 500 == 0 {
                    eprintln!("  {d} probes, {:.0}s", t0.elapsed().as_secs_f32());
                }
            }
        }));
    }
    for h in hs {
        h.join().map_err(|_| "a probe thread panicked".to_string())??;
    }
    eprintln!("probe: {} probes in {:.0}s", nd.load(Ordering::SeqCst), t0.elapsed().as_secs_f32());
    if record::stop_requested() {
        return Err("interrupted; rerun with the same --out to resume".into());
    }
    Ok(())
}

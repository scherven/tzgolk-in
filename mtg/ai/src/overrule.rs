//! `mtg-play overrule`: is the floor right when it overrules the net?
//!
//! ```text
//! mtg-play overrule --net NET --out FILE.jsonl --games N [--worlds 16]
//!          [--rates RULE=P,...] [--threads 8] [--seed 1] [--world-batch 8]
//! ```
//!
//! Plays N games of NET against itself, both seats under the floor
//! ([`crate::floor`]). Where the floor strikes the net's likeliest option (or
//! plays another), that option and the likeliest one the floor leaves are both
//! played out in the same W sampled worlds, the net without the floor choosing
//! for both seats to the end of the game.
//!
//! One JSON line per decision tried: the rule (`why`), both options (`net`,
//! `floor`) and their probabilities, the results `z` per world (1 won, 0
//! drawn, -1 lost, for the seat), and the position. A game's last line is
//! `{"game": i, "done": true, "judged": .., "overruled": {rule: n}}`; running
//! the same command again skips finished games. `--worlds 0` only counts.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use engine::types::ability::TargetRef;
use engine::types::actions::GameAction;
use engine::types::zones::Zone;
use rand08::rngs::SmallRng;
use rand08::{Rng, SeedableRng};
use selfplay::cli::{die, Args};
use selfplay::game::{Game, Spec};
use selfplay::nn::{softmax, Net, Scratch};
use selfplay::search::imagined;
use serde_json::{json, Value};

use crate::play::PlayGame;

struct Cfg {
    worlds: usize,
    batch: usize,
    rates: BTreeMap<String, f64>,
}

fn best(x: &[f32], ok: impl Fn(usize) -> bool) -> Option<usize> {
    (0..x.len()).filter(|&i| ok(i)).max_by(|&a, &b| x[a].total_cmp(&x[b]).then(b.cmp(&a)))
}

/// The seat's result per option and world.
fn play_out(net: &Net, g: &PlayGame, p: u8, options: [u16; 2], cfg: &Cfg, rng: &mut SmallRng, sc: &mut Scratch) -> [Vec<i8>; 2] {
    let mut z = [vec![0i8; cfg.worlds], vec![0i8; cfg.worlds]];
    let (mut logits, mut value) = (Vec::new(), Vec::new());
    let mut from = 0;
    while from < cfg.worlds {
        let to = (from + cfg.batch).min(cfg.worlds);
        let mut sims: Vec<(usize, usize, PlayGame)> = Vec::new();
        for w in from..to {
            let world = imagined(net, g, p, rng);
            for (k, &a) in options.iter().enumerate() {
                let mut s = world.clone();
                s.to_move();
                s.apply(a);
                sims.push((k, w, s));
            }
        }
        loop {
            sims.retain_mut(|(k, w, s)| {
                let on = s.to_move().is_some();
                if !on {
                    z[*k][*w] = s.scores()[p as usize] as i8;
                }
                on
            });
            if sims.is_empty() {
                break;
            }
            let legal: Vec<Vec<u16>> = sims
                .iter()
                .map(|s| {
                    let mut l = Vec::new();
                    s.2.legal(&mut l);
                    l
                })
                .collect();
            let gs: Vec<&PlayGame> = sims.iter().map(|s| &s.2).collect();
            let ls: Vec<&[u16]> = legal.iter().map(Vec::as_slice).collect();
            net.evaluate(&gs, &ls, sc, &mut logits, &mut value);
            let mut o = 0;
            for (s, l) in sims.iter_mut().zip(&legal) {
                let j = best(&logits[o..o + l.len()], |_| true).unwrap_or(0);
                o += l.len();
                s.2.apply(l[j]);
            }
        }
        from = to;
    }
    z
}

/// How the seat got out of what the floor calls a certain loss: the moves of
/// the first world in which option `a` didn't lose.
fn escape(net: &Net, g: &PlayGame, p: u8, a: u16, w: usize, rng: &mut SmallRng, sc: &mut Scratch) -> Vec<String> {
    let mut s = (0..=w).map(|_| imagined(net, g, p, rng)).last().expect("a world");
    s.to_move();
    let mut moves = vec![format!("{p}: {}", s.action_name(a))];
    s.apply(a);
    let (mut logits, mut value, mut legal) = (Vec::new(), Vec::new(), Vec::new());
    while let (Some(q), true) = (s.to_move(), moves.len() < 40) {
        legal.clear();
        s.legal(&mut legal);
        net.evaluate(&[&s], &[&legal], sc, &mut logits, &mut value);
        let a = legal[best(&logits, |_| true).unwrap_or(0)];
        let v = &s.decision().view;
        moves.push(format!("{q}: {:?} life {:?} {}", v.phase, v.players.iter().map(|p| p.life).collect::<Vec<_>>(), words(&s, a)));
        s.apply(a);
    }
    moves
}

/// An option in words, a target with its owner.
fn words(g: &PlayGame, id: u16) -> String {
    let d = g.decision();
    let name = g.action_name(id);
    let Some(i) = d.index_of(id) else { return name };
    let GameAction::ChooseTarget { target: Some(TargetRef::Object(o)) } = &d.candidates[i].action else { return name };
    let Some(o) = d.view.objects.get(o) else { return name };
    format!("target {} {} ({:?})", if o.controller == d.me { "my" } else { "their" }, o.name, o.zone)
}

/// What a reader needs to judge the decision.
fn position(g: &PlayGame) -> Value {
    let d = g.decision();
    let (s, me) = (&d.view, d.me);
    let zone = |z: Zone, mine: bool| -> Vec<String> {
        let mut v: Vec<String> = s
            .objects
            .values()
            .filter(|o| o.zone == z && (if z == Zone::Battlefield { o.controller } else { o.owner } == me) == mine)
            .map(|o| if o.tapped { format!("{} (T)", o.name) } else { o.name.clone() })
            .collect();
        v.sort();
        v
    };
    let life = |mine: bool| s.players.iter().find(|p| (p.id == me) == mine).map_or(0, |p| p.life);
    json!({
        "turn": s.turn_number, "phase": format!("{:?}", s.phase), "mine": s.active_player == me, "stack": s.stack.len(),
        "waiting": format!("{:?}", s.waiting_for).chars().take_while(|c| c.is_alphanumeric()).collect::<String>(),
        "casting": s.stack.last().and_then(|e| s.objects.get(&e.source_id)).map(|o| o.name.clone()), "pending": s.pending_cast.as_ref().and_then(|c| s.objects.get(&c.object_id)).map(|o| o.name.clone()),
        "life": [life(true), life(false)], "hand": zone(Zone::Hand, true),
        "my_board": zone(Zone::Battlefield, true), "their_board": zone(Zone::Battlefield, false),
    })
}

fn one_game(spec: &Spec, net: &Net, i: usize, seed: u64, cfg: &Cfg, sc: &mut Scratch) -> String {
    let mut rng = SmallRng::seed_from_u64(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (i as u64).wrapping_mul(0xd134_2543_de82_ef95));
    let mut g = PlayGame::new(2, rng.gen());
    for s in 0..2 {
        g.set_mode(s, net.mode);
    }
    let _ = spec;
    let (mut logits, mut value, mut probs, mut legal) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut out, mut judged, mut counts) = (String::new(), 0u32, BTreeMap::<&str, u32>::new());
    let mut step = 0;
    while let Some(p) = g.to_move() {
        legal.clear();
        g.legal(&mut legal);
        net.evaluate(&[&g], &[&legal], sc, &mut logits, &mut value);
        softmax(&logits, 1.0, &mut probs);
        let v = g.verdict();
        judged += 1;
        let d = g.decision();
        let at: Vec<usize> = legal.iter().map(|&id| d.index_of(id).unwrap_or(usize::MAX)).collect();
        let allowed: HashSet<usize> = v.allowed(d.candidates.len()).into_iter().collect();
        let want = best(&logits, |_| true).unwrap_or(0);
        let lean = v.penalties(d.candidates.len());
        let leaned: Vec<f32> = logits.iter().zip(&at).map(|(x, &i)| x - lean.get(i).copied().unwrap_or(0.0)).collect();
        let take = best(&leaned, |k| allowed.contains(&at[k])).unwrap_or(want);
        let (toss, play_seed) = (rng.gen::<f64>(), rng.gen::<u64>());
        if take != want {
            let why = v.why(at[want]).map_or("?", |w| w.1.name());
            *counts.entry(why).or_default() += 1;
            let rate = cfg.rates.get(why).or(cfg.rates.get("all")).copied().unwrap_or(1.0);
            if cfg.worlds > 0 && toss < rate {
                let z = play_out(net, &g, p, [legal[want], legal[take]], cfg, &mut SmallRng::seed_from_u64(play_seed), sc);
                let mut order: Vec<usize> = (0..legal.len()).collect();
                order.sort_by(|&a, &b| probs[b].total_cmp(&probs[a]));
                let options: Vec<Value> = order.iter().take(8).map(|&k| json!([words(&g, legal[k]), probs[k], v.why(at[k]).map_or("", |w| w.1.name())])).collect();
                let line = json!({
                    "game": i, "step": step, "why": why, "forced": v.forced.is_some(), "rate": rate,
                    "net": words(&g, legal[want]), "floor": words(&g, legal[take]), "options": options, "prior": [probs[want], probs[take]],
                    "value": value[0], "z": z, "at": position(&g),
                });
                out.push_str(&format!("{line}\n"));
                let survived = z[0].iter().position(|&z| z > -1).filter(|_| matches!(why, "loses_now" | "survive") && v.leans.iter().all(|l| l.0 != at[want]));
                if let Some(w) = survived {
                    let how = escape(net, &g, p, legal[want], w, &mut SmallRng::seed_from_u64(play_seed), sc);
                    out.push_str(&format!("{}\n", json!({"game": i, "step": step, "escape": how})));
                }
            }
        }
        g.apply(legal[take]);
        step += 1;
    }
    out.push_str(&format!("{}\n", json!({"game": i, "done": true, "steps": step, "judged": judged, "overruled": counts, "stats": g.stats()})));
    out
}

pub fn main(args: &[String]) {
    let a = Args::parse(args);
    let spec = PlayGame::spec();
    let mut net = Net::load_for::<PlayGame>(a.req("net"), &spec).unwrap_or_else(|e| die(&e.to_string()));
    net.mode = a.num("combat", net.mode);
    let (games, threads, seed): (usize, usize, u64) = (a.num("games", 100), a.num("threads", 8), a.num("seed", 1));
    let rates = a
        .get("rates")
        .unwrap_or("")
        .split(',')
        .filter(|x| !x.is_empty())
        .map(|x| x.split_once('=').and_then(|(k, v)| Some((k.to_string(), v.parse().ok()?))).unwrap_or_else(|| die("bad --rates")))
        .collect();
    let cfg = Cfg { worlds: a.num("worlds", 16), batch: a.num("world-batch", 8usize).max(1), rates };
    let out = std::path::PathBuf::from(a.req("out"));
    // Keep the games already finished.
    let old = std::fs::read_to_string(&out).unwrap_or_default();
    let rows: Vec<(&str, Value)> = old.lines().filter_map(|l| Some((l, serde_json::from_str(l).ok()?))).collect();
    let done: HashSet<u64> = rows.iter().filter(|r| r.1["done"] == true).filter_map(|r| r.1["game"].as_u64()).collect();
    let kept: String = rows.iter().filter(|r| r.1["game"].as_u64().is_some_and(|g| done.contains(&g))).map(|r| format!("{}\n", r.0)).collect();
    let tmp = out.with_extension("tmp");
    std::fs::write(&tmp, kept).and_then(|_| std::fs::rename(&tmp, &out)).unwrap_or_else(|e| die(&e.to_string()));
    let file = Mutex::new(std::fs::OpenOptions::new().append(true).open(&out).unwrap_or_else(|e| die(&e.to_string())));
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            std::thread::Builder::new().stack_size(selfplay::cli::STACK).spawn_scoped(scope, || {
                let mut sc = Scratch::default();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= games {
                        break;
                    }
                    if done.contains(&(i as u64)) {
                        continue;
                    }
                    let lines = one_game(&spec, &net, i, seed, &cfg, &mut sc);
                    let mut f = file.lock().unwrap();
                    f.write_all(lines.as_bytes()).and_then(|_| f.flush()).unwrap_or_else(|e| die(&e.to_string()));
                }
            }).expect("spawn");
        }
    });
}

//! Our engine as a JSON-lines server, for bridges to external Brass AIs
//! (brass/tools/xbridge). One game at a time. Our engine is the referee; the
//! bridge mirrors every move into the other engine.
//!
//! Requests (one JSON object per line on stdin; one reply per line):
//! - `{"cmd":"new","deal":D,"n":4}` → state
//! - `{"cmd":"state"}` → state
//! - `{"cmd":"segments"}` → every way the mover can complete the current
//!   step: `{"segments":[{"actions":[ids],"state":S},...]}`. A segment runs
//!   from this decision to the next "boundary": a turn-level choice (Act),
//!   a follow-up choice (second rail link, second develop, another sale;
//!   not the Gloucester bonus, which the other engine orders differently),
//!   a shortfall choice, another mover, or the end.
//!   Boundaries are where the other engine's moves begin and end.
//! - `{"cmd":"play","agent":SPEC}` → our agent plays one segment:
//!   `{"actions":[ids],"state":S}` (SPEC as in the arena: net:PATH, bot:greedy, ...)
//! - `{"cmd":"apply","actions":[ids]}` → state
//! - `{"cmd":"history"}` → `{"actions":[ids]}`: every action applied since
//!   `new` (forced single-option steps included), to replay the game
//!
//! State: the raw engine state (seat-absolute), the decision frame on top,
//! the mover (null when over), and `future`: the cards still to be dealt this
//! era in dealing order.

use brass::state::{Frame, GameState, NONE};
use brass_ai::BrassGame;
use rand::rngs::SmallRng;
use rand::SeedableRng;
use selfplay::cli::Agent;
use selfplay::nn::{Scratch, softmax};
use selfplay::Game;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};

fn frame_name(s: &GameState) -> Value {
    match s.stack.top() {
        None => json!("none"),
        Some(Frame::Act) => json!("act"),
        Some(Frame::NetworkMore) => json!("network_more"),
        Some(Frame::DevelopMore) => json!("develop_more"),
        Some(Frame::SellMore) => json!("sell_more"),
        Some(Frame::Gloucester) => json!("gloucester"),
        Some(Frame::Shortfall { p, owed }) => json!({"shortfall": {"p": p, "owed": owed}}),
        Some(f) => json!(format!("{f:?}")),
    }
}

fn is_boundary(s: &GameState) -> bool {
    matches!(
        s.stack.top(),
        None | Some(Frame::Act | Frame::NetworkMore | Frame::DevelopMore | Frame::SellMore | Frame::Shortfall { .. })
    )
}

fn export(g: &mut BrassGame) -> Value {
    let mover = g.to_move();
    let s = &g.s;
    let n = s.n as usize;
    let players: Vec<Value> = (0..n)
        .map(|p| {
            let pl = &s.players[p];
            json!({"money": pl.money, "vp": pl.vp, "inc": pl.inc, "spent": pl.spent, "mat": pl.mat,
                   "hand": pl.hand, "facedown": if pl.facedown == NONE { Value::Null } else { json!(pl.facedown) }})
        })
        .collect();
    let slots: Vec<Value> = s
        .slots
        .iter()
        .map(|sl| {
            if sl.is_empty() {
                Value::Null
            } else {
                json!({"owner": sl.owner, "ind": sl.ind, "level": sl.tile().level, "flipped": sl.flipped, "cubes": sl.cubes})
            }
        })
        .collect();
    let links: Vec<Value> = s.links.iter().map(|&o| if o == NONE { Value::Null } else { json!(o) }).collect();
    json!({
        "mover": mover, "over": s.over, "era": s.era, "round": s.round, "order": &s.order[..n], "turn": s.turn,
        "actions": s.actions, "frame": frame_name(s), "players": players, "slots": slots, "links": links,
        "mtile": s.mtile, "mbeer": s.mbeer, "coal": s.coal, "iron": s.iron, "deck": s.deck, "discards": s.discards,
        "future": g.dealer.future(s.era),
    })
}

/// Every action sequence from the current decision to the next boundary.
fn segments(g: &BrassGame, p: u8, path: &mut Vec<u16>, out: &mut Vec<Value>, depth: usize) {
    let mut legal = Vec::new();
    bridge_legal(g, &mut legal);
    for &a in &legal {
        let mut h = g.clone();
        h.apply(a);
        path.push(a);
        let m = h.to_move();
        if m != Some(p) || is_boundary(&h.s) || depth > 12 {
            // A shortfall segment says which tile its first step removes, so a
            // removal chosen in the other engine maps to exactly this segment
            // (at an era end, other tiles leave the board too).
            let remove = match brass_ai::actions::decode(path[0]) {
                brass::Step::RemoveTile { slot } => Some(slot),
                _ => None,
            };
            out.push(json!({"actions": path.clone(), "state": export(&mut h), "remove": remove}));
        } else {
            segments(&h, p, path, out, depth + 1);
        }
        path.pop();
    }
}

/// Our legal actions, minus declining the Gloucester develop bonus when a
/// develop is possible: the other engine (BrassZero) makes the bonus
/// mandatory, while our ruling 5 lets it be declined. In the bridge everyone
/// plays by the stricter rule.
fn bridge_legal(g: &BrassGame, legal: &mut Vec<u16>) {
    g.legal(legal);
    if g.s.stack.top() == Some(Frame::Gloucester) && legal.len() > 1 {
        legal.retain(|&a| a != brass_ai::actions::STOP);
    }
}

fn choose(agent: &Agent<BrassGame>, g: &BrassGame, rng: &mut SmallRng, sc: &mut Scratch) -> u16 {
    let mut legal = Vec::new();
    bridge_legal(g, &mut legal);
    let spec = BrassGame::spec();
    let j = match agent {
        Agent::Bot(f, _) => f(g, &legal, rng),
        Agent::Random => rand::Rng::gen_range(rng, 0..legal.len()),
        Agent::Net(net, ..) => {
            let (mut lg, mut v, mut pr) = (Vec::new(), Vec::new(), Vec::new());
            net.evaluate(&[g], &[legal.as_slice()], sc, &mut lg, &mut v);
            softmax(&lg, 1.0, &mut pr);
            (0..pr.len()).max_by(|&a, &b| pr[a].partial_cmp(&pr[b]).unwrap()).unwrap()
        }
        Agent::Search(net, cfg) => selfplay::search::search_batch(&spec, net, &[g], &[legal.as_slice()], cfg, rng, sc)[0].choice,
    };
    legal[j]
}

fn main() {
    // Every decision is asked for, as in the other engine.
    brass::trace::set_manual(true);
    let spec = BrassGame::spec();
    let mut g: Option<BrassGame> = None;
    let mut agents: HashMap<String, Agent<BrassGame>> = HashMap::new();
    let mut rng = SmallRng::seed_from_u64(1);
    let mut sc = Scratch::default();
    let mut hist: Vec<u16> = Vec::new();
    let stdout = io::stdout();
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin");
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = serde_json::from_str(&line).expect("bad JSON request");
        let reply = match req["cmd"].as_str().unwrap_or("") {
            "new" => {
                let mut ng = BrassGame::new(req["n"].as_u64().unwrap_or(4) as u8, req["deal"].as_u64().expect("deal"));
                let st = export(&mut ng);
                g = Some(ng);
                hist.clear();
                st
            }
            "state" => export(g.as_mut().expect("no game")),
            "segments" => {
                let gm = g.as_mut().expect("no game");
                let p = gm.to_move().expect("game over");
                let mut out = Vec::new();
                segments(gm, p, &mut Vec::new(), &mut out, 0);
                json!({ "segments": out })
            }
            "play" => {
                let spec_s = req["agent"].as_str().expect("agent").to_string();
                let agent = agents.entry(spec_s.clone()).or_insert_with(|| Agent::parse(&spec_s, &spec));
                let gm = g.as_mut().expect("no game");
                let p = gm.to_move().expect("game over");
                let mut acts = Vec::new();
                loop {
                    let a = choose(agent, gm, &mut rng, &mut sc);
                    gm.apply(a);
                    acts.push(a);
                    hist.push(a);
                    let m = gm.to_move();
                    if m != Some(p) || is_boundary(&gm.s) {
                        break;
                    }
                }
                let removes: Vec<u8> = acts
                    .iter()
                    .filter_map(|&a| match brass_ai::actions::decode(a) {
                        brass::Step::RemoveTile { slot } => Some(slot),
                        _ => None,
                    })
                    .collect();
                json!({"actions": acts, "state": export(gm), "removes": removes})
            }
            "apply" => {
                let gm = g.as_mut().expect("no game");
                for a in req["actions"].as_array().expect("actions") {
                    gm.to_move();
                    gm.apply(a.as_u64().unwrap() as u16);
                    hist.push(a.as_u64().unwrap() as u16);
                }
                export(gm)
            }
            "history" => json!({ "actions": hist }),
            c => json!({"error": format!("unknown cmd {c:?}")}),
        };
        let mut o = stdout.lock();
        writeln!(o, "{reply}").unwrap();
        o.flush().unwrap();
    }
}

//! Cross-arena: our agent against an outside agent, our engine refereeing
//! (2 players, core set). See tools/xbridge/README.md.
//!
//!     xarena --ours SPEC --theirs KIND --pairs P --out FILE.jsonl
//!            [--seed 1] [--threads 4] [--py PYTHON] [--bridge tools/xbridge/bridge.py]
//!            [--fallback greedy3]
//!
//! KIND is what the bridge seats: `net` (bmboucher/wingspan's bundled model,
//! greedy) or `random`. `--ours theirs` seats the outside agent in both seats
//! (calibration: its score in our engine against its own published self-play
//! average). A *pair* is one deal played twice, seats swapped. Every game is
//! appended to FILE.jsonl as it ends; rerunning skips games already there.
//! Ctrl-C once: finish the games in flight; twice: exit now.
//!
//! The outside seat's decisions: a query to the bridge returns a plan of
//! tokens (`wingspan::xbridge`). A decision the plan cannot answer, after a
//! fresh query, is made by `--fallback` and counted: the per-game counts are
//! in the output, and the bridge's own notes are in FILE.notes.jsonl.

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use wingspan::agent::{self, AgentSpec};
use wingspan::engine::{self, Node};
use wingspan::ids::Seat;
use wingspan::mcts::Utility;
use wingspan::state::GameState;
use wingspan::xbridge::{self, Plan};
use wingspan::{record, score};

fn main() {
    if let Err(e) = run() {
        eprintln!("xarena: {e}");
        std::process::exit(1);
    }
}

/// One bridge process.
struct Bridge {
    child: Child,
    tx: ChildStdin,
    rx: BufReader<ChildStdout>,
}

impl Bridge {
    fn start(py: &str, script: &str, kind: &str, seed: u64) -> Result<Bridge, String> {
        let mut child = Command::new(py)
            .args(["-I", script, "--agent", kind, "--seed", &seed.to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("{py} {script}: {e}"))?;
        let tx = child.stdin.take().unwrap();
        let rx = BufReader::new(child.stdout.take().unwrap());
        let mut b = Bridge { child, tx, rx };
        let table: serde_json::Map<String, Value> = (0..wingspan::data::BIRDS.len())
            .map(|i| (i.to_string(), json!(wingspan::data::BIRDS[i].ws_id)))
            .collect();
        let bonus: serde_json::Map<String, Value> = (0..wingspan::data::BONUS_CARDS.len())
            .map(|i| (i.to_string(), json!(wingspan::data::BONUS_CARDS[i].name)))
            .collect();
        let hello = b.call(&json!({"op": "hello", "our_to_ws": table, "our_bonus": bonus}))?;
        if hello["ok"] != true {
            return Err(format!("bridge did not start: {hello}"));
        }
        Ok(b)
    }
    fn call(&mut self, q: &Value) -> Result<Value, String> {
        writeln!(self.tx, "{q}").map_err(|e| format!("bridge write: {e}"))?;
        self.tx.flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        self.rx.read_line(&mut line).map_err(|e| format!("bridge read: {e}"))?;
        if line.is_empty() {
            return Err("bridge exited".into());
        }
        serde_json::from_str(&line).map_err(|e| format!("bridge reply {line:?}: {e}"))
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Default)]
struct Counts {
    decisions: u32,
    queries: u32,
    from_plan: u32,
    forced: u32,
    fallback: u32,
    fallback_by: BTreeMap<String, u32>,
}

fn frame_kind(s: &GameState) -> String {
    let f = format!("{:?}", s.stack.top().unwrap());
    // "Power(OfferPink { .. })" -> "Power(OfferPink"; "TakeDice { .. }" -> "TakeDice"
    let cut = f.find(|c: char| c == ' ' || c == '{').unwrap_or(f.len());
    f[..cut].trim_end_matches('(').to_string()
}

/// A step with card names (for --shadow logs).
fn step_name(s: wingspan::frame::Step) -> String {
    match s {
        wingspan::frame::Step::Card(id) => wingspan::data::bird(id).name.to_string(),
        o => format!("{o:?}"),
    }
}

/// --probe: at some of their decisions where our search would play differently,
/// a deep search (`sims`) and counterfactual playouts: `n` games finished by our
/// agent in both seats after their step and after ours, with the same random
/// streams for both branches (common random numbers). Margins are for the mover.
struct Probe<'a> {
    spec: AgentSpec,
    n: usize,
    sims: u32,
    max: usize,
    p: f32,
    used: usize,
    /// Frame kinds already probed in this game (one probe per kind per game).
    kinds: HashSet<String>,
    rng: SmallRng,
    seed: u64,
    file: &'a Mutex<std::fs::File>,
}

const PROBE_FRAMES: &[&str] = &["ChooseAction", "FoodBonus", "EggBonus", "CardBonus", "OfferBrown", "PlayPick", "SetupDiscardBird"];

fn finish_margin(s: &GameState, first: wingspan::frame::Step, mover: usize, spec: &AgentSpec, seed: u64) -> f32 {
    let mut t = s.clone();
    engine::apply_step(&mut t, first);
    let mut r = SmallRng::seed_from_u64(seed);
    let mut pl = spec.player(seed ^ 0x77);
    loop {
        match engine::node(&t) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&t, &mut r);
                engine::apply_chance(&mut t, o);
            }
            Node::Decision(_) => {
                let st = pl.act(&t);
                engine::apply_step(&mut t, st);
            }
        }
    }
    let sc = score::scores(&t);
    sc[mover] as f32 - sc[1 - mover] as f32
}

/// Play one game; `theirs` marks the seats the bridge plays.
fn play(
    s0: GameState,
    rng: &mut SmallRng,
    ours: &mut agent::Player,
    fallback: &mut agent::Player,
    theirs: [bool; 2],
    bridge: &mut Bridge,
    notes: &Mutex<std::fs::File>,
    game_id: &str,
    mut shadow: Option<(&mut agent::Player, &Mutex<std::fs::File>)>,
    mut probe: Option<Probe>,
    handover: Option<(bool, u8)>,
    hframes: &[String],
    our_seat: Option<usize>,
    mut vlog: Option<(&mut agent::Player, &Mutex<std::fs::File>)>,
) -> Result<(GameState, Counts), String> {
    let mut s = s0;
    let mut plans = [Plan::default(), Plan::default()];
    let mut c = Counts::default();
    loop {
        match engine::node(&s) {
            Node::Terminal => return Ok((s, c)),
            Node::Chance => {
                let o = engine::sample_chance(&s, rng);
                engine::apply_chance(&mut s, o);
                // Plans stop at the first chance event.
                plans.iter_mut().for_each(Plan::clear);
            }
            Node::Decision(m) => {
                let legal = engine::legal_steps(&s);
                // --handover: who plays our seat depends on the round.
                let mut th = theirs[m.idx()];
                if let (Some((their_first, r)), Some(os)) = (handover, our_seat) {
                    if m.idx() == os {
                        let early = s.round < r;
                        th = if their_first { early } else { !early };
                        // --handover-frames: the handed-over stretch covers only these frame kinds (prefixes).
                        if th != theirs[m.idx()] && !hframes.is_empty() {
                            let fk = frame_kind(&s);
                            if !hframes.iter().any(|p| fk.starts_with(p.as_str())) {
                                th = theirs[m.idx()];
                            }
                        }
                    }
                }
                if !th {
                    plans[m.idx()].clear();
                }
                // --valuelog: our raw net's view of every real decision.
                if legal.len() > 1 {
                    if let Some((vp, f)) = vlog.as_mut() {
                        if let Some((v, sc)) = vp.net_value(&s) {
                            let pts = score::scores(&s);
                            let feat: Vec<Value> = (0..2).map(|q| {
                                let pl = s.player(Seat(q));
                                let (mut nb, mut brown, mut eggs, mut tc) = (0u32, 0u32, 0u32, 0u32);
                                for (_, _, sl) in pl.birds() {
                                    nb += 1;
                                    eggs += sl.eggs as u32;
                                    tc += sl.tucked as u32 + sl.cached_total() as u32;
                                    if wingspan::data::bird(wingspan::ids::CardId(sl.bird)).color == wingspan::data::PowerColor::Brown {
                                        brown += 1;
                                    }
                                }
                                let food: u32 = pl.food.iter().map(|&x| x as u32).sum();
                                json!({"birds": nb, "brown": brown, "eggs": eggs, "tc": tc, "hand": pl.hand.len(), "food": food, "pts": pts[q as usize]})
                            }).collect();
                            let row = json!({"game": game_id, "round": s.round, "mover": m.0, "theirs": th,
                                "value": &v[..2], "score": &sc[..2], "f": feat});
                            if let Ok(mut f) = f.lock() {
                                let _ = writeln!(f, "{row}");
                            }
                        }
                    }
                }
                let step = if !th {
                    ours.act(&s)
                } else {
                    c.decisions += 1;
                    if legal.len() == 1 {
                        // Consume a token that answers it, if the plan has one.
                        let _ = plans[m.idx()].take(&legal);
                        c.forced += 1;
                        legal[0]
                    } else if let Some(st) = plans[m.idx()].take(&legal) {
                        c.from_plan += 1;
                        st
                    } else {
                        c.queries += 1;
                        let q = json!({
                            "op": "decide",
                            "seat": m.0,
                            "state": xbridge::export(&s),
                            "legal": legal.iter().map(|&x| xbridge::step_str(x)).collect::<Vec<_>>(),
                        });
                        let r = bridge.call(&q)?;
                        let toks: Vec<String> =
                            r["plan"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default();
                        plans[m.idx()].toks = toks;
                        match plans[m.idx()].take(&legal) {
                            Some(st) => st,
                            None => {
                                c.fallback += 1;
                                let k = frame_kind(&s);
                                *c.fallback_by.entry(k.clone()).or_default() += 1;
                                let note = json!({
                                    "game": game_id, "frame": format!("{:?}", s.stack.top().unwrap()),
                                    "legal": legal.iter().map(|&x| xbridge::step_str(x)).collect::<Vec<_>>(),
                                    "plan": r["plan"], "why": r["why"],
                                });
                                if let Ok(mut f) = notes.lock() {
                                    let _ = writeln!(f, "{note}");
                                }
                                plans[m.idx()].clear();
                                fallback.act(&s)
                            }
                        }
                    }
                };
                debug_assert!(legal.contains(&step));
                // --shadow also logs our own real choices (no search), for side-by-side rates.
                if !th && legal.len() > 1 {
                    if let Some((_, f)) = shadow.as_ref() {
                        let v = json!({"side": "ours", "game": game_id, "seat": m.0, "round": s.round,
                            "frame": frame_kind(&s), "step": step_name(step), "n_legal": legal.len()});
                        if let Ok(mut f) = f.lock() {
                            let _ = writeln!(f, "{v}");
                        }
                    }
                }
                // --shadow: what our search would play in their position.
                if th && legal.len() > 1 {
                    if let Some((sp, f)) = shadow.as_mut() {
                        let sims = sp.default_sims();
                        if let Some(r) = sp.search(&s, sims, false) {
                            let tot: u32 = r.steps.iter().map(|x| x.1).sum::<u32>().max(1);
                            let ours_best = r.best();
                            let theirs_v = r.steps.iter().find(|x| x.0 == step).map(|x| (x.1 as f32 / tot as f32, x.2));
                            let best_v = r.steps.iter().find(|x| x.0 == ours_best).map(|x| (x.1 as f32 / tot as f32, x.2));
                            let mut top: Vec<_> = r.steps.iter().zip(r.priors.iter()).collect();
                            top.sort_by(|a, b| b.0 .1.cmp(&a.0 .1));
                            let v = json!({
                                "side": "theirs", "game": game_id, "seat": m.0, "round": s.round, "frame": frame_kind(&s),
                                "theirs": step_name(step), "ours": step_name(ours_best), "agree": step == ours_best,
                                "theirs_visits": theirs_v.map(|x| x.0), "theirs_q": theirs_v.map(|x| x.1),
                                "ours_visits": best_v.map(|x| x.0), "ours_q": best_v.map(|x| x.1),
                                "theirs_prior": r.steps.iter().position(|x| x.0 == step).map(|i| r.priors[i]),
                                "n_legal": legal.len(), "root_value": r.root_value,
                                "top": top.iter().take(6).map(|(x, p)| json!([step_name(x.0), x.1, x.2, *p])).collect::<Vec<_>>(),
                            });
                            if let Ok(mut f) = f.lock() {
                                let _ = writeln!(f, "{v}");
                            }
                            let fk = frame_kind(&s);
                            if let Some(pb) = probe.as_mut() {
                                if step != ours_best && PROBE_FRAMES.contains(&fk.as_str()) && pb.used < pb.max && !pb.kinds.contains(&fk) && pb.rng.gen::<f32>() < pb.p {
                                    pb.used += 1;
                                    pb.kinds.insert(fk.clone());
                                    let mover = m.idx();
                                    let vis = |r: &wingspan::mcts::SearchResult, x: wingspan::frame::Step| {
                                        let tot: u32 = r.steps.iter().map(|y| y.1).sum::<u32>().max(1);
                                        r.steps.iter().find(|y| y.0 == x).map(|y| (y.1 as f32 / tot as f32, y.2))
                                    };
                                    let deep = sp.search(&s, pb.sims, false);
                                    let base = pb.seed ^ (pb.used as u64) << 40;
                                    let cf_t: Vec<f32> = (0..pb.n).map(|k| finish_margin(&s, step, mover, &pb.spec, base ^ (k as u64) << 16)).collect();
                                    let cf_o: Vec<f32> = (0..pb.n).map(|k| finish_margin(&s, ours_best, mover, &pb.spec, base ^ (k as u64) << 16)).collect();
                                    let d = deep.as_ref();
                                    let pv = json!({
                                        "game": game_id, "seat": m.0, "round": s.round, "frame": fk,
                                        "theirs": step_name(step), "ours": step_name(ours_best), "n_legal": legal.len(),
                                        "shallow": {"theirs": theirs_v, "ours": best_v},
                                        "deep_sims": pb.sims,
                                        "deep_best": d.map(|r| step_name(r.best())),
                                        "deep_theirs": d.and_then(|r| vis(r, step)), "deep_ours": d.and_then(|r| vis(r, ours_best)),
                                        "cf_theirs": cf_t, "cf_ours": cf_o,
                                    });
                                    if let Ok(mut f) = pb.file.lock() {
                                        let _ = writeln!(f, "{pv}");
                                    }
                                }
                            }
                        }
                    }
                }
                engine::apply_step(&mut s, step);
            }
        }
    }
}

fn run() -> Result<(), String> {
    record::install_signal_handlers();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let num = |k: &str, d: f64| -> Result<f64, String> {
        get(k).map(|v| v.parse().map_err(|_| format!("bad {k} {v:?}"))).unwrap_or(Ok(d))
    };
    let util = Utility { beta: num("--beta", 0.3)? as f32, temp: num("--temp", 8.0)? as f32 };
    let ours_spec = get("--ours").ok_or("--ours SPEC (or `theirs`) required")?;
    let both_theirs = ours_spec == "theirs";
    let ours = AgentSpec::parse(if both_theirs { "random" } else { &ours_spec }, util)?;
    let fb = AgentSpec::parse(&get("--fallback").unwrap_or_else(|| "greedy3".into()), util)?;
    let kind = get("--theirs").unwrap_or_else(|| "net".into());
    let pairs = num("--pairs", 10.0)? as usize;
    let seed = num("--seed", 1.0)? as u64;
    let threads = num("--threads", 4.0)? as usize;
    let py = get("--py").unwrap_or_else(|| {
        std::env::var("XBRIDGE_PY").unwrap_or_else(|_| "../../ext.nosync/bmboucher-wingspan/.venv/bin/python".into())
    });
    let script = get("--bridge").unwrap_or_else(|| "tools/xbridge/bridge.py".into());
    let out = PathBuf::from(get("--out").ok_or("--out FILE.jsonl required")?);
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    // --handover theirs:R = their net plays our seat in rounds < R, then ours;
    // ours:R = ours in rounds < R, then theirs. Their seat is always theirs.
    let handover: Option<(bool, u8)> = match get("--handover") {
        None => None,
        Some(h) => {
            let (who, r) = h.split_once(':').ok_or("--handover theirs:R or ours:R")?;
            let r: u8 = r.parse().map_err(|_| format!("bad --handover {h:?}"))?;
            match who {
                "theirs" => Some((true, r)),
                "ours" => Some((false, r)),
                _ => return Err(format!("bad --handover {h:?}")),
            }
        }
    };
    let hframes: Vec<String> = get("--handover-frames").map(|v| v.split(',').map(String::from).collect()).unwrap_or_default();
    let label = match get("--handover") {
        Some(h) if !hframes.is_empty() => format!("{} vs {kind} handover {h} frames {}", ours_spec, hframes.join(",")),
        Some(h) => format!("{} vs {kind} handover {h}", ours_spec),
        None => format!("{} vs {kind}", ours_spec),
    };
    let vlog_on = a.iter().any(|x| x == "--valuelog");
    let vlog_file = Arc::new(Mutex::new(
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(if vlog_on { out.with_extension("value.jsonl") } else { PathBuf::from("/dev/null") })
            .map_err(|e| e.to_string())?,
    ));

    // Resume: games already in the file (same matchup and seed).
    let mut done: HashSet<(u64, u64)> = HashSet::new();
    let mut rows: Vec<Value> = Vec::new();
    if let Ok(txt) = std::fs::read_to_string(&out) {
        for line in txt.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
            if line["match"] == label.as_str() && line["seed"].as_u64() == Some(seed) {
                done.insert((line["pair"].as_u64().unwrap_or(0), line["swap"].as_u64().unwrap_or(0)));
                rows.push(line);
            }
        }
    }
    let todo: Vec<(usize, u8)> =
        (0..pairs).flat_map(|p| [(p, 0u8), (p, 1u8)]).filter(|&(p, k)| !done.contains(&(p as u64, k as u64))).collect();
    eprintln!("xarena: {label}, {pairs} pairs = {} games, {} already done", 2 * pairs, 2 * pairs - todo.len());
    let todo = Arc::new(todo);
    let next = Arc::new(AtomicUsize::new(0));
    let file = Arc::new(Mutex::new(
        std::fs::OpenOptions::new().create(true).append(true).open(&out).map_err(|e| format!("{}: {e}", out.display()))?,
    ));
    let notes = Arc::new(Mutex::new(
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(out.with_extension("notes.jsonl"))
            .map_err(|e| e.to_string())?,
    ));
    let probe_on = a.iter().any(|x| x == "--probe");
    let shadow_on = probe_on || a.iter().any(|x| x == "--shadow");
    let (probe_n, probe_sims, probe_max, probe_p) =
        (num("--probe-n", 8.0)? as usize, num("--probe-sims", 2000.0)? as u32, num("--probe-max", 3.0)? as usize, num("--probe-p", 0.25)? as f32);
    let probe_file = Arc::new(Mutex::new(
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(if probe_on { out.with_extension("probe.jsonl") } else { PathBuf::from("/dev/null") })
            .map_err(|e| e.to_string())?,
    ));
    let shadow_file = Arc::new(Mutex::new(
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(if shadow_on { out.with_extension("shadow.jsonl") } else { PathBuf::from("/dev/null") })
            .map_err(|e| e.to_string())?,
    ));
    let rows = Arc::new(Mutex::new(rows));
    let t0 = std::time::Instant::now();
    let mut hs = Vec::new();
    for t in 0..threads.min(todo.len().max(1)) {
        let (todo, next, file, rows, notes) = (todo.clone(), next.clone(), file.clone(), rows.clone(), notes.clone());
        let shadow_file = shadow_file.clone();
        let probe_file = probe_file.clone();
        let vlog_file = vlog_file.clone();
        let hframes = hframes.clone();
        let (ours, fb, kind, py, script, label) =
            (ours.clone(), fb.clone(), kind.clone(), py.clone(), script.clone(), label.clone());
        hs.push(std::thread::spawn(move || -> Result<(), String> {
            let mut bridge = Bridge::start(&py, &script, &kind, seed ^ t as u64)?;
            loop {
                if record::stop_requested() {
                    return Ok(());
                }
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= todo.len() {
                    return Ok(());
                }
                let (p, swap) = todo[i];
                let pseed = seed.wrapping_mul(1_000_003) ^ (p as u64) << 8 ^ swap as u64;
                // `swap` 0: ours in seat 0. Same deal and dice for both games of a pair.
                let our_seat = swap as usize;
                let theirs = if both_theirs { [true, true] } else { [our_seat != 0, our_seat != 1] };
                let mut me = ours.player(pseed ^ 0xC);
                let mut fbp = fb.player(pseed ^ 0xF);
                // Its own player, so the shadow searches do not shift our seat's randomness.
                let mut sh = if shadow_on { Some(ours.player(pseed ^ 0x5A)) } else { None };
                let mut vp = if vlog_on { Some(ours.player(pseed ^ 0x3E)) } else { None };
                let mut rng = SmallRng::seed_from_u64(seed.wrapping_mul(7919) ^ p as u64);
                let s0 = engine::new_game(agent::game_config(2, agent::parse_sets("core").unwrap()));
                let id = format!("{seed}:{p}:{swap}");
                let tg = std::time::Instant::now();
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let probe = probe_on.then(|| Probe {
                        spec: ours.clone(), n: probe_n, sims: probe_sims, max: probe_max, p: probe_p, used: 0, kinds: HashSet::new(),
                        rng: SmallRng::seed_from_u64(pseed ^ 0x9B), seed: pseed ^ 0x51, file: &*probe_file,
                    });
                    play(s0, &mut rng, &mut me, &mut fbp, theirs, &mut bridge, &notes, &id, sh.as_mut().map(|p| (p, &*shadow_file)), probe,
                         handover, &hframes, (!both_theirs).then_some(our_seat), vp.as_mut().map(|p| (p, &*vlog_file)))
                }));
                let (s, c) = match r {
                    Ok(Ok(x)) => x,
                    Ok(Err(e)) => return Err(e),
                    Err(_) => {
                        eprintln!("xarena: game {id} panicked; skipped");
                        continue;
                    }
                };
                let sc = score::scores(&s);
                let win = score::win_share(&s);
                let bd: Vec<Value> = (0..2).map(|q| json!(format!("{:?}", score::breakdown(&s, Seat(q))))).collect();
                // Final boards (for diagnosis: which birds score, where the tucks come from).
                let boards: Vec<Value> = (0..2).map(|q| {
                    let pl = s.player(Seat(q));
                    let birds: Vec<Value> = pl.birds().map(|(h, c, sl)| json!({
                        "bird": wingspan::data::bird(wingspan::ids::CardId(sl.bird)).name, "hab": format!("{h:?}"), "col": c,
                        "eggs": sl.eggs, "cached": sl.cached_total(), "tucked": sl.tucked})).collect();
                    let bonus: Vec<&str> = pl.bonus.iter().map(|b| wingspan::data::BONUS_CARDS[b.0 as usize].name).collect();
                    json!({"birds": birds, "bonus": bonus})
                }).collect();
                let v = json!({
                    "boards": boards,
                    "match": label, "seed": seed, "pair": p, "swap": swap,
                    "our_seat": if both_theirs { Value::Null } else { json!(our_seat) },
                    "scores": &sc[..2], "win": &win[..2], "breakdown": bd,
                    "their_decisions": c.decisions, "queries": c.queries, "from_plan": c.from_plan,
                    "forced": c.forced, "fallback": c.fallback, "fallback_by": c.fallback_by,
                    "secs": tg.elapsed().as_secs_f64(),
                });
                {
                    let mut f = file.lock().unwrap();
                    let _ = writeln!(f, "{v}");
                    let _ = f.flush();
                }
                rows.lock().unwrap().push(v);
            }
        }));
    }
    let mut last = std::time::Instant::now();
    while !hs.iter().all(|h| h.is_finished()) {
        std::thread::sleep(std::time::Duration::from_millis(300));
        if last.elapsed().as_secs() >= 30 {
            let k = rows.lock().unwrap().len();
            eprintln!("  {k} games done, {:.0}s", t0.elapsed().as_secs_f64());
            last = std::time::Instant::now();
        }
    }
    for h in hs {
        match h.join() {
            Ok(Err(e)) => eprintln!("xarena: worker stopped: {e}"),
            Err(_) => eprintln!("xarena: worker panicked"),
            _ => {}
        }
    }
    let rows = rows.lock().unwrap();
    let summary = summarize(&rows, both_theirs);
    println!("{}", serde_json::to_string_pretty(&summary).unwrap());
    record::atomic_write(&out.with_extension("summary.json"), &summary.to_string()).map_err(|e| e.to_string())?;
    if record::stop_requested() {
        std::process::exit(130);
    }
    Ok(())
}

fn mean_ci(xs: &[f64]) -> (f64, f64) {
    let k = xs.len() as f64;
    if k == 0.0 {
        return (f64::NAN, f64::NAN);
    }
    let m = xs.iter().sum::<f64>() / k;
    if k < 2.0 {
        return (m, f64::INFINITY);
    }
    let var = xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (k - 1.0);
    (m, 1.96 * (var / k).sqrt())
}

fn summarize(rows: &[Value], both_theirs: bool) -> Value {
    let f = |r: &Value, k: &str, i: usize| r[k][i].as_f64().unwrap_or(0.0);
    let decisions: f64 = rows.iter().map(|r| r["their_decisions"].as_f64().unwrap_or(0.0)).sum();
    let fallback: f64 = rows.iter().map(|r| r["fallback"].as_f64().unwrap_or(0.0)).sum();
    let mut by: BTreeMap<String, u64> = BTreeMap::new();
    for r in rows {
        if let Some(o) = r["fallback_by"].as_object() {
            for (k, v) in o {
                *by.entry(k.clone()).or_default() += v.as_u64().unwrap_or(0);
            }
        }
    }
    let base = json!({
        "games": rows.len(),
        "their_decisions": decisions,
        "fallback_rate": if decisions > 0.0 { fallback / decisions } else { 0.0 },
        "fallback_by": by,
    });
    let mut out = base;
    if both_theirs {
        let all: Vec<f64> = rows.iter().flat_map(|r| [f(r, "scores", 0), f(r, "scores", 1)]).collect();
        let s0: Vec<f64> = rows.iter().map(|r| f(r, "scores", 0)).collect();
        let s1: Vec<f64> = rows.iter().map(|r| f(r, "scores", 1)).collect();
        out["their_mean_score"] = json!(mean_ci(&all));
        out["seat0_mean"] = json!(mean_ci(&s0).0);
        out["seat1_mean"] = json!(mean_ci(&s1).0);
        return out;
    }
    // Per game: our win share and score margin; CI over pairs.
    let mut pairs: BTreeMap<u64, Vec<(f64, f64, f64, f64)>> = BTreeMap::new();
    for r in rows {
        let us = r["our_seat"].as_u64().unwrap_or(0) as usize;
        let them = 1 - us;
        pairs.entry(r["pair"].as_u64().unwrap_or(0)).or_default().push((
            f(r, "win", us),
            f(r, "scores", us) - f(r, "scores", them),
            f(r, "scores", us),
            f(r, "scores", them),
        ));
    }
    let pm = |sel: fn(&(f64, f64, f64, f64)) -> f64| -> Vec<f64> {
        pairs.values().map(|v| v.iter().map(sel).sum::<f64>() / v.len() as f64).collect()
    };
    out["our_win_share"] = json!(mean_ci(&pm(|x| x.0)));
    out["our_margin"] = json!(mean_ci(&pm(|x| x.1)));
    out["our_mean_score"] = json!(mean_ci(&pm(|x| x.2)).0);
    out["their_mean_score"] = json!(mean_ci(&pm(|x| x.3)).0);
    out
}

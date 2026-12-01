//! `lab` -- the Tzolk'in Lab: the engine behind a page in your browser.
//!
//! One game, four seats, and the same reasoning `tui --explain` reads out of a
//! search, served to `web/lab.html` as JSON over a loopback socket. Nothing
//! here is a second copy of a rule: the board is `ui::space_info`, the moves
//! are the engine's, the explanations are `Agent::explain_play`, and the Arena
//! tab runs the real `arena` binary and reads its progress file.
//!
//! Plain `std::net`, one thread per request, no dependencies. It listens on
//! 127.0.0.1 only: it is a tool for this machine, not a server.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use rand::{Rng, SeedableRng};
use serde_json::{json, Value};
use tzolkin::data::buildings::def as bdef;
use tzolkin::data::monuments::def as mdef;
use tzolkin::data::temples::TEMPLES;
use tzolkin::eval::{self, components, heuristic};
use tzolkin::game::Game;
use tzolkin::ids::*;
use tzolkin::moves::Move;
use tzolkin::record::{
    parse_analysis_agent, Agent, Summary, TurnExplanation, TurnOutcome, Z_SCALE,
};
use tzolkin::state::{GameState, WorkerLoc};
use tzolkin::ui;

const HELP: &str = "\
lab -- the Tzolk'in Lab, in your browser

USAGE
  cargo run --release --bin lab -- [SEED] [--agent SPEC] [--seat N SPEC] [--port N] [--open]

  Then open http://127.0.0.1:8787 (or pass --open). Run it from rs/, so the
  checkpoint paths under data/ resolve.

OPTIONS
  --agent SPEC   every seat's agent, unless a --seat overrides it
                 [genm0004 at 4096 sims, the ship config]
  --seat N SPEC  seat N (0=R 1=G 2=B 3=Y). An empty SPEC ('') is you.
  --port N       [8787]
  --open         open the page in the default browser

  The seats, the seed and the search budget can all be changed from the page.
  The Arena tab needs the arena binary beside this one:
    cargo build --release --bin arena --bin lab
";

/// The turn a page must not wait longer than for an answer to a request.
/// Searches run on their own threads; a request only ever reads or flips state.
const DEFAULT_PORT: u16 = 8787;
/// Moves listed for a person to choose from, best first by `eval::margin`.
const HUMAN_LIST: usize = 400;
const HUMAN_BUDGET: Duration = Duration::from_secs(4);

// ===========================================================================
// The session
// ===========================================================================

struct Turn {
    who: PlayerId,
    day: u8,
    before: GameState,
    /// The position right after the move, before any round end.
    after_move: GameState,
    text: String,
    why: Value,
}

/// A search that ran without playing its move: an adviser's opinion, or a
/// seat's own agent asked to think before it acts.
struct Pending {
    version: u64,
    who: PlayerId,
    why: Value,
    lines: Vec<Move>,
    pick: Option<Move>,
}

struct HumanList {
    version: u64,
    moves: Vec<Move>,
    json: Value,
}

struct Job {
    kind: &'static str,
    seat: PlayerId,
    started: Instant,
    expect: f32,
}

struct Arena {
    child: Child,
    out: PathBuf,
    cand: String,
    base: String,
    games: usize,
    started: Instant,
}

struct Lab {
    seed: u64,
    game: Game,
    specs: [String; N_PLAYERS],
    agents: [Option<Arc<dyn Agent>>; N_PLAYERS],
    cache: HashMap<String, Arc<dyn Agent>>,
    /// Who answers "what would the engine do?" for a seat a person holds.
    adviser: String,
    turns: Vec<Turn>,
    /// Positions to go back to, one per turn played.
    undo: Vec<GameState>,
    /// Bumped on every change the page should redraw for.
    version: u64,
    /// Bumped only when the position changes, so a search that lands after
    /// the position moved on is dropped rather than played into the wrong game.
    /// Kept apart from `version` so changing a seat does not throw away a
    /// search that was still good.
    pos: u64,
    job: Option<Job>,
    pending: Option<Pending>,
    human: Option<HumanList>,
    autoplay: bool,
    /// Pause between autoplayed turns, so there is time to read them.
    delay: Duration,
    /// Seconds the last search for each seat took: the estimate a running
    /// search is shown against.
    cost: [f32; N_PLAYERS],
    arena: Option<Arena>,
    error: Option<String>,
}

type Shared = Arc<Mutex<Lab>>;

fn lock(l: &Shared) -> MutexGuard<'_, Lab> {
    // A request thread that panicked while holding the lock leaves the state as
    // it was mid-change; every change here is a handful of assignments, so the
    // last good value is still worth serving.
    l.lock().unwrap_or_else(|e| e.into_inner())
}

impl Lab {
    fn agent(&mut self, spec: &str) -> Result<Arc<dyn Agent>, String> {
        if let Some(a) = self.cache.get(spec) {
            return Ok(a.clone());
        }
        let a: Arc<dyn Agent> = Arc::from(parse_analysis_agent(spec)?);
        self.cache.insert(spec.to_string(), a.clone());
        Ok(a)
    }

    fn set_seat(&mut self, p: usize, spec: &str) -> Result<(), String> {
        let spec = spec.trim();
        self.agents[p] = if spec.is_empty() {
            None
        } else {
            Some(self.agent(spec)?)
        };
        self.specs[p] = spec.to_string();
        Ok(())
    }

    /// The position changed: every answer about the old one is stale.
    fn changed(&mut self) {
        self.version += 1;
        self.pos += 1;
        self.pending = None;
        self.human = None;
    }

    fn new_game(&mut self, seed: u64) {
        self.seed = seed;
        self.game = Game::new(seed);
        self.turns.clear();
        self.undo.clear();
        self.autoplay = false;
        self.changed();
    }

    /// Play `mv` for the seat to move and run the round end if the table has
    /// gone round — the flow `record::play_game` uses, so a game here is the
    /// same game `arena` plays.
    fn apply(&mut self, p: PlayerId, mv: Option<Move>, why: Value) {
        let before = self.game.state;
        self.undo.push(before);
        let text = match &mv {
            Some(m) => {
                self.game.play(p, m);
                ui::row_text(m)
            }
            None => "no legal move — passed".into(),
        };
        let after_move = self.game.state;
        self.turns.push(Turn {
            who: p,
            day: before.day,
            before,
            after_move,
            text,
            why,
        });
        self.advance();
        self.changed();
    }

    fn advance(&mut self) {
        let g = &mut self.game.state;
        g.current = g.current.next(1);
        if g.current != g.first_player {
            return;
        }
        let claimer = g.resolve_first_player();
        let mut days = 1u8;
        if let Some(p) = claimer {
            if g.may_take_extra_day(p) {
                // A seat a person holds keeps its extra day: the page has no
                // prompt for it yet, and not spending it is always legal.
                let take = match &self.agents[p.idx()] {
                    Some(a) => a.extra_day(g, p, &mut self.game.rng).0,
                    None => false,
                };
                if take {
                    g.spend_extra_day(p);
                    days = 2;
                }
            }
        }
        g.advance_days(days);
        g.current = g.first_player;
    }

    fn back(&mut self) -> bool {
        let Some(s) = self.undo.pop() else {
            return false;
        };
        self.game.state = s;
        self.turns.pop();
        self.autoplay = false;
        self.changed();
        true
    }
}

// ===========================================================================
// Jobs: every search runs off the request threads
// ===========================================================================

/// Start whatever the position now calls for: the next autoplayed turn, or the
/// move list for a seat a person holds.
fn kick(lab: &Shared) {
    let (think, list) = {
        let l = lock(lab);
        if l.job.is_some() || l.game.state.over {
            return;
        }
        let p = l.game.state.current.idx();
        let human = l.agents[p].is_none();
        let listed = l.human.as_ref().is_some_and(|h| h.version == l.pos);
        (l.autoplay && !human, human && !listed)
    };
    if think {
        let _ = start_think(lab, true);
    } else if list {
        start_list(lab);
    }
}

/// Search the position. With `play`, the seat's own agent searches and its
/// move is played; without, the answer is kept as a `Pending` opinion — from
/// the seat's agent, or from the adviser when a person holds the seat.
fn start_think(lab: &Shared, play: bool) -> Result<(), String> {
    let mut l = lock(lab);
    if l.job.is_some() {
        return Err("already thinking".into());
    }
    if l.game.state.over {
        return Err("the game is over".into());
    }
    let p = l.game.state.current;
    let agent = match (&l.agents[p.idx()], play) {
        (Some(a), _) => a.clone(),
        (None, true) => return Err("a person holds this seat: pick a move".into()),
        (None, false) => {
            let spec = l.adviser.clone();
            l.agent(&spec)?
        }
    };
    let state = l.game.state;
    let seed: u64 = l.game.rng.gen();
    let version = l.pos;
    let delay = l.delay;
    let autoplay = l.autoplay;
    l.job = Some(Job {
        kind: "think",
        seat: p,
        started: Instant::now(),
        expect: l.cost[p.idx()],
    });
    drop(l);

    let lab = lab.clone();
    std::thread::spawn(move || {
        let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
        let t0 = Instant::now();
        let (out, why) = agent.explain_play(&state, p, &mut rng);
        let took = t0.elapsed();
        let doc = explain_json(&state, p, out.as_ref(), why.as_ref(), took, &agent.name());
        // Pace autoplay so a turn can be read, outside the lock so the page
        // keeps polling.
        if play && autoplay {
            std::thread::sleep(delay.saturating_sub(took));
        }
        {
            let mut l = lock(&lab);
            l.job = None;
            l.version += 1;
            // Dropped if the position moved on while this searched — but the
            // next job is still started below, or autoplay would stall here.
            if l.pos == version {
                l.cost[p.idx()] = took.as_secs_f32();
                if play {
                    l.apply(p, out.map(|o| o.mv), doc);
                } else {
                    let lines = why
                        .as_ref()
                        .map(|w| w.lines.iter().take(LINES).map(|x| x.mv.clone()).collect());
                    l.pending = Some(Pending {
                        version,
                        who: p,
                        why: doc,
                        lines: lines.unwrap_or_default(),
                        pick: out.map(|o| o.mv),
                    });
                }
            }
        }
        kick(&lab);
    });
    Ok(())
}

fn start_list(lab: &Shared) {
    let mut l = lock(lab);
    if l.job.is_some() {
        return;
    }
    let p = l.game.state.current;
    let state = l.game.state;
    let version = l.pos;
    l.job = Some(Job {
        kind: "moves",
        seat: p,
        started: Instant::now(),
        expect: 1.0,
    });
    drop(l);
    let lab = lab.clone();
    std::thread::spawn(move || {
        let r = eval::rank_all_capped(&state, p, HUMAN_LIST, HUMAN_BUDGET);
        let moves: Vec<Value> = r
            .moves
            .iter()
            .map(|(m, score)| {
                let after = eval::successor(&state, p, m);
                json!({
                    "text": ui::row_text(m), "score": score,
                    "workers": worker_moves(&state, &after, p),
                    "diff": lines_text(ui::diff_lines(&state, &after)),
                })
            })
            .collect();
        let doc = json!({"total": r.total, "distinct": r.distinct, "exhaustive": r.exhaustive,
                         "note": r.note, "moves": moves});
        let mut l = lock(&lab);
        l.job = None;
        l.version += 1;
        if l.pos == version {
            l.human = Some(HumanList {
                version,
                moves: r.moves.into_iter().map(|(m, _)| m).collect(),
                json: doc,
            });
        }
    });
}

// ===========================================================================
// JSON: the position, and an explained turn
// ===========================================================================

const LINES: usize = 10;

fn pts(v: f32) -> f32 {
    v.clamp(-0.999, 0.999).atanh() * Z_SCALE
}

fn lines_text(ls: Vec<ratatui::text::Line<'static>>) -> Vec<String> {
    ls.into_iter()
        .map(|l| {
            l.spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect::<String>()
        })
        .collect()
}

fn loc_json(w: WorkerLoc) -> Value {
    match w {
        WorkerLoc::Locked => json!("locked"),
        WorkerLoc::Available => json!("hand"),
        WorkerLoc::FirstPlayerSpace => json!("first"),
        WorkerLoc::OnGear { gear, pos } => json!({"gear": gear.idx(), "pos": pos.0}),
    }
}

/// The mover's workers that changed place between two positions.
fn worker_moves(a: &GameState, b: &GameState, p: PlayerId) -> Vec<Value> {
    (0..WORKERS_PER_PLAYER)
        .map(|i| p.idx() * WORKERS_PER_PLAYER + i)
        .filter(|&w| a.workers[w] != b.workers[w])
        .map(|w| json!({"w": w, "from": loc_json(a.workers[w]), "to": loc_json(b.workers[w])}))
        .collect()
}

fn board(g: &GameState, viewer: PlayerId) -> Value {
    let gears: Vec<Value> = Gear::ALL
        .iter()
        .map(|&gear| {
            let spaces: Vec<Value> = (0..gear.size())
                .map(|i| {
                    let pos = Pos(i);
                    let info = ui::space_info(g, viewer, gear, pos);
                    let occ = g.gears[gear.idx()]
                        .at(pos)
                        .map(|w| g.players[w.owner().idx()].color.letter().to_string());
                    let tiles = (gear == Gear::Palenque && (2..=5).contains(&i)).then(|| {
                        let t = g.palenque[i as usize];
                        json!({"corn": t.corn, "wood": t.wood})
                    });
                    let skull = gear == Gear::Chichen && g.chichen_filled & (1 << i) != 0;
                    json!({"label": info.label, "live": info.live, "occ": occ, "tiles": tiles, "skull": skull})
                })
                .collect();
            json!({"name": gear.name(), "spaces": spaces})
        })
        .collect();

    let players: Vec<Value> = PlayerId::ALL
        .iter()
        .map(|&q| {
            let pl = &g.players[q.idx()];
            let (mut locked, mut avail, mut placed) = (0, 0, 0);
            for w in 0..WORKERS_PER_PLAYER {
                match g.workers[q.idx() * WORKERS_PER_PLAYER + w] {
                    WorkerLoc::Locked => locked += 1,
                    WorkerLoc::Available => avail += 1,
                    _ => placed += 1,
                }
            }
            let buildings: Vec<Value> = (1..=32u8)
                .filter(|b| pl.buildings & (1 << (b - 1)) != 0)
                .map(|b| json!(ui::building_text(BuildingId(b))))
                .collect();
            let monuments: Vec<Value> = (1..=13u8)
                .filter(|m| pl.monuments & (1 << (m - 1)) != 0)
                .map(|m| json!(ui::monument_text(MonumentId(m))))
                .collect();
            json!({
                "color": pl.color.letter().to_string(), "corn": pl.corn, "res": pl.res,
                "points": pl.points, "corn_tiles": pl.corn_tiles, "wood_tiles": pl.wood_tiles,
                "temples": [g.temples[0][q.idx()], g.temples[1][q.idx()], g.temples[2][q.idx()]],
                "research": g.research[q.idx()],
                "workers": {"locked": locked, "available": avail, "placed": placed},
                "free_workers": pl.free_workers,
                "buildings": buildings, "monuments": monuments,
                "estimate": heuristic(g, q), "components": components(g, q).terms(),
            })
        })
        .collect();

    let up_b: Vec<Value> = g
        .buildings_up
        .iter()
        .flatten()
        .map(|&b| {
            let d = bdef(b);
            json!({"id": b.0, "text": ui::building_text(b), "cost": ui::cost_letters(d.cost),
                   "color": d.color.letter().to_string()})
        })
        .collect();
    let up_m: Vec<Value> = g
        .monuments_up
        .iter()
        .flatten()
        .map(|&m| json!({"id": m.0, "text": ui::monument_text(m), "cost": ui::cost_letters(mdef(m).cost)}))
        .collect();
    let temples: Vec<Value> = TEMPLES
        .iter()
        .map(|t| json!({"steps": t.steps, "points": &t.points[..t.steps as usize], "prize": [t.age1_prize, t.age2_prize]}))
        .collect();
    let fp = g
        .first_player_space
        .map(|w| g.players[w.owner().idx()].color.letter().to_string());
    let wloc: Vec<Value> = g.workers.iter().map(|&w| loc_json(w)).collect();

    json!({"day": g.day, "age": g.age, "current": g.current.0, "first_player": g.first_player.0,
           "accumulated_corn": g.accumulated_corn, "skulls_remaining": g.skulls_remaining,
           "first_player_space": fp, "over": g.over, "scores": g.scores(),
           "decks": [g.age1.remaining(), g.age2.remaining()],
           "gears": gears, "players": players, "wloc": wloc,
           "buildings_up": up_b, "monuments_up": up_m, "temples": temples})
}

/// One explained turn: `explain::ExplainView` for a page instead of a terminal.
/// See `src/explain.rs` for what each number is and how sure it is.
fn explain_json(
    before: &GameState,
    p: PlayerId,
    out: Option<&TurnOutcome>,
    why: Option<&TurnExplanation>,
    took: Duration,
    agent: &str,
) -> Value {
    let played = out.map(|o| ui::row_text(&o.mv));
    let head = json!({"who": p.0, "day": before.day, "agent": agent, "took": took.as_secs_f32(),
                      "played": played});
    let Some(why) = why else {
        return json!({"head": head, "searched": false});
    };
    let base = components(before, p).terms();
    let rival = |s: &GameState| {
        PlayerId::ALL
            .iter()
            .filter(|&&q| q != p)
            .map(|&q| heuristic(s, q))
            .fold(f32::MIN, f32::max)
    };
    let rival0 = rival(before);
    let lines: Vec<Value> = why
        .lines
        .iter()
        .take(LINES)
        .map(|l| {
            let after = eval::successor(before, p, &l.mv);
            let gains = l.leads_to.map(|s| {
                let t = components(&s, p).terms();
                (0..8).map(|i| t[i] - base[i]).collect::<Vec<f32>>()
            });
            let next: Vec<Value> = l
                .next
                .iter()
                .map(|r| {
                    let text = match &r.mv {
                        Some(m) => ui::row_text(m),
                        None => r
                            .steps
                            .iter()
                            .map(ui::step_label)
                            .collect::<Vec<_>>()
                            .join(" › "),
                    };
                    json!({"who": r.who.0, "text": text, "share": r.share, "visits": r.visits})
                })
                .collect();
            json!({
                "text": ui::row_text(&l.mv), "share": l.share, "visits": l.visits,
                "pts": pts(l.value),
                "played": out.is_some_and(|o| l.mv.same_effect(&o.mv)),
                "final": l.outlook.map(|x| x.score),
                "place": l.outlook.and_then(|x| x.place),
                "gains": gains, "rival": l.leads_to.map(|s| rival(&s) - rival0),
                "diff": lines_text(ui::diff_lines(before, &after)),
                "workers": worker_moves(before, &after, p),
                "next": next,
            })
        })
        .collect();
    let decisions: Vec<Value> = out
        .map(|o| ui::decisions_from(&o.nodes))
        .unwrap_or_default()
        .iter()
        .map(|d| {
            json!({"phase": d.phase, "chosen": d.chosen, "share": d.share, "runner_up": d.runner_up,
                   "edges": d.edges, "visits": d.visits, "pts": d.points()})
        })
        .collect();
    let did = out.map(|o| lines_text(ui::diff_lines(before, &eval::successor(before, p, &o.mv))));
    json!({"head": head, "searched": true, "sims": why.sims, "committed": why.committed,
           "nodes": why.nodes, "distinct": why.lines.len(), "lines": lines,
           "decisions": decisions, "did": did,
           "wloc": before.workers.iter().map(|&w| loc_json(w)).collect::<Vec<_>>()})
}

fn state_json(l: &Lab) -> Value {
    let g = &l.game.state;
    let turns: Vec<Value> = l
        .turns
        .iter()
        .enumerate()
        .map(|(i, t)| json!({"i": i, "who": t.who.0, "day": t.day, "text": t.text}))
        .collect();
    // The last turn in full, so the page can show it and animate the round end
    // from the position the move left to the one the calendar turned to.
    let last = l.turns.last().map(|t| {
        json!({"i": l.turns.len() - 1, "who": t.who.0, "why": t.why,
               "before": board(&t.before, t.who), "after_move": board(&t.after_move, t.who)})
    });
    let job = l.job.as_ref().map(|j| {
        json!({"kind": j.kind, "seat": j.seat.0, "elapsed": j.started.elapsed().as_secs_f32(), "expect": j.expect})
    });
    let pending = l
        .pending
        .as_ref()
        .filter(|p| p.version == l.pos)
        .map(|p| json!({"who": p.who.0, "why": p.why}));
    let human = l
        .human
        .as_ref()
        .filter(|h| h.version == l.pos)
        .map(|h| h.json.clone());
    json!({
        "v": l.version, "seed": l.seed, "specs": l.specs, "adviser": l.adviser,
        "names": l.agents.iter().map(|a| a.as_ref().map(|a| a.name())).collect::<Vec<_>>(),
        "board": board(g, g.current), "turns": turns, "last": last, "job": job,
        "pending": pending, "human": human, "autoplay": l.autoplay,
        "delay": l.delay.as_millis() as u64, "error": l.error, "net": net_path(),
    })
}

fn turn_json(l: &Lab, i: usize) -> Option<Value> {
    let t = l.turns.get(i)?;
    Some(
        json!({"i": i, "who": t.who.0, "day": t.day, "text": t.text, "why": t.why,
                "before": board(&t.before, t.who)}),
    )
}

// ===========================================================================
// Arena: the real binary, read through its progress file
// ===========================================================================

fn arena_start(l: &mut Lab, body: &Value) -> Result<(), String> {
    if let Some(a) = l.arena.as_mut() {
        if a.child.try_wait().ok().flatten().is_none() {
            return Err("an arena run is already going: stop it first".into());
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bin = exe.with_file_name("arena");
    if !bin.exists() {
        return Err(format!(
            "{} is not built: cargo build --release --bin arena",
            bin.display()
        ));
    }
    let s = |k: &str| {
        body.get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let (cand, base) = (s("cand"), s("base"));
    if cand.is_empty() || base.is_empty() {
        return Err("both agents need a spec".into());
    }
    // Checked here so a typo is an error on the page, not a dead child process.
    parse_analysis_agent(&cand).map_err(|e| format!("agent A: {e}"))?;
    parse_analysis_agent(&base).map_err(|e| format!("agent B: {e}"))?;
    let games = body
        .get("games")
        .and_then(Value::as_u64)
        .unwrap_or(120)
        .clamp(4, 100_000) as usize;
    let mode = if s("mode") == "pairs" {
        "pairs"
    } else {
        "solo"
    };
    let dir = Path::new("data/lab");
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let out = dir.join(format!("arena-{}.jsonl", tzolkin::record::now_unix()));
    let seed = body
        .get("seed")
        .and_then(Value::as_u64)
        .unwrap_or(1_000_000);
    let child = Command::new(&bin)
        .args([
            "--candidate",
            &cand,
            "--baseline",
            &base,
            "--games",
            &games.to_string(),
        ])
        .args([
            "--mode",
            mode,
            "--seed",
            &seed.to_string(),
            "--quiet",
            "--out",
        ])
        .arg(&out)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start arena: {e}"))?;
    l.arena = Some(Arena {
        child,
        out,
        cand,
        base,
        games,
        started: Instant::now(),
    });
    Ok(())
}

fn arena_json(l: &mut Lab) -> Value {
    let Some(a) = l.arena.as_mut() else {
        return json!({"running": false});
    };
    let running = a.child.try_wait().ok().flatten().is_none();
    let text = std::fs::read_to_string(&a.out).unwrap_or_default();
    let mut centred = Vec::new();
    let mut games = 0u64;
    for line in text.lines() {
        if let Ok(v) = serde_json::from_str::<Value>(line) {
            if let Some(c) = v.get("centred").and_then(Value::as_f64) {
                centred.push(c);
                games += v.get("games").and_then(Value::as_u64).unwrap_or(0);
            }
        }
    }
    // The running estimate after each block, as `arena` prints it: over block
    // means, because the games in a block share a deal and are correlated.
    let curve: Vec<Value> = (1..=centred.len())
        .map(|n| {
            let s = Summary::of(&centred[..n]);
            json!({"n": n, "mean": s.mean, "ci": (n > 1).then_some(s.ci)})
        })
        .collect();
    json!({"running": running, "cand": a.cand, "base": a.base, "games_target": a.games,
           "games": games, "blocks": centred.len(), "curve": curve,
           "elapsed": a.started.elapsed().as_secs_f32(), "out": a.out.display().to_string()})
}

// ===========================================================================
// HTTP
// ===========================================================================

struct Req {
    method: String,
    path: String,
    query: HashMap<String, String>,
    body: Value,
}

fn read_req(s: &mut TcpStream) -> Option<Req> {
    let mut r = BufReader::new(s.try_clone().ok()?);
    let mut first = String::new();
    r.read_line(&mut first).ok()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 {
            break;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut buf = vec![0u8; len.min(1 << 20)];
    r.read_exact(&mut buf).ok()?;
    let body = serde_json::from_slice(&buf).unwrap_or(Value::Null);
    let (path, q) = target.split_once('?').unwrap_or((&target, ""));
    let query = q
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Some(Req {
        method,
        path: path.to_string(),
        query,
        body,
    })
}

fn respond(s: &mut TcpStream, status: u16, ctype: &str, body: &[u8]) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        409 => "Conflict",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
}

fn page() -> Vec<u8> {
    // Read from disk when it is there, so the page can be edited with the
    // server running; the copy compiled in is the fallback.
    let disk = Path::new(env!("CARGO_MANIFEST_DIR")).join("web/lab.html");
    std::fs::read(disk).unwrap_or_else(|_| include_bytes!("../../web/lab.html").to_vec())
}

fn handle(mut s: TcpStream, lab: Shared) {
    let Some(req) = read_req(&mut s) else { return };
    let ok = |v: Value| (200u16, v);
    let err = |code: u16, m: String| (code, json!({"error": m}));
    let (status, v) = match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => {
            respond(&mut s, 200, "text/html; charset=utf-8", &page());
            return;
        }
        ("GET", "/api/state") => {
            let l = lock(&lab);
            let since: u64 = req
                .query
                .get("v")
                .and_then(|v| v.parse().ok())
                .unwrap_or(u64::MAX);
            if since == l.version {
                // Unchanged: just the clock on a running search.
                let job = l.job.as_ref().map(|j| {
                    json!({"kind": j.kind, "seat": j.seat.0, "elapsed": j.started.elapsed().as_secs_f32(), "expect": j.expect})
                });
                ok(
                    json!({"v": l.version, "same": true, "job": job, "autoplay": l.autoplay, "busy_pending": l.pending.is_some()}),
                )
            } else {
                ok(state_json(&l))
            }
        }
        ("GET", "/api/turn") => {
            let l = lock(&lab);
            let i: usize = req
                .query
                .get("i")
                .and_then(|v| v.parse().ok())
                .unwrap_or(usize::MAX);
            match turn_json(&l, i) {
                Some(v) => ok(v),
                None => err(404, "no such turn".into()),
            }
        }
        ("POST", "/api/new") => {
            let mut l = lock(&lab);
            let seed = req
                .body
                .get("seed")
                .and_then(Value::as_u64)
                .unwrap_or_else(|| l.game.rng.gen_range(1..100_000));
            l.new_game(seed);
            ok(json!({"v": l.version}))
        }
        ("POST", "/api/seat") => {
            let mut l = lock(&lab);
            let seat = req.body.get("seat").and_then(Value::as_u64).unwrap_or(99) as usize;
            let spec = req
                .body
                .get("spec")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if seat >= N_PLAYERS {
                err(400, "seat must be 0-3".into())
            } else {
                match l.set_seat(seat, &spec) {
                    Ok(()) => {
                        l.version += 1;
                        ok(json!({"v": l.version}))
                    }
                    Err(e) => err(400, e),
                }
            }
        }
        ("POST", "/api/adviser") => {
            let mut l = lock(&lab);
            let spec = req
                .body
                .get("spec")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            match l.agent(&spec) {
                Ok(_) => {
                    l.adviser = spec;
                    l.version += 1;
                    ok(json!({"v": l.version}))
                }
                Err(e) => err(400, e),
            }
        }
        ("POST", "/api/step") => match start_think(&lab, true) {
            Ok(()) => ok(json!({})),
            Err(e) => err(409, e),
        },
        ("POST", "/api/think") => match start_think(&lab, false) {
            Ok(()) => ok(json!({})),
            Err(e) => err(409, e),
        },
        ("POST", "/api/play") => {
            let mut l = lock(&lab);
            let p = l.game.state.current;
            let pick = |k: &str| req.body.get(k).and_then(Value::as_u64).map(|x| x as usize);
            let chosen: Option<(Move, Value)> = if let Some(i) = pick("line") {
                l.pending
                    .as_ref()
                    .filter(|x| x.version == l.pos)
                    .and_then(|x| x.lines.get(i).map(|m| (m.clone(), x.why.clone())))
            } else if let Some(i) = pick("move") {
                l.human.as_ref().filter(|h| h.version == l.pos).and_then(|h| h.moves.get(i).cloned()).map(|m| {
                    let why = l.pending.as_ref().filter(|x| x.version == l.pos).map(|x| x.why.clone());
                    (m, why.unwrap_or(json!({"head": {"who": p.0, "day": l.game.state.day, "agent": "you", "played": null}, "searched": false})))
                })
            } else if req.body.get("pick").is_some() {
                l.pending
                    .as_ref()
                    .filter(|x| x.version == l.pos)
                    .and_then(|x| x.pick.clone().map(|m| (m, x.why.clone())))
            } else {
                None
            };
            match chosen {
                Some((m, mut why)) if l.job.is_none() => {
                    if let Some(h) = why.get_mut("head") {
                        h["played"] = json!(ui::row_text(&m));
                    }
                    // The sub-decision chain is the path to the search's own
                    // pick; for any other move it would explain the wrong one.
                    if req.body.get("pick").is_none() {
                        why["decisions"] = json!([]);
                    }
                    // Marked by effect, not by text: two spellings of one turn
                    // (the same workers named in another order) are one line.
                    let seen: Vec<Move> = l
                        .pending
                        .as_ref()
                        .filter(|x| x.version == l.pos)
                        .map(|x| x.lines.clone())
                        .unwrap_or_default();
                    if let Some(ls) = why.get_mut("lines").and_then(Value::as_array_mut) {
                        for (x, line) in ls.iter_mut().zip(&seen) {
                            x["played"] = json!(line.same_effect(&m));
                        }
                    }
                    l.apply(p, Some(m), why);
                    ok(json!({"v": l.version}))
                }
                Some(_) => err(409, "a search is running".into()),
                None => err(
                    409,
                    "that move is not on offer any more — the position changed".into(),
                ),
            }
        }
        ("POST", "/api/autoplay") => {
            let mut l = lock(&lab);
            if let Some(on) = req.body.get("on").and_then(Value::as_bool) {
                l.autoplay = on;
            }
            if let Some(ms) = req.body.get("delay").and_then(Value::as_u64) {
                l.delay = Duration::from_millis(ms.min(20_000));
            }
            l.version += 1;
            ok(json!({"v": l.version}))
        }
        ("POST", "/api/back") => {
            // A search still running is for the position being left: it sees
            // `pos` change and drops its answer.
            let mut l = lock(&lab);
            if l.back() {
                ok(json!({"v": l.version}))
            } else {
                err(409, "nothing to go back to".into())
            }
        }
        ("POST", "/api/arena") => {
            let mut l = lock(&lab);
            match arena_start(&mut l, &req.body) {
                Ok(()) => ok(arena_json(&mut l)),
                Err(e) => err(400, e),
            }
        }
        ("POST", "/api/arena/stop") => {
            let mut l = lock(&lab);
            if let Some(a) = l.arena.as_mut() {
                let _ = a.child.kill();
                let _ = a.child.wait();
            }
            ok(arena_json(&mut l))
        }
        ("GET", "/api/arena") => {
            let mut l = lock(&lab);
            ok(arena_json(&mut l))
        }
        _ => err(404, format!("{} {}", req.method, req.path)),
    };
    if status == 200 && req.method == "POST" {
        kick(&lab);
    }
    respond(&mut s, status, "application/json", v.to_string().as_bytes());
}

// ===========================================================================
// main
// ===========================================================================

/// The newest main-line checkpoint, else the newest of any size.
fn net_path() -> Option<String> {
    let dir = Path::new("data/net/ckpt");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".safetensors"))
        .collect();
    names.sort();
    let pick = names
        .iter()
        .rev()
        .find(|n| n.starts_with("genm"))
        .or_else(|| names.last())?;
    Some(dir.join(pick).display().to_string())
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.iter().any(|a| a == "-h" || a == "--help") {
        print!("{HELP}");
        return;
    }
    let mut seed = 7u64;
    let mut port = DEFAULT_PORT;
    let mut open = false;
    let default_agent = match net_path() {
        Some(p) => format!("mcts:4096:{p}@0.5:deeper,pri=eval"),
        None => "mcts:4096:heuristic:deeper".into(),
    };
    let mut agent = default_agent.clone();
    let mut seat_specs: [Option<String>; N_PLAYERS] = Default::default();
    let mut i = 0;
    let die = |m: String| -> ! {
        eprintln!("lab: {m}\n\n{HELP}");
        std::process::exit(2)
    };
    while i < argv.len() {
        match argv[i].as_str() {
            "--agent" => {
                agent = argv
                    .get(i + 1)
                    .cloned()
                    .unwrap_or_else(|| die("--agent wants a spec".into()));
                i += 1;
            }
            "--seat" => {
                let n: usize = argv
                    .get(i + 1)
                    .and_then(|s| s.parse().ok())
                    .filter(|&n| n < N_PLAYERS)
                    .unwrap_or_else(|| die("--seat wants a seat 0-3".into()));
                seat_specs[n] = Some(
                    argv.get(i + 2)
                        .cloned()
                        .unwrap_or_else(|| die("--seat N wants a spec".into())),
                );
                i += 2;
            }
            "--port" => {
                port = argv
                    .get(i + 1)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| die("--port wants a number".into()));
                i += 1;
            }
            "--open" => open = true,
            s => {
                seed = s
                    .parse()
                    .unwrap_or_else(|_| die(format!("unknown argument {s:?}")))
            }
        }
        i += 1;
    }

    let mut lab = Lab {
        seed,
        game: Game::new(seed),
        specs: Default::default(),
        agents: Default::default(),
        cache: HashMap::new(),
        adviser: default_agent,
        turns: Vec::new(),
        undo: Vec::new(),
        version: 1,
        pos: 1,
        job: None,
        pending: None,
        human: None,
        autoplay: false,
        delay: Duration::from_millis(1200),
        cost: [1.5; N_PLAYERS],
        arena: None,
        error: None,
    };
    for p in 0..N_PLAYERS {
        let spec = seat_specs[p].clone().unwrap_or_else(|| agent.clone());
        if let Err(e) = lab.set_seat(p, &spec) {
            die(format!("seat {p}: {e}"));
        }
    }
    let lab: Shared = Arc::new(Mutex::new(lab));

    let addr = format!("127.0.0.1:{port}");
    let listener =
        TcpListener::bind(&addr).unwrap_or_else(|e| die(format!("cannot listen on {addr}: {e}")));
    let url = format!("http://{addr}");
    println!("Tzolk'in Lab on {url}   (ctrl-c to stop)");
    if open {
        let _ = Command::new("open").arg(&url).spawn();
    }
    kick(&lab);
    for s in listener.incoming().flatten() {
        let lab = lab.clone();
        std::thread::spawn(move || handle(s, lab));
    }
}

//! The Brass GUI's engine side, served by `src/bin/brass-gui.rs` to `web/`.
//!
//! A session is one game: the deal, an agent per seat, and the line played
//! so far as a snapshot per position (so any position can be shown or
//! analysed at once). Playing from an earlier position starts a branch; the
//! main line is kept and can be restored.

pub mod check;
pub mod think;
pub mod view;

use crate::BrassGame;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use selfplay::nn::{softmax, Net, Scratch};
use selfplay::search::SearchCfg;
use selfplay::{BotFn, Game};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use think::Think;

/// One decision taken.
#[derive(Clone, Debug)]
pub struct Entry {
    pub action: u16,
    pub actor: u8,
    pub kind: u8,
    pub round: u8,
    pub era: u8,
    pub text: String,
    /// What the engine did by itself afterwards (forced steps, resources,
    /// flips, income, draws).
    pub events: Vec<String>,
    /// Who decided: an agent spec, or "you".
    pub by: String,
    /// The deciding agent's analysis (net and search agents).
    pub think: Option<Think>,
}

/// A line of play: `snaps[i]` is the position before `hist[i]`.
#[derive(Clone)]
pub struct Line {
    pub hist: Vec<Entry>,
    pub snaps: Vec<BrassGame>,
}

pub enum Seat {
    Human,
    Random,
    Bot(BotFn<BrassGame>),
    Net { net: Arc<Net>, temp: f32 },
    Search { net: Arc<Net>, cfg: SearchCfg },
    /// An agent outside this program (a replayed game's BrassZero seat):
    /// it never moves here.
    External,
}

pub struct Session {
    pub n: u8,
    pub deal: u64,
    pub seats: Vec<String>,
    pub start_events: Vec<String>,
    pub line: Line,
    /// While exploring: (branch point, the main line).
    pub main: Option<(usize, Line)>,
    nets: HashMap<String, Arc<Net>>,
    think_cache: HashMap<(usize, String), Think>,
    trace_cache: HashMap<String, Vec<Vec<f32>>>,
    rng: SmallRng,
    sc: Scratch,
}

type R<T> = Result<T, String>;

/// `…/nets/latest` in a spec means that run's newest net right now. The
/// runs prune old nets, so specs are resolved to a concrete file when a game
/// or an analysis starts (and the net then stays loaded).
pub fn resolve_spec(spec: &str) -> String {
    let Some(i) = spec.find("/nets/latest") else { return spec.to_string() };
    let start = spec.find(':').map(|k| k + 1).unwrap_or(0);
    let dir = Path::new(&spec[start..i + 5]);
    let newest = std::fs::read_dir(dir)
        .ok()
        .and_then(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "safetensors")).max());
    match newest {
        Some(p) => format!("{}{}{}", &spec[..start], p.display(), &spec[i + 12..]),
        None => spec.to_string(),
    }
}

/// Sample an index from `prior` sharpened or flattened by `temp`.
fn sample(prior: &[f32], temp: f32, rng: &mut SmallRng) -> usize {
    let lg: Vec<f32> = prior.iter().map(|p| p.max(1e-12).ln()).collect();
    let mut pr = Vec::new();
    softmax(&lg, temp, &mut pr);
    let x: f32 = rng.gen();
    let mut acc = 0.0;
    for (i, &q) in pr.iter().enumerate() {
        acc += q;
        if acc >= x {
            return i;
        }
    }
    pr.len() - 1
}

impl Session {
    pub fn new(n: u8, deal: u64, seats: Vec<String>) -> R<Session> {
        if !(2..=4).contains(&n) || seats.len() != n as usize {
            return Err(format!("need 2-4 players and one seat spec each (got {n}, {})", seats.len()));
        }
        let seats: Vec<String> = seats.iter().map(|s| resolve_spec(s)).collect();
        brass::trace::take();
        let mut g = BrassGame::new(n, deal);
        g.to_move();
        let mut s = Session {
            n,
            deal,
            seats,
            start_events: brass::trace::take(),
            line: Line { hist: vec![], snaps: vec![g] },
            main: None,
            nets: HashMap::new(),
            think_cache: HashMap::new(),
            trace_cache: HashMap::new(),
            rng: SmallRng::seed_from_u64(deal ^ 0x5eed),
            sc: Scratch::default(),
        };
        for i in 0..s.seats.len() {
            let sp = s.seats[i].clone();
            s.seat(&sp)?;
        }
        Ok(s)
    }

    fn net(&mut self, path: &str) -> R<Arc<Net>> {
        if let Some(n) = self.nets.get(path) {
            return Ok(n.clone());
        }
        if !Path::new(path).exists() {
            return Err(format!("no net at {path}"));
        }
        let net = Arc::new(Net::load(path, &BrassGame::spec()).map_err(|e| e.to_string())?);
        self.nets.insert(path.to_string(), net.clone());
        Ok(net)
    }

    /// Parse a seat spec: human, random, bot:greedy, net:PATH[@TEMP], search:PATH[@OPTS].
    pub fn seat(&mut self, spec: &str) -> R<Seat> {
        if spec == "human" {
            Ok(Seat::Human)
        } else if spec.starts_with("bz") {
            Ok(Seat::External)
        } else if spec == "random" {
            Ok(Seat::Random)
        } else if let Some(b) = spec.strip_prefix("bot:") {
            BrassGame::bot(b).map(Seat::Bot).ok_or(format!("no bot {b}"))
        } else if let Some(rest) = spec.strip_prefix("net:") {
            let (path, temp) = match rest.rsplit_once('@') {
                Some((p, t)) => (p, t.parse().map_err(|_| format!("bad temperature in {spec}"))?),
                None => (rest, 0.0),
            };
            Ok(Seat::Net { net: self.net(path)?, temp })
        } else if let Some(rest) = spec.strip_prefix("search:") {
            let (path, opt) = rest.rsplit_once('@').unwrap_or((rest, "sims=16,k=4,turns=10"));
            let cfg = SearchCfg::parse(opt)?;
            Ok(Seat::Search { net: self.net(path)?, cfg })
        } else {
            Err(format!("bad seat spec {spec:?}"))
        }
    }

    /// Rebuild a recorded game (the bridge's `--record`): `actions` holds
    /// every step, forced single-option ones included, which this engine
    /// applies by itself and so are skipped. Our net seats' analyses are
    /// recomputed, so their thinking can be inspected. The final scores must
    /// match the record's.
    pub fn replay(n: u8, deal: u64, seats: Vec<String>, actions: &[u16], vp: &[i64]) -> R<Session> {
        let mut s = Session::new(n, deal, seats)?;
        brass::trace::set_manual(true);
        let mut shadow = BrassGame::new(n, deal);
        brass::trace::set_manual(false);
        let mut legal = Vec::new();
        for &a in actions {
            brass::trace::set_manual(true);
            shadow.to_move().ok_or("the record goes past the end of the game")?;
            shadow.legal(&mut legal);
            let forced = legal.len() == 1;
            shadow.apply(a);
            brass::trace::set_manual(false);
            if forced {
                continue;
            }
            let p = s.mover().ok_or("replay: the game ended early")?;
            let spec = s.seats[p as usize].clone();
            let think = match s.seat(&spec)? {
                Seat::Net { net, .. } => {
                    let g = *s.end();
                    Some(think::analyse(&spec, &net, &g, None, &mut s.rng, &mut s.sc))
                }
                _ => None,
            };
            s.push(a, spec, think)?;
        }
        let got: Vec<i64> = s.end().s.players[..n as usize].iter().map(|p| p.vp as i64).collect();
        if got != vp {
            return Err(format!("replay mismatch: final VP {got:?}, recorded {vp:?}"));
        }
        Ok(s)
    }

    pub fn len(&self) -> usize {
        self.line.hist.len()
    }

    pub fn end(&self) -> &BrassGame {
        self.line.snaps.last().unwrap()
    }

    pub fn mover(&self) -> Option<u8> {
        let mut g = *self.end();
        g.to_move()
    }

    fn push(&mut self, action: u16, by: String, think: Option<Think>) -> R<()> {
        let mut g = *self.end();
        let actor = g.to_move().ok_or("the game is over")?;
        let mut legal = Vec::new();
        g.legal(&mut legal);
        if !legal.contains(&action) {
            return Err(format!("action {action} is not legal here"));
        }
        let (kind, round, era) = (g.decision_kind(), g.s.round, g.s.era);
        let text = g.action_name(action);
        brass::trace::take();
        g.apply(action);
        g.to_move();
        let events = brass::trace::take();
        self.line.hist.push(Entry { action, actor, kind, round, era, text, events, by, think });
        self.line.snaps.push(g);
        self.trace_cache.clear();
        Ok(())
    }

    /// The agent to move at the end of the line makes one decision.
    /// Ok(false): a human is to move, or the game is over.
    pub fn step_agent(&mut self) -> R<bool> {
        let Some(p) = self.mover() else { return Ok(false) };
        let spec = self.seats[p as usize].clone();
        let seat = self.seat(&spec)?;
        let g = *self.end();
        let mut gm = g;
        gm.to_move();
        let mut legal = Vec::new();
        gm.legal(&mut legal);
        let (action, think) = match seat {
            Seat::Human | Seat::External => return Ok(false),
            Seat::Random => (legal[self.rng.gen_range(0..legal.len())], None),
            Seat::Bot(f) => (legal[f(&gm, &legal, &mut self.rng)], None),
            Seat::Net { net, temp } => {
                let th = think::analyse(&spec, &net, &g, None, &mut self.rng, &mut self.sc);
                let j = if temp <= 0.0 { th.net_choice() } else { sample(&th.prior, temp, &mut self.rng) };
                (legal[j], Some(th))
            }
            Seat::Search { net, cfg } => {
                // Plays the search's own pick (with its Gumbel noise), as in training.
                let th = think::analyse(&spec, &net, &g, Some(&cfg), &mut self.rng, &mut self.sc);
                (legal[th.net_choice()], Some(th))
            }
        };
        self.push(action, spec, think)?;
        Ok(true)
    }

    /// Agents play until a human decision or the end, or until `until`:
    /// "action" = the next main action, "turn" = another player's turn,
    /// "round" = the next round, "end".
    pub fn run(&mut self, until: &str, max_steps: usize) -> R<usize> {
        let start = *self.end();
        let start_mover = self.mover();
        let mut k = 0;
        while k < max_steps && self.step_agent()? {
            k += 1;
            let mut g = *self.end();
            let Some(m) = g.to_move() else { break };
            let act = g.decision_kind() == 0;
            let stop = match until {
                "action" => act,
                "turn" => act && Some(m) != start_mover,
                "round" => act && (g.s.round != start.s.round || g.s.era != start.s.era),
                _ => false,
            };
            if stop {
                break;
            }
        }
        Ok(k)
    }

    /// Play `action` at position `pos`. Before the end of the line this
    /// branches: the main line is kept (once) and the line cut at `pos`.
    pub fn play_at(&mut self, pos: usize, action: u16) -> R<()> {
        if pos > self.len() {
            return Err("no such position".into());
        }
        if pos < self.len() {
            if self.main.is_none() {
                self.main = Some((pos, self.line.clone()));
            }
            self.line.hist.truncate(pos);
            self.line.snaps.truncate(pos + 1);
            self.think_cache.retain(|k, _| k.0 < pos);
            self.trace_cache.clear();
        }
        self.push(action, "you".into(), None)
    }

    /// Back to the main line; returns the branch point.
    pub fn restore_main(&mut self) -> Option<usize> {
        let (pos, line) = self.main.take()?;
        self.line = line;
        self.think_cache.clear();
        self.trace_cache.clear();
        Some(pos)
    }

    /// An advisor's analysis of position `pos` (cached).
    pub fn think_at(&mut self, pos: usize, advisor: &str) -> R<Think> {
        let advisor = &resolve_spec(advisor);
        if let Some(t) = self.think_cache.get(&(pos, advisor.to_string())) {
            return Ok(t.clone());
        }
        let g = *self.line.snaps.get(pos).ok_or("no such position")?;
        if g.s.over {
            return Err("the game is over here".into());
        }
        let t = match self.seat(advisor)? {
            Seat::Net { net, .. } => think::analyse(advisor, &net, &g, None, &mut self.rng, &mut self.sc),
            Seat::Search { net, cfg } => think::analyse(advisor, &net, &g, Some(&cfg), &mut self.rng, &mut self.sc),
            _ => return Err("the advisor must be a net or search spec".into()),
        };
        self.think_cache.insert((pos, advisor.to_string()), t.clone());
        Ok(t)
    }

    /// Predicted final scores at every position of the line (cached).
    pub fn trace(&mut self, advisor: &str) -> R<Vec<Vec<f32>>> {
        let advisor = &resolve_spec(advisor);
        if let Some(t) = self.trace_cache.get(advisor) {
            return Ok(t.clone());
        }
        let net = match self.seat(advisor)? {
            Seat::Net { net, .. } | Seat::Search { net, .. } => net,
            _ => return Err("the advisor must be a net".into()),
        };
        let mut out = Vec::with_capacity(self.line.snaps.len());
        for chunk in self.line.snaps.chunks(256) {
            out.extend(think::values(&net, chunk, &mut self.sc));
        }
        self.trace_cache.insert(advisor.to_string(), out.clone());
        Ok(out)
    }

    fn advisor_net(&mut self, advisor: &str) -> R<Arc<Net>> {
        match self.seat(advisor)? {
            Seat::Net { net, .. } | Seat::Search { net, .. } => Ok(net),
            _ => Err("the advisor must be a net".into()),
        }
    }

    fn decision(&self, pos: usize) -> R<(BrassGame, u8)> {
        let mut g = *self.line.snaps.get(pos).ok_or("no such position")?;
        let p = g.to_move().ok_or("no decision here")?;
        Ok((g, p))
    }

    /// Paired play-outs of `actions` against `base` at `pos`, `n` worlds:
    /// each move's mean final margin for the mover, and its difference from
    /// `base` with a 95% interval.
    pub fn check(&mut self, pos: usize, advisor: &str, base: u16, actions: &[u16], n: usize) -> R<Value> {
        let advisor = &resolve_spec(advisor);
        let net = self.advisor_net(advisor)?;
        let (g, p) = self.decision(pos)?;
        let mut firsts = vec![Some(base)];
        firsts.extend(actions.iter().filter(|&&a| a != base).map(|&a| Some(a)));
        let res = check::playouts(&net, &g, &firsts, n, &mut self.rng);
        let m = |k: usize, j: usize| check::margin(&res[k][j], p as usize);
        let rows: Vec<Value> = firsts
            .iter()
            .enumerate()
            .map(|(j, f)| {
                let (mm, mci) = check::mean_ci(&(0..n).map(|k| m(k, j)).collect::<Vec<_>>());
                let (d, dci) = check::mean_ci(&(0..n).map(|k| m(k, j) - m(k, 0)).collect::<Vec<_>>());
                json!({"action": f.unwrap(), "margin": mm, "margin_ci": mci, "diff": d, "ci": dci})
            })
            .collect();
        Ok(json!({"pos": pos, "advisor": advisor, "base": base, "n": n, "rows": rows}))
    }

    /// Play the position out `n` times with no move forced: the actual final
    /// scores (mean and 95% interval per seat), to set against the predicted.
    pub fn playout(&mut self, pos: usize, advisor: &str, n: usize) -> R<Value> {
        let advisor = &resolve_spec(advisor);
        let net = self.advisor_net(advisor)?;
        let (g, p) = self.decision(pos)?;
        let res = check::playouts(&net, &g, &[None], n, &mut self.rng);
        let seats = g.n_players() as usize;
        let per: Vec<(f32, f32)> = (0..seats).map(|s| check::mean_ci(&res.iter().map(|r| r[0][s]).collect::<Vec<_>>())).collect();
        let (mm, mci) = check::mean_ci(&res.iter().map(|r| check::margin(&r[0], p as usize)).collect::<Vec<_>>());
        let wins = res.iter().filter(|r| (0..seats).all(|s| r[0][p as usize] >= r[0][s])).count();
        Ok(json!({"pos": pos, "advisor": advisor, "n": n, "mover": p,
                  "mean": per.iter().map(|x| x.0).collect::<Vec<_>>(), "ci": per.iter().map(|x| x.1).collect::<Vec<_>>(),
                  "margin": mm, "margin_ci": mci, "win_rate": wins as f32 / n as f32}))
    }

    /// Every main-action decision of the line where the value head's best
    /// guess differs from the policy's choice, biggest predicted gap first.
    pub fn scan(&mut self, advisor: &str) -> R<Value> {
        let advisor = resolve_spec(advisor);
        let mut rows = Vec::new();
        let mut surprises = Vec::new();
        let mut decisions = 0;
        for pos in 0..self.line.hist.len() {
            if self.line.hist[pos].kind != 0 {
                continue;
            }
            let (g, p) = self.decision(pos)?;
            let th = self.think_at(pos, &advisor)?;
            if th.legal.len() < 2 {
                continue;
            }
            decisions += 1;
            let root = check::margin(&th.value, p as usize);
            let guess = |i: usize| th.after[i].as_ref().map(|v| check::margin(v, p as usize) - root);
            let played = self.line.hist[pos].action;
            if let Some(k) = th.legal.iter().position(|&a| a == played) {
                if th.prior[k] < 0.05 {
                    surprises.push(json!({"pos": pos, "mover": p, "era": g.s.era, "round": g.s.round, "text": g.action_name(played),
                        "prior": th.prior[k], "by": self.line.hist[pos].by, "guess": guess(k)}));
                }
            }
            let pi = th.net_choice();
            let Some(vi) = (0..th.legal.len()).filter(|&i| guess(i).is_some()).max_by(|&a, &b| guess(a).partial_cmp(&guess(b)).unwrap()) else { continue };
            if vi == pi {
                continue;
            }
            let gap = guess(vi).unwrap() - guess(pi).unwrap_or(f32::NAN);
            rows.push(json!({"pos": pos, "mover": p, "era": g.s.era, "round": g.s.round, "gap": gap,
                "played": self.line.hist[pos].action,
                "policy": {"action": th.legal[pi], "text": g.action_name(th.legal[pi]), "prior": th.prior[pi], "guess": guess(pi)},
                "value": {"action": th.legal[vi], "text": g.action_name(th.legal[vi]), "prior": th.prior[vi], "guess": guess(vi)}}));
        }
        rows.sort_by(|a, b| b["gap"].as_f64().unwrap_or(0.0).partial_cmp(&a["gap"].as_f64().unwrap_or(0.0)).unwrap());
        surprises.sort_by(|a, b| a["prior"].as_f64().partial_cmp(&b["prior"].as_f64()).unwrap());
        Ok(json!({"advisor": advisor, "decisions": decisions, "rows": rows, "surprises": surprises}))
    }

    /// The log of the line: one row per decision.
    pub fn log_json(&self) -> Value {
        let rows: Vec<Value> = self
            .line
            .hist
            .iter()
            .map(|e| json!({"actor": e.actor, "kind": e.kind, "round": e.round, "era": e.era, "text": e.text,
                            "events": e.events, "by": e.by, "thought": e.think.is_some()}))
            .collect();
        json!({"rows": rows, "start_events": self.start_events,
               "branch": self.main.as_ref().map(|(p, l)| json!({"at": p, "main_len": l.hist.len()}))})
    }

    /// Position `pos`: the state, the decision taken there (if any) with its
    /// analysis, and the legal actions.
    pub fn position_json(&self, pos: usize, hide: &[bool]) -> R<Value> {
        let g = self.line.snaps.get(pos).ok_or("no such position")?;
        let mut gm = *g;
        let legal = if gm.to_move().is_some() {
            let mut l = Vec::new();
            gm.legal(&mut l);
            view::legal_json(&gm, &l)
        } else {
            vec![]
        };
        let taken = self.line.hist.get(pos).map(|e| {
            json!({"action": e.action, "actor": e.actor, "text": e.text, "by": e.by, "events": e.events,
                   "think": e.think.as_ref().map(|t| t.to_json())})
        });
        Ok(json!({"pos": pos, "len": self.len(), "state": view::state_json(g, hide), "legal": legal, "taken": taken,
                  "seats": self.seats, "deal": self.deal}))
    }
}

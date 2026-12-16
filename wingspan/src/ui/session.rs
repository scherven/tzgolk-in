//! One game behind the GUI: the state, who sits where, the log, undo, and the
//! JSON the page renders. Everything is read from the engine's own state and
//! `legal_steps`; nothing here re-implements a rule.

use crate::data::{self, BONUS_CARDS};
use crate::determinize;
use crate::engine::{self, Node};
use crate::frame::{Frame, Step};
use crate::ids::*;
use crate::score;
use crate::state::{Config, GameState, NO_BIRD};
use crate::ui::agent::{self, Agent};
use crate::ui::describe as d;
use crate::ui::json::J;
use rand::rngs::SmallRng;
use rand::SeedableRng;

pub struct LogEntry {
    pub n: u32,
    pub round: u8,
    /// The seat that acted (None for chance events).
    pub seat: Option<Seat>,
    pub full: String,
    /// Who may read `full` (None: everyone). Others read `public`.
    pub private_to: Option<Seat>,
    pub public: String,
}

struct Snap {
    s: GameState,
    rng: SmallRng,
    log_len: usize,
    n: u32,
    /// Was this snapshot taken at a decision of a human seat?
    human: bool,
    /// The legal step index taken from this position.
    chosen: usize,
    /// The agent's search at this decision (and the audit), if it searched.
    rec: Option<J>,
}

pub struct Session {
    pub seed: u64,
    /// The card sets in play (`agent::parse_sets` bits).
    pub sets: u16,
    pub specs: Vec<String>,
    agents: Vec<Option<Box<dyn Agent>>>,
    pub s: GameState,
    rng: SmallRng,
    pub log: Vec<LogEntry>,
    history: Vec<Snap>,
    /// Steps and chance events applied so far.
    pub n: u32,
    /// Audit each search agent's decision: search again with another seed,
    /// and on a world where the hidden cards are dealt differently.
    pub audit: bool,
    pending_rec: Option<J>,
}

impl Session {
    /// A new game with one agent spec per seat ("human" for a person).
    pub fn new(specs: &[String], seed: u64) -> Result<Session, String> {
        Session::with_sets(specs, seed, Config::core(2).sets)
    }

    /// A new game with the card sets `sets` (`crate::agent::parse_sets`).
    pub fn with_sets(specs: &[String], seed: u64, sets: u16) -> Result<Session, String> {
        let n = specs.len();
        if !(2..=MAX_PLAYERS).contains(&n) {
            return Err(format!("{n} seats: Wingspan takes 2-5 players"));
        }
        let mut agents = Vec::new();
        for (i, sp) in specs.iter().enumerate() {
            agents.push(agent::make(sp, seed.wrapping_mul(31).wrapping_add(i as u64 + 1))?);
        }
        let mut ses = Session {
            seed,
            sets,
            specs: specs.to_vec(),
            agents,
            s: engine::new_game(crate::agent::game_config(n as u8, sets)),
            rng: SmallRng::seed_from_u64(seed),
            log: Vec::new(),
            history: Vec::new(),
            n: 0,
            audit: false,
            pending_rec: None,
        };
        ses.resolve_chance();
        Ok(ses)
    }

    pub fn is_human(&self, p: Seat) -> bool {
        self.agents.get(p.idx()).map_or(false, |a| a.is_none())
    }

    pub fn any_human(&self) -> bool {
        self.agents.iter().any(|a| a.is_none())
    }

    /// Replace one seat's agent mid-game.
    pub fn set_seat(&mut self, p: usize, spec: &str) -> Result<(), String> {
        if p >= self.specs.len() {
            return Err(format!("no seat {p}"));
        }
        self.agents[p] = agent::make(spec, self.seed ^ (p as u64 + 101) ^ self.n as u64)?;
        self.specs[p] = spec.to_string();
        Ok(())
    }

    /// The advisor's view of the pending decision (`ui::advice`). Only for a
    /// decision the page may see: in play mode, a human seat's own (or with
    /// `reveal`), since advice for another seat would use its private cards.
    pub fn advise(&self, spec: &str, sims: u32, reveal: bool) -> Result<J, String> {
        let Some(p) = self.mover() else { return Err("no decision pending".into()) };
        if let Some(o) = self.viewer(reveal) {
            if o != p {
                return Err(format!("advice is only for your own decisions ({} is deciding); tick Reveal all to see theirs", d::seat_name(p)));
            }
        }
        let a = agent::parse_spec(spec)?;
        let seed = self.seed.wrapping_mul(0x9E37_79B9).wrapping_add(self.n as u64);
        Ok(crate::ui::advice::advise(&self.s, p, &a, &agent::label_of(spec), sims, seed).set("at", self.n))
    }

    /// The seat whose decision is pending, if any.
    pub fn mover(&self) -> Option<Seat> {
        match engine::node(&self.s) {
            Node::Decision(p) => Some(p),
            _ => None,
        }
    }

    /// Resolve chance events until a decision or the end, logging each.
    fn resolve_chance(&mut self) {
        while engine::node(&self.s) == Node::Chance {
            let before = self.s;
            let o = engine::sample_chance(&self.s, &mut self.rng);
            engine::apply_chance(&mut self.s, o);
            let (full, private_to, public) = d::chance_text(&before, &self.s, o);
            self.push_log(None, before.round, full, private_to, public);
        }
    }

    fn push_log(&mut self, seat: Option<Seat>, round: u8, full: String, private_to: Option<Seat>, public: String) {
        self.n += 1;
        self.log.push(LogEntry { n: self.n, round, seat, full, private_to, public });
    }

    /// Apply legal step number `i` of the pending decision (whoever's it is).
    pub fn apply(&mut self, i: usize) -> Result<(), String> {
        let Some(p) = self.mover() else { return Err("no decision pending".into()) };
        let ls = engine::legal_steps(&self.s);
        let Some(&step) = ls.get(i) else { return Err(format!("no legal step {i} (there are {})", ls.len())) };
        let rec = self.pending_rec.take();
        self.history.push(Snap { s: self.s, rng: self.rng.clone(), log_len: self.log.len(), n: self.n, human: self.is_human(p), chosen: i, rec });
        let label = d::step_label(&self.s, p, step);
        // A bare Yes/No/Stop says nothing in the log without its question.
        let full = if matches!(step, Step::Yes | Step::No | Step::Stop) {
            format!("{}: {label} — {}", d::seat_name(p), d::prompt(&self.s))
        } else {
            format!("{}: {label}", d::seat_name(p))
        };
        let (private_to, public) = if d::step_is_private(&self.s, step) {
            (Some(p), format!("{}: (a hidden choice)", d::seat_name(p)))
        } else {
            (None, full.clone())
        };
        let round = self.s.round;
        engine::apply_step(&mut self.s, step);
        self.push_log(Some(p), round, full, private_to, public);
        self.resolve_chance();
        Ok(())
    }

    /// Let the agent on move take one step. Returns false (and does nothing)
    /// at a human decision or at the end.
    pub fn agent_step(&mut self) -> bool {
        let Some(p) = self.mover() else { return false };
        let ls = engine::legal_steps(&self.s);
        let s = self.s;
        let Some(Some(a)) = self.agents.get_mut(p.idx()) else { return false };
        let i = a.choose(&s, p, &ls).min(ls.len() - 1);
        let search = a.take_search();
        self.pending_rec = search.map(|r| self.search_rec(&s, p, &ls, &r, i));
        self.apply(i).is_ok()
    }

    /// The search an agent ran at `s` (what it considered, what it chose), and
    /// with `audit` the honesty check: the same search with another seed on
    /// the true state (B), and with that seed on a world where everything the
    /// mover cannot see is dealt again (C, a `determinize` of its view). An
    /// agent that looks only through its own view does no better at matching
    /// itself on the true state than on the re-dealt one: TV(A,B) ≈ TV(A,C).
    fn search_rec(&self, s: &GameState, p: Seat, ls: &[Step], r: &crate::mcts::SearchResult, chosen: usize) -> J {
        let k = ls.len();
        let shares = |r: &crate::mcts::SearchResult| -> (Vec<u32>, Vec<Option<f32>>, Vec<Option<f32>>) {
            let (mut v, mut q, mut pr) = (vec![0u32; k], vec![None; k], vec![None; k]);
            for (j, &(st, n, qq)) in r.steps.iter().enumerate() {
                if let Some(i) = ls.iter().position(|&x| x == st) {
                    v[i] = n;
                    q[i] = if n > 0 { Some(qq) } else { None };
                    pr[i] = r.priors.get(j).copied();
                }
            }
            (v, q, pr)
        };
        let norm = |v: &[u32]| -> Vec<f64> {
            let t: u32 = v.iter().sum();
            v.iter().map(|&x| if t > 0 { x as f64 / t as f64 } else { 0.0 }).collect()
        };
        let tv = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() / 2.0;
        let (va, qa, pa) = shares(r);
        let sa = norm(&va);
        let mut out = J::obj().set("seat", p.0).set("chosen", chosen).set("root_value", r.root_value as f64);
        let (mut b, mut c) = (None, None);
        let mut alt = J::Null;
        if self.audit {
            if let Ok(spec) = agent::parse_spec(&self.specs[p.idx()]) {
                let seed = self.seed.wrapping_mul(0x2545_F491_4F6C_DD1D).wrapping_add(self.n as u64 * 7919 + 1);
                let sims = va.iter().sum::<u32>().max(1);
                let rb = spec.player(seed).search(s, sims, false);
                let mut rng = SmallRng::seed_from_u64(seed ^ 0x5EED_A17E);
                let t = determinize::determinize(s, p, &mut rng);
                let rc = spec.player(seed).search(&t, sims, false);
                // What the re-dealt world changed: each other seat's hand and
                // bonus cards, true vs re-dealt.
                let hands: Vec<J> = s
                    .seats()
                    .filter(|&q| q != p)
                    .map(|q| {
                        let ids = |g: &GameState| J::arr(g.player(q).hand.iter().map(|c| c.0).collect::<Vec<_>>());
                        let bon = |g: &GameState| J::arr(g.player(q).bonus.iter().map(|b| b.0).collect::<Vec<_>>());
                        J::obj().set("seat", q.0).set("true_hand", ids(s)).set("alt_hand", ids(&t)).set("true_bonus", bon(s)).set("alt_bonus", bon(&t))
                    })
                    .collect();
                let top = |g: &GameState| J::arr(g.deck_top.iter().copied().collect::<Vec<_>>());
                alt = J::obj().set("others", hands).set("true_deck_top", top(s)).set("alt_deck_top", top(&t));
                b = rb;
                c = rc;
            }
        }
        let (vb, sb) = match &b { Some(r) => { let v = shares(r).0; let sh = norm(&v); (Some(v), Some(sh)) } None => (None, None) };
        let (vc, sc) = match &c { Some(r) => { let v = shares(r).0; let sh = norm(&v); (Some(v), Some(sh)) } None => (None, None) };
        let best_of = |v: &[u32]| (0..k).max_by_key(|&i| v[i]).unwrap_or(0);
        let steps: Vec<J> = (0..k)
            .map(|i| {
                let mut o = J::obj().set("i", i).set("visits", va[i]).set("share", sa[i]);
                if let Some(q) = qa[i] { o.push("q", q as f64); }
                if let Some(p) = pa[i] { o.push("prior", p as f64); }
                if let Some(x) = &sb { o.push("share_reseed", x[i]); }
                if let Some(x) = &sc { o.push("share_redealt", x[i]); }
                o
            })
            .collect();
        out.push("steps", steps);
        out.push("sims", va.iter().sum::<u32>());
        if let (Some(vb), Some(sb), Some(vc), Some(sc)) = (vb, sb, vc, sc) {
            out.push("tv_reseed", tv(&sa, &sb));
            out.push("tv_redealt", tv(&sa, &sc));
            out.push("pick_reseed", best_of(&vb));
            out.push("pick_redealt", best_of(&vc));
            out.push("alt", alt);
        }
        out
    }

    /// Agent steps until a human decision, the end, or `max` steps.
    pub fn run(&mut self, max: usize) -> usize {
        let mut k = 0;
        while k < max && self.agent_step() {
            k += 1;
        }
        k
    }

    /// Take back the last step; with `to_human`, back to the last decision
    /// a human seat made (so agents' replies are taken back too).
    pub fn undo(&mut self, to_human: bool) -> bool {
        let mut restored = None;
        while let Some(sn) = self.history.pop() {
            let human = sn.human;
            restored = Some(sn);
            if !to_human || human {
                break;
            }
        }
        let Some(sn) = restored else { return false };
        self.s = sn.s;
        self.rng = sn.rng;
        self.log.truncate(sn.log_len);
        self.n = sn.n;
        true
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// Whose eyes the page sees through: None = everything (watch mode, or the
    /// game is over). In play mode: the human on move, else the first human.
    pub fn viewer(&self, reveal: bool) -> Option<Seat> {
        self.viewer_at(&self.s, reveal)
    }

    fn viewer_at(&self, s: &GameState, reveal: bool) -> Option<Seat> {
        if reveal || !self.any_human() || s.over || engine::node(s) == Node::Terminal {
            return None;
        }
        let mover = match engine::node(s) {
            Node::Decision(p) => Some(p),
            _ => None,
        };
        if let Some(p) = mover.filter(|&p| self.is_human(p)) {
            return Some(p);
        }
        s.seats().find(|&p| self.is_human(p))
    }

    /// Everything the page draws, as seen by `viewer` (None = omniscient).
    pub fn snapshot(&self, reveal: bool) -> J {
        self.snapshot_at(reveal, None, None)
    }

    /// The snapshot of position `at` (0 = before the first step; the history
    /// of this game), or of the current position.
    /// `as_seat`: draw it through that seat's eyes (what it could know).
    pub fn snapshot_at(&self, reveal: bool, at: Option<usize>, as_seat: Option<Seat>) -> J {
        let snap = at.and_then(|k| self.history.get(k));
        let s = snap.map_or(&self.s, |h| &h.s);
        let log_len = snap.map_or(self.log.len(), |h| h.log_len);
        let viewer = match as_seat {
            // Seat(255): whoever is deciding at this position.
            Some(Seat(255)) => match engine::node(s) {
                Node::Decision(p) => Some(p),
                _ => self.viewer_at(s, reveal),
            },
            Some(o) if (o.0 as usize) < s.n() as usize => Some(o),
            _ => self.viewer_at(s, reveal),
        };
        let v = match viewer {
            Some(o) => determinize::view(s, o),
            None => *s,
        };
        let node = engine::node(s);
        let mover = match node {
            Node::Decision(p) => Some(p),
            _ => None,
        };
        let n = s.n() as usize;

        // ---- the pending decision -----------------------------------------
        let mut decision = J::obj();
        let (kind, seat) = match node {
            Node::Decision(p) => ("decision", Some(p.0)),
            Node::Chance => ("chance", None),
            Node::Terminal => ("terminal", None),
        };
        decision.push("kind", kind);
        decision.push("seat", seat);
        let may_see = match (mover, viewer) {
            (Some(_), None) => true,
            (Some(p), Some(o)) => p == o,
            _ => false,
        };
        decision.push("human", mover.map_or(false, |p| self.is_human(p)));
        decision.push("visible", may_see);
        if let Some(p) = mover {
            decision.push("prompt", if may_see { d::prompt(s) } else { format!("{} is thinking", d::seat_name(p)) });
            if may_see {
                decision.push("frame", format!("{:?}", s.stack.top().unwrap()));
                let steps: Vec<J> = engine::legal_steps(s)
                    .iter()
                    .enumerate()
                    .map(|(i, &st)| {
                        J::obj()
                            .set("i", i)
                            .set("label", d::step_label(s, p, st))
                            .set("debug", format!("{st:?}"))
                            .set("target", d::step_target(p, st))
                    })
                    .collect();
                decision.push("steps", steps);
            }
        } else if node == Node::Terminal {
            decision.push("prompt", "Game over");
        }

        // ---- shared board --------------------------------------------------
        let tray: Vec<J> = s.tray.iter().map(|&b| if b == NO_BIRD { J::Null } else { J::from(b) }).collect();
        let goals: Vec<J> = (0..4)
            .map(|r| {
                let g = s.goals[r];
                let counts: Vec<J> = (0..n).map(|p| J::from(score::goal_count(&v.players[p], g))).collect();
                let scored = (r as u8) < s.round || s.over;
                let pts: Vec<J> = if scored {
                    (0..n).map(|p| J::from(s.players[p].goal_points[r])).collect()
                } else {
                    let gp = score::goal_points(&v, r);
                    (0..n).map(|p| J::from(gp[p])).collect()
                };
                J::obj()
                    .set("round", r)
                    .set("text", d::goal_text(g))
                    .set("debug", format!("{g:?}"))
                    .set("counts", counts)
                    .set("points", pts)
                    .set("scored", scored)
                    .set("current", r as u8 == s.round && !s.over)
            })
            .collect();

        // ---- players -------------------------------------------------------
        let players: Vec<J> = (0..n)
            .map(|p| {
                let seat = Seat(p as u8);
                let tp = s.player(seat); // true state: counts
                let vp = v.player(seat); // the viewer's view: identities
                let see_all = viewer.map_or(true, |o| o == seat);
                let mat: Vec<J> = (0..3)
                    .map(|h| {
                        let row: Vec<J> = (0..tp.row_len[h] as usize)
                            .map(|c| {
                                let sl = &tp.mat[h][c];
                                let b = data::bird(CardId(sl.bird));
                                J::obj()
                                    .set("card", sl.bird)
                                    .set("eggs", sl.eggs)
                                    .set("limit", b.egg_limit)
                                    .set("cached", J::arr(sl.cached))
                                    .set("tucked", sl.tucked)
                                    .set("pink_spent", tp.pink_spent >> (h * 5 + c) & 1 == 1)
                            })
                            .collect();
                        J::Arr(row)
                    })
                    .collect();
                let hand: Vec<J> = vp
                    .hand
                    .iter()
                    .map(|c| {
                        J::obj()
                            .set("card", c.0)
                            .set("public", tp.hand_public.contains(c))
                            .set("discarding", see_all && tp.seen.contains(c))
                    })
                    .collect();
                let bonus: Vec<J> = vp
                    .bonus
                    .iter()
                    .map(|b| {
                        let def = &BONUS_CARDS[b.0 as usize];
                        let cnt = score::bonus_count(tp, b);
                        J::obj()
                            .set("id", b.0)
                            .set("name", def.name)
                            .set("count", cnt)
                            .set("points", def.vp.score(cnt))
                            .set("rule", format!("{:?} / {:?}", def.count, def.vp))
                    })
                    .collect();
                let bd = score::breakdown(&v, seat);
                // Hummingbirds and the track are public (Americas).
                let hum = J::arr(tp.hum.map(|x| if x == crate::state::NO_HUM { J::Null } else { J::from(x) }));
                let icons: Vec<J> = (0..5u8)
                    .map(|g| J::arr((0..9u8).map(|k| data::track_icon(tp.track_side, g, k)).collect::<Vec<_>>()))
                    .collect();
                let track = J::obj()
                    .set("pos", J::arr(tp.track))
                    .set("max", J::arr(tp.track_max))
                    .set("side", tp.track_side)
                    .set("icons", icons)
                    .set("points", crate::hum::track_points(tp));
                let hidden_bonus = tp.bonus.len() - vp.bonus.len();
                J::obj()
                    .set("seat", p)
                    .set("name", d::seat_name(seat))
                    .set("spec", self.specs[p].as_str())
                    .set("label", agent::label_of(&self.specs[p]))
                    .set("human", self.is_human(seat))
                    .set("food", J::arr(tp.food))
                    .set("setup_food", J::arr(if see_all { tp.setup_food } else { [0; N_FOOD] }))
                    .set("cubes", tp.cubes)
                    .set("mat", mat)
                    .set("hand", hand)
                    .set("hand_size", tp.hand.len())
                    .set("bonus", bonus)
                    .set("bonus_size", tp.bonus.len())
                    .set("bonus_hidden", hidden_bonus)
                    .set("goal_points", J::arr(tp.goal_points))
                    .set("hum", hum)
                    .set("track", track)
                    .set("spent_nectar", J::arr(tp.spent_nectar))
                    .set(
                        "score",
                        J::obj()
                            .set("birds", bd.birds)
                            .set("bonus", bd.bonus)
                            .set("goals", bd.goals)
                            .set("eggs", bd.eggs)
                            .set("cached", bd.cached)
                            .set("tucked", bd.tucked)
                            .set("nectar", bd.nectar)
                            .set("hum", bd.hum)
                            .set("total", bd.total())
                            .set("partial", hidden_bonus > 0),
                    )
            })
            .collect();

        // ---- log -----------------------------------------------------------
        let start = log_len.saturating_sub(600);
        let log: Vec<J> = self.log[start..log_len]
            .iter()
            .map(|e| {
                let full = match (viewer, e.private_to) {
                    (None, _) | (_, None) => true,
                    (Some(o), Some(q)) => o == q,
                };
                J::obj()
                    .set("n", e.n)
                    .set("round", e.round)
                    .set("seat", e.seat.map(|p| p.0))
                    .set("text", if full { e.full.as_str() } else { e.public.as_str() })
            })
            .collect();

        let stack: Vec<J> = if viewer.is_none() {
            { let mut v: Vec<J> = s.stack.iter().map(|f| J::from(format!("{f:?}"))).collect(); v.reverse(); v }
        } else {
            Vec::new()
        };

        let over = node == Node::Terminal;
        let result = if over {
            let ws = score::win_share(s);
            J::obj().set("scores", J::arr(score::scores(s)[..n].to_vec())).set("win_share", J::arr(ws[..n].to_vec()))
        } else {
            J::Null
        };

        J::obj()
            .set("seed", self.seed)
            .set("sets", if self.sets == crate::agent::implemented_sets() { "all".to_string() } else { crate::agent::sets_name(self.sets) })
            .set("americas", s.cfg.americas())
            .set("oceania", s.cfg.oceania())
            .set("garden", {
                let g: Vec<J> = s
                    .garden
                    .iter()
                    .map(|&m| {
                        let mut ids: Vec<u8> = (0..data::N_HUM as u8).filter(|&i| m >> i & 1 == 1).collect();
                        ids.sort_by_key(|&i| s.hum_h[i as usize]);
                        J::arr(ids) // bottom first; the last is the top
                    })
                    .collect();
                g
            })
            .set("hum_deck", s.hum_deck.count_ones())
            .set("n", n)
            .set("mode", if self.any_human() { "play" } else { "watch" })
            .set("viewer", viewer.map(|p| p.0))
            .set("round", s.round)
            .set("turns_this_round", s.turns_this_round)
            .set("first", s.first.0)
            .set("active", s.active.0)
            .set("over", over)
            .set("in_setup", s.stack.iter().any(|f| matches!(f, Frame::SetupDone)))
            .set("goal_side", format!("{:?}", s.cfg.goal_side))
            .set("decision", decision)
            .set("feeder", J::arr(s.feeder))
            .set("tray", tray)
            .set("deck", s.deck.len())
            .set("discard", s.discard.len())
            .set("discard_cards", J::arr(s.discard.iter().map(|c| c.0)))
            .set("pool", J::arr(s.limbo.intersect(&v.limbo).iter().map(|c| c.0)))
            .set("bonus_deck", s.bonus_deck.len())
            .set("eot_discards", s.eot_discards)
            .set("goals", goals)
            .set("players", players)
            .set("log", log)
            .set("stack", stack)
            .set("history", self.history_len())
            .set("steps_applied", snap.map_or(self.n, |h| h.n))
            .set("result", result)
            .set("at", snap.map(|_| at.unwrap()))
            .set("positions", self.history.len())
            .set("chosen", snap.map(|h| h.chosen))
            .set("rec", snap.and_then(|h| h.rec.clone()).unwrap_or(J::Null))
            .set("audit", self.audit_summary())
    }

    /// Over every audited decision so far: how often the re-run search picked
    /// the same step, and how far its visit shares moved (total variation).
    fn audit_summary(&self) -> J {
        let (mut n, mut tvr, mut tvd, mut sr, mut sd) = (0usize, 0.0f64, 0.0f64, 0usize, 0usize);
        let mut decs = Vec::new();
        for (k, h) in self.history.iter().enumerate() {
            let Some(r) = &h.rec else { continue };
            decs.push(J::from(k));
            let (Some(a), Some(b)) = (r.get_f64("tv_reseed"), r.get_f64("tv_redealt")) else { continue };
            n += 1;
            tvr += a;
            tvd += b;
            sr += (r.get_f64("pick_reseed") == Some(h.chosen as f64)) as usize;
            sd += (r.get_f64("pick_redealt") == Some(h.chosen as f64)) as usize;
        }
        let m = |x: f64| if n > 0 { x / n as f64 } else { 0.0 };
        J::obj()
            .set("decisions", n)
            .set("mean_tv_reseed", m(tvr))
            .set("mean_tv_redealt", m(tvd))
            .set("same_pick_reseed", m(sr as f64))
            .set("same_pick_redealt", m(sd as f64))
            .set("searched_positions", decs)
            .set("decision_seats", self.decision_seats())
    }

    /// For each history position: the seat deciding there if it had a real
    /// choice (more than one legal step), else -1.
    fn decision_seats(&self) -> Vec<J> {
        self.history
            .iter()
            .map(|h| match engine::node(&h.s) {
                Node::Decision(p) if engine::legal_steps(&h.s).len() > 1 => J::from(p.0 as i64),
                _ => J::from(-1i64),
            })
            .collect()
    }
}

/// Static card data for the page: every bird and bonus card, by id.
pub fn cards_json() -> J {
    let birds: Vec<J> = data::BIRDS
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let habs: Vec<J> = HABITATS.iter().filter(|&&h| b.lives_in(h)).map(|&h| J::from(h as u8)).collect();
            J::obj()
                .set("id", i)
                .set("name", b.name)
                .set("set", format!("{:?}", b.set))
                .set("points", b.points)
                .set("nest", format!("{:?}", b.nest))
                .set("egg_limit", b.egg_limit)
                .set("wingspan", b.wingspan)
                .set("habitats", habs)
                .set(
                    "cost",
                    J::obj().set("food", J::arr(b.cost.food)).set("wild", b.cost.wild).set("either", b.cost.either),
                )
                .set("color", format!("{:?}", b.color))
                .set("power", d::power_text(CardId(i as u16)))
                .set("predator", b.predator)
                .set("flocking", b.flocking)
        })
        .collect();
    let bonus: Vec<J> = BONUS_CARDS
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let (what, pays) = d::bonus_text(BonusId(i as u8));
            let birds: Vec<J> = match b.count {
                data::BonusCount::Flag(f) => data::BIRDS
                    .iter()
                    .enumerate()
                    .filter(|(_, x)| x.has_bonus_flag(f))
                    .map(|(k, _)| J::from(k))
                    .collect(),
                _ => Vec::new(),
            };
            J::obj()
                .set("id", i)
                .set("name", b.name)
                .set("set", format!("{:?}", b.set))
                .set("rule", format!("{:?} / {:?}", b.count, b.vp))
                .set("counts", what)
                .set("pays", pays)
                .set("birds", birds)
        })
        .collect();
    let hums: Vec<J> = data::HUMMINGBIRDS
        .iter()
        .enumerate()
        .map(|(i, h)| {
            J::obj()
                .set("id", i)
                .set("name", h.name)
                .set("group", h.group)
                .set("benefit", d::hum_benefit_text(h.benefit))
        })
        .collect();
    // Round goals by GOAL_TILES index * 2 + side (tools/bird_value.py).
    let goals: Vec<J> = data::GOAL_TILES
        .iter()
        .enumerate()
        .flat_map(|(i, t)| {
            [(2 * i, t.1), (2 * i + 1, t.2)].map(|(k, g)| J::obj().set("id", k).set("name", format!("{g:?}")).set("set", format!("{:?}", t.0)))
        })
        .collect();
    J::obj()
        .set("birds", birds)
        .set("bonus", bonus)
        .set("goals", goals)
        .set("hums", hums)
        .set("hum_groups", J::arr(d::HUM_GROUP_NAMES))
        .set("track_values", J::arr(data::TRACK_VALUE))
        .set(
            "set_names",
            J::arr(crate::agent::SET_NAMES.iter().filter(|(_, s)| crate::agent::set_implemented(*s)).map(|(n, _)| *n).collect::<Vec<_>>()),
        )
        .set("foods", J::arr(d::FOOD_NAMES))
        .set("faces", J::arr(d::FACE_NAMES))
        .set("habitats", J::arr(d::HABITAT_NAMES))
        .set("actions", J::arr(d::ACTION_NAMES))
        .set("agents", J::arr(agent::offered().into_iter().map(|(k, l, desc)| J::obj().set("spec", k).set("label", l).set("desc", desc))))
}

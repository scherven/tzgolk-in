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
        self.history.push(Snap { s: self.s, rng: self.rng.clone(), log_len: self.log.len(), n: self.n, human: self.is_human(p) });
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
        self.apply(i).is_ok()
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
        if reveal || !self.any_human() || self.s.over || engine::node(&self.s) == Node::Terminal {
            return None;
        }
        if let Some(p) = self.mover().filter(|&p| self.is_human(p)) {
            return Some(p);
        }
        self.s.seats().find(|&p| self.is_human(p))
    }

    /// Everything the page draws, as seen by `viewer` (None = omniscient).
    pub fn snapshot(&self, reveal: bool) -> J {
        let s = &self.s;
        let viewer = self.viewer(reveal);
        let v = match viewer {
            Some(o) => determinize::view(s, o),
            None => *s,
        };
        let node = engine::node(s);
        let mover = self.mover();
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
                    .set(
                        "score",
                        J::obj()
                            .set("birds", bd.birds)
                            .set("bonus", bd.bonus)
                            .set("goals", bd.goals)
                            .set("eggs", bd.eggs)
                            .set("cached", bd.cached)
                            .set("tucked", bd.tucked)
                            .set("total", bd.total())
                            .set("partial", hidden_bonus > 0),
                    )
            })
            .collect();

        // ---- log -----------------------------------------------------------
        let start = self.log.len().saturating_sub(600);
        let log: Vec<J> = self.log[start..]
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
            .set("sets", if self.sets == Config::core(2).sets { "core" } else { "all" })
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
            .set("steps_applied", self.n)
            .set("result", result)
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
        .map(|(i, b)| J::obj().set("id", i).set("name", b.name).set("rule", format!("{:?} / {:?}", b.count, b.vp)))
        .collect();
    J::obj()
        .set("birds", birds)
        .set("bonus", bonus)
        .set("foods", J::arr(d::FOOD_NAMES))
        .set("faces", J::arr(d::FACE_NAMES))
        .set("habitats", J::arr(d::HABITAT_NAMES))
        .set("actions", J::arr(d::ACTION_NAMES))
        .set("agents", J::arr(agent::offered().into_iter().map(|(k, l, desc)| J::obj().set("spec", k).set("label", l).set("desc", desc))))
}

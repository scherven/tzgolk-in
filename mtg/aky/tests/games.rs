//! Games played on from crowded boards, move by move the same in both engines, by both
//! seats, over several turns: every kind of answer at random (casts, abilities, attacks,
//! blocks, damage, responses). At every question both ask, the two views must be equal,
//! and a world with other hidden cards must show the same.
//!
//! `boards.rs` has one seat cast its hand in one main phase; here creatures die in combat,
//! change hands, come back, tokens and copies fight, planeswalkers are used and attacked,
//! permissions run out, and either seat is asked at any step. Answers go by the cards'
//! numbers, not by names, so two of a name are no trouble.
//!
//! Where the engines part (another question, another order of windows that can't be brought
//! together), the game ends; each reason is counted and printed, and so is what the views
//! had in them.
//!
//! Needs MTG_FORMAT and the card data (README). GAMES: how many (300), GAME: this one
//! alone, in words, FROM: the first. VERDICTS=N: at one question of N both floors judge, too. FILE: positions to start from, one a line, in place of
//! the random boards (the record's `code/reader/positions.py` makes them).
//! `cargo test --release -p mtg-aky -j 4 --test games -- --include-ignored --nocapture`.
#![recursion_limit = "1024"]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use antikythera_core::decision::{Choice, DecisionKind};
use antikythera_core::ids::ObjId;
use antikythera_core::state::Target;
use engine::ai_support::AiDecisionContract;
use engine::game::combat::AttackTarget;
use engine::game::engine::apply_as_current;
use engine::types::actions::GameAction;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use mtg_aky::act::{Act, Tgt};
use mtg_aky::cards::{ability_index, cards};
use mtg_aky::view::{Id, Types, View, Zone};
use mtg_aky::waiting::Waiting;
use mtg_aky::{eng, from_phase};
use mtg_room::puzzle::Card;
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[path = "walk/both.rs"]
mod both;
#[allow(dead_code)] // `floor.rs` uses the rest
mod pair;
mod walk;

use both::{board, format, Both, Cards, Seen, Stop};

type Count = BTreeMap<String, u32>;

fn other(e: impl Into<String>) -> Stop {
    Stop::Other(e.into())
}

/// phase goes on to a question with a choice, or to any damage to be split.
fn settle_there(s: &mut GameState) -> Result<(), String> {
    for _ in 0..5_000 {
        if matches!(s.waiting_for, WaitingFor::GameOver { .. } | WaitingFor::AssignCombatDamage { .. } | WaitingFor::AssignBlockerDamage { .. }) {
            return Ok(());
        }
        let both = [PlayerId(0), PlayerId(1)].into();
        let Some((owner, _)) = phase_ai::auto_play::eligible_ai_decision(s, &both) else { return Err(format!("stuck at {}", mtg_room::game::short_debug(&s.waiting_for))) };
        let mut list: Vec<GameAction> = AiDecisionContract::issue(s, owner).candidates.into_iter().map(|c| c.action).collect();
        list.retain(|a| *a != GameAction::CancelCast);
        if list.len() != 1 {
            return Ok(());
        }
        submit(s, list.remove(0))?;
    }
    Err("5,000 forced decisions".into())
}

fn submit(s: &mut GameState, action: GameAction) -> Result<(), String> {
    let what = format!("{action:?}");
    apply_as_current(s, action).map(|_| ()).map_err(|e| format!("{what:.200} refused: {e:?}"))
}

struct Game {
    b: Both,
    r: ChaCha8Rng,
    /// The moves so far, in words.
    log: Vec<String>,
    tell: bool,
    /// The last question seen by both.
    seen: Option<Seen>,
    /// What our engine was told to pay with, by phase's numbers: phase asks later.
    owed: Vec<Id>,
    /// Triggers of one card were put in an order, which no number tells apart (Quilled
    /// Greatwurm's, each with another creature and amount).
    vague: bool,
    /// At which questions both floors are asked ([`verdicts`]), what they said and where they
    /// differ without a known reason.
    other: ChaCha8Rng,
    said: pair::Count,
    differ: Vec<String>,
}

/// VERDICTS=N: at one question of N both floors are asked, each on its own engine.
fn verdicts() -> Option<u32> {
    static N: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("VERDICTS").ok().map(|n| n.parse().expect("a number")))
}

/// What [`verdicts`] came to in all games.
static SAID: Mutex<(pair::Count, Vec<String>)> = Mutex::new((pair::Count::new(), Vec::new()));

/// FILE: positions to start from, one a line, in place of random boards.
fn lines() -> &'static [String] {
    static L: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    L.get_or_init(|| std::env::var("FILE").map_or(Vec::new(), |f| std::fs::read_to_string(f).expect("FILE").lines().map(String::from).collect()))
}

impl Drop for Game {
    fn drop(&mut self) {
        let mut all = SAID.lock().unwrap();
        std::mem::take(&mut self.said).into_iter().for_each(|(k, n)| *all.0.entry(k).or_default() += n);
        all.1.append(&mut self.differ);
    }
}

impl Game {
    fn new(cards: &Cards, seed: u64) -> Result<Game, Stop> {
        let mut r = ChaCha8Rng::seed_from_u64(seed ^ 0xA7);
        let p = if !lines().is_empty() {
            let l = lines().get(seed as usize).expect("a line of FILE");
            serde_json::from_str(l).map_err(|e| Stop::Wrong(vec![e.to_string()]))?
        } else {
            let mut p = board(cards, seed);
            for side in &mut p.sides {
                side.battlefield.extend(["Plains", "Island", "Swamp", "Mountain", "Forest"].iter().flat_map(|n| [n, n, n]).map(|n| Card::Name(n.to_string())));
                side.library = (0..15).map(|_| cards.all.choose(&mut r).expect("cards").clone()).collect();
                side.hand = (0..5).map(|_| cards.all.choose(&mut r).expect("cards").clone()).collect();
                side.life = Some(r.random_range(5..60));
            }
            p.theirs = r.random_bool(0.5);
            p
        };
        let mut b = Both::new(p).map_err(|e| Stop::Wrong(vec![e]))?;
        settle_there(&mut b.there).map_err(other)?;
        walk::settle(&mut b.here.engine).map_err(other)?;
        Ok(Game { b, r, log: Vec::new(), tell: std::env::var("GAME").is_ok(), seen: None, owed: Vec::new(), vague: false, other: ChaCha8Rng::seed_from_u64(seed ^ 0xF100), said: pair::Count::new(), differ: Vec::new() })
    }

    /// One of phase's acts with our numbers.
    fn here(&self, a: &Act) -> Act {
        let s = self.seen.as_ref().expect("a view");
        walk::renumbered(std::slice::from_ref(a), &s.theirs, &s.ours).remove(0)
    }

    fn id_here(&self, id: Id) -> Id {
        self.here(&Act::Cast(id)).primary().expect("a card")
    }

    fn object(&self, theirs: Id) -> Result<ObjId, Stop> {
        let id = self.id_here(theirs);
        self.b.here.object(eng::shown(&self.b.here.engine), id).ok_or_else(|| other("a card without an object here"))
    }

    fn id_there(&self, o: ObjId) -> Option<Id> {
        let id = self.b.here.id(eng::shown(&self.b.here.engine), o)?;
        let s = self.seen.as_ref().expect("a view");
        // Both ways by place.
        walk::renumbered(&[Act::Cast(id)], &s.ours, &s.theirs).remove(0).primary()
    }

    /// The engine's options that are this act (phase's numbers).
    fn fits(&self, a: &Act) -> Vec<u32> {
        let Ok(d) = walk::open(&self.b.here.engine) else { return Vec::new() };
        let s = eng::shown(&self.b.here.engine);
        let id = |o: &ObjId| self.id_there(*o);
        let is = |c: &Choice| match (a, c) {
            (Act::Pass, Choice::Pass) => true,
            (Act::PlayLand(x), Choice::PlayLand(o))
            | (Act::Cast(x), Choice::Cast(o) | Choice::CastPermitted(o) | Choice::CastFree(o) | Choice::CastAlt(o) | Choice::CastOverload(o) | Choice::CastEvoke(o)) => id(o) == Some(*x),
            (Act::Activate { source, index }, Choice::Activate { source: o, ability, .. }) => {
                id(o) == Some(*source) && s.characteristics(*o).is_some_and(|c| ability_index(&c.abilities.iter().copied().collect::<Vec<_>>(), *ability) == *index) && !cards().ability(*ability).mana
            }
            (Act::Target(None), Choice::Target(t)) => t.is_none(),
            (Act::Target(None), Choice::Done) => true,
            (Act::Target(Some(Tgt::Player(p))), Choice::Target(Target::Player(q))) => *p == q.0,
            (Act::Target(Some(Tgt::Card(x))), Choice::Target(Target::Object(o))) => id(o) == Some(*x),
            (Act::Select(l), Choice::Decline | Choice::Done) => l.is_empty(),
            (Act::Select(l), Choice::Discard { card: o, .. } | Choice::Bottom(o) | Choice::Sacrifice(o) | Choice::CopyOf { obj: o, .. } | Choice::Target(Target::Object(o))) => l.len() == 1 && id(o) == Some(l[0]),
            (Act::Select(l), Choice::Target(t)) => l.is_empty() && t.is_none(),
            (Act::Select(keep), Choice::SurveilGraveyard(leave) | Choice::ScryBottom(leave)) => {
                let (DecisionKind::Surveil { count } | DecisionKind::Scry { count }) = d.kind else { return false };
                let mut stay: Vec<_> = s.players[d.player.index()].library.iter().rev().take(count as usize).filter(|o| !leave.contains(o)).map(id).collect();
                let mut keep: Vec<_> = keep.iter().map(|x| Some(*x)).collect();
                stay.sort();
                keep.sort();
                stay == keep
            }
            (Act::Replacement(k), Choice::Replacement { index, .. }) => *k as usize == *index,
            (Act::Named(n), Choice::Color(c)) => format!("{c:?}") == n.0,
            (Act::Named(n), Choice::Subtype(t)) => s.pool.subtype_name(*t) == n.0,
            (Act::Branch(k), Choice::Mode(m)) | (Act::UnlessBranch(Some(k)), Choice::Mode(m)) => *k as usize == *m,
            (Act::UnlessBranch(None), Choice::Decline) => true,
            (Act::Modes(l), Choice::Mode(m)) => l.len() == 1 && l[0] as usize == *m,
            (Act::OptionalCost(k), Choice::Mode(m)) => *k as usize == *m,
            (Act::OptionalCost(k), Choice::Accept) => *k == 0,
            (Act::OptionalCost(k), Choice::Decline) => *k == 1,
            (Act::Optional(y) | Act::PayUnless(y) | Act::TopOrBottom(y), Choice::Accept) => *y,
            (Act::Optional(y) | Act::PayUnless(y) | Act::TopOrBottom(y), Choice::Decline) => !*y,
            (Act::Legend(x), Choice::KeepLegend { obj, .. }) => id(obj) == Some(*x),
            (Act::X(n), Choice::X(m)) => n == m,
            (Act::ManaColor(k), Choice::Color(c)) => format!("{c:?}") == ["White", "Blue", "Black", "Red", "Green"][usize::from(*k)],
            _ => false,
        };
        (0..d.options.len()).filter(|&k| is(&d.options[k])).map(|k| k as u32).collect()
    }

    /// The act on our engine.
    fn act_here(&mut self, a: &Act) -> Result<(), Stop> {
        let several = match a {
            Act::Select(l) if l.len() > 1 && !matches!(walk::open(&self.b.here.engine).map_err(other)?.kind, DecisionKind::Surveil { .. } | DecisionKind::Scry { .. }) => l.iter().map(|x| Act::Select(vec![*x])).collect(),
            Act::Modes(l) if l.len() > 1 => l.iter().map(|m| Act::Modes(vec![*m])).collect(),
            _ => vec![a.clone()],
        };
        let asked = eng::resolving(&self.b.here.engine);
        let kind = walk::kind(walk::open(&self.b.here.engine).map_err(other)?);
        for a in several {
            walk::settle(&mut self.b.here.engine).map_err(other)?;
            let fits = self.fits(&a);
            let d = walk::open(&self.b.here.engine).map_err(other)?;
            let Some(&k) = fits.choose(&mut self.r) else {
                return Err(other(format!("no such option here: {} at {}", word(&a), walk::kind(d))));
            };
            if let Choice::Activate { sacrifice, discard, .. } = &d.options[k as usize] {
                let paid: Vec<ObjId> = sacrifice.iter().chain(discard).copied().collect();
                self.owed = paid.into_iter().filter_map(|o| self.id_there(o)).collect();
            }
            self.b.here.engine.step(k).map_err(|e| other(e.to_string()))?;
        }
        // phase's answer is all that is taken; ours asks after each whether there are more.
        while let (Act::Select(_), Some(top)) = (a, asked) {
            let Ok(d) = walk::open(&self.b.here.engine) else { break };
            let done = d.options.iter().position(|c| matches!(c, Choice::Decline | Choice::Done));
            let (Some(k), true) = (done, eng::resolving(&self.b.here.engine) == Some(top) && walk::kind(d) == kind) else { break };
            self.b.here.engine.step(k as u32).map_err(|e| other(e.to_string()))?;
        }
        Ok(())
    }

    fn order(&mut self, order: &[u32]) -> Result<(), Stop> {
        let WaitingFor::OrderTriggers { triggers, .. } = &self.b.there.waiting_for else { return Err(other("no triggers to order")) };
        let of: Vec<(ObjectId, String)> = triggers.iter().map(|t| (t.source_id, t.description.clone())).collect();
        self.vague |= (1..of.len()).any(|k| of[..k].contains(&of[k]));
        if of.iter().any(|a| of.iter().any(|b| a.0 == b.0 && a.1 != b.1)) {
            return Err(other("two different triggers of one card to order"));
        }
        let mut want: Vec<Id> = order.iter().map(|k| of[*k as usize].0).map(|o| Id(o.0 as u32)).collect();
        while walk::open(&self.b.here.engine).is_ok_and(|d| d.kind == DecisionKind::OrderTriggers) && want.len() > 1 {
            let x = want.remove(0);
            let s = eng::shown(&self.b.here.engine);
            let d = walk::open(&self.b.here.engine).map_err(other)?;
            let source = |c: &Choice| if let Choice::Trigger(i) = c { s.pending_triggers.get(*i).and_then(|t| s.current_object(t.ability.source)).and_then(|o| self.id_there(o)) } else { None };
            let Some(k) = d.options.iter().position(|c| source(c) == Some(x)) else { return Err(other("another trigger to order here")) };
            self.b.here.engine.step(k as u32).map_err(|e| other(e.to_string()))?;
        }
        Ok(())
    }

    fn step_there(&mut self, a: GameAction) -> Result<(), Stop> {
        if self.tell {
            println!("     phase: {a:?} at {:.300}", format!("{:?}", self.b.there.waiting_for));
        }
        submit(&mut self.b.there, a).and_then(|_| settle_there(&mut self.b.there)).map_err(|e| other(format!("phase: {}", e.split([':', '{', '(']).next().unwrap_or(""))))
    }

    fn settle_here(&mut self) -> Result<(), Stop> {
        match walk::settle(&mut self.b.here.engine) {
            Err(e) if !e.contains("over") => Err(other(e)),
            _ => Ok(()),
        }
    }

    fn over(&self) -> bool {
        walk::open(&self.b.here.engine).is_err() || matches!(self.b.there.waiting_for, WaitingFor::GameOver { .. })
    }

    fn level(&self) -> bool {
        let stacks = matches!(self.b.asked(), Some(Waiting::Priority | Waiting::TriggerTargetSelection)) || eng::resolving(&self.b.here.engine).is_some();
        self.b.together() && (!stacks || self.b.stacked())
    }

    /// Brings the two to one question, if what lies between has one answer.
    fn meet(&mut self) -> Result<(), Stop> {
        for _ in 0..12 {
            if self.over() || self.level() {
                return Ok(());
            }
            let there = self.b.asked();
            let here = walk::kind(walk::open(&self.b.here.engine).map_err(other)?);
            let apart = || other(format!("{} on phase, {here} here", there.map_or("?".into(), |w| format!("{w:?}"))));
            if there == Some(Waiting::PayCost) && !self.owed.is_empty() {
                let WaitingFor::PayCost { .. } = self.b.there.waiting_for else { return Err(apart()) };
                let cards = self.owed.drain(..).map(|id| ObjectId(id.0.into())).collect();
                self.step_there(GameAction::SelectCards { cards })?;
            } else if matches!(there, Some(Waiting::AssignCombatDamage)) && here != "AssignCombatDamage" {
                let owner = phase_ai::auto_play::eligible_ai_decision(&self.b.there, &[PlayerId(0), PlayerId(1)].into()).ok_or_else(apart)?.0;
                let mut list = AiDecisionContract::issue(&self.b.there, owner).candidates;
                if list.len() != 1 {
                    return Err(apart());
                }
                self.step_there(list.remove(0).action)?;
            } else if there == Some(Waiting::Priority) && here == "PriorityAction" {
                // One of the two asks a player who has nothing to do in the other.
                let (was_there, was_here) = (self.b.there.clone(), self.b.here.clone());
                self.step_there(GameAction::PassPriority)?;
                if self.over() || self.level() {
                    return Ok(());
                }
                self.b.there = was_there;
                let pass = walk::open(&self.b.here.engine).map_err(other)?.options.iter().position(|c| *c == Choice::Pass).ok_or_else(apart)?;
                self.b.here.engine.step(pass as u32).map_err(|e| other(e.to_string()))?;
                self.settle_here()?;
                if self.over() || self.level() {
                    return Ok(());
                }
                self.b.here = was_here;
                return Err(apart());
            } else {
                return Err(apart());
            }
        }
        Err(other("no meeting"))
    }

    /// The question at which both are: read, compared, answered.
    fn turn(&mut self, seed: u64, met: &mut Count) -> Result<(), Stop> {
        if self.b.shuffled() {
            *met.entry("(a library put in the same order)".into()).or_default() += 1;
        }
        if self.tell {
            let s = eng::shown(&self.b.here.engine);
            println!("  turn {} {:?} | {:?} | here {:?}", s.turn_number, s.step, self.b.asked(), walk::open(&self.b.here.engine).map(|d| (walk::kind(d), d.player.0, d.options.iter().take(12).map(|o| o.describe(s)).collect::<Vec<_>>())));
        }
        let s = self.b.see(None)?;
        if self.tell {
            let on = |k: u8| s.ours.creatures(k).map(|o| format!("{} {}/{}{}{}", o.name.text, o.power, o.toughness, if o.tapped { " T" } else { "" }, if o.damage > 0 { format!(" -{}", o.damage) } else { String::new() })).collect::<Vec<_>>().join(", ");
            println!("     {} | {}  life {} {} stack {:?}", on(0), on(1), s.ours.players[0].life, s.ours.players[1].life, s.ours.stack.iter().map(|e| e.name.map_or("gone", |n| n.text)).collect::<Vec<_>>());
            let g = eng::shown(&self.b.here.engine);
            println!("     next cards {:?}", g.players.iter().map(|p| p.library.iter().rev().take(4).map(|o| g.name_of(*o)).collect::<Vec<_>>()).collect::<Vec<_>>());
        }
        census(&s.ours, met);
        if self.b.hides(&s.ours, seed).map_err(|d| Stop::Wrong(vec![format!("another deal shows: {d}")]))? {
            *met.entry("(dealt again, with another hand)".into()).or_default() += 1;
        }
        if std::mem::take(&mut self.b.lands) > 0 {
            *met.entry("(other lands tapped)".into()).or_default() += 1;
        }
        let (w, me) = (s.ours.ask.waiting, s.ours.me);
        self.seen = Some(s);
        let theirs = self.seen.as_ref().expect("just seen").theirs.clone();
        self.owed.clear();
        if verdicts().is_some_and(|n| self.other.random_ratio(1, n)) {
            self.verdicts(seed);
        }

        if let Some(d) = &theirs.declare {
            return self.declare(&theirs, d.blocking);
        }
        let asked = from_phase::asked(&self.b.there, PlayerId(me), &self.b.p.names(me)).map_err(other)?;
        let list: Vec<(Act, GameAction)> = asked.candidates.iter().filter_map(|c| Some((from_phase::act(&self.b.there, &c.action).ok()?, c.action.clone()))).filter(|x| x.0 != Act::Cancel).collect();
        let good: Vec<&(Act, GameAction)> = if w == Waiting::Priority {
            let can: Vec<_> = list.iter().filter(|x| !self.fits(&x.0).is_empty()).collect();
            list.iter().filter(|x| !can.iter().any(|y| y.0 == x.0)).for_each(|x| *met.entry(format!("(only on phase: {})", word(&x.0))).or_default() += 1);
            // What the engines are known to do differently: not chosen, and counted.
            let (can, off): (Vec<_>, Vec<_>) = can.into_iter().partition(|x| apart(&x.0, &theirs).is_none());
            off.iter().filter_map(|x| apart(&x.0, &theirs)).for_each(|why| *met.entry(format!("(not played: {why})")).or_default() += 1);
            let main = theirs.stack.is_empty() && theirs.step.is_main() && theirs.active == me;
            if self.r.random_bool(if main { 0.15 } else { 0.55 }) { can.into_iter().filter(|x| x.0 == Act::Pass).collect() } else { can }
        } else {
            list.iter().collect()
        };
        let Some((a, action)) = good.choose(&mut self.r).map(|x| (*x).clone()) else { return Err(other(format!("no answer at {w:?}"))) };
        let name = |id: Id| theirs.obj(id).map_or("?", |o| o.name.text);
        self.log.push(format!("{me}:{} {}", word(&a), a.named().iter().map(|i| name(*i)).collect::<Vec<_>>().join("+")));
        if self.tell {
            println!("-> {}", self.log.last().expect("one"));
        }
        match &a {
            Act::OrderTriggers(o) => self.order(o)?,
            Act::Damage { to, trample, .. } => {
                let mut split = to.iter().filter(|x| x.1 > 0).map(|(id, n)| Ok((Target::Object(self.object(*id)?), *n))).collect::<Result<Vec<_>, Stop>>()?;
                if *trample > 0 {
                    split.push((Target::Player(antikythera_core::ids::PlayerId(1 - me)), *trample));
                }
                eng::assign_damage(&mut self.b.here.engine, &split).map_err(|e| other(format!("a split refused here: {e:?}").split(['{', '(']).next().expect("a first").to_string()))?;
            }
            a => self.act_here(a)?,
        }
        self.step_there(action)?;
        self.settle_here()
    }

    /// Both floors' verdicts at this question, on copies.
    fn verdicts(&mut self, seed: u64) {
        let mut b = pair::Pair { p: self.b.p.clone(), there: self.b.there.clone(), here: self.b.here.clone() };
        match b.question() {
            Ok(Some(q)) => pair::whole(&b, &q, &format!("game {seed}"), &self.log.join("; "), &mut self.said, &mut self.differ),
            Ok(None) => {}
            Err(e) => *self.said.entry(format!("no two verdicts: {}", e.split(':').take(2).collect::<Vec<_>>().join(":"))).or_default() += 1,
        }
    }

    fn declare(&mut self, theirs: &View, blocking: bool) -> Result<(), Stop> {
        let d = theirs.declare.as_ref().expect("a declaration");
        let often = *[0.3, 0.8].choose(&mut self.r).expect("two");
        let mut list: Vec<(Id, Option<Id>)> = Vec::new();
        for (id, to) in &d.asks {
            if self.r.random_bool(often) {
                list.push((*id, *to.choose(&mut self.r).expect("someone")));
            }
        }
        let all: Vec<_> = d.asks.iter().map(|(id, to)| (*id, to[0])).collect();
        for list in [list, all, Vec::new()] {
            let name = |id: Id| theirs.obj(id).map_or("?", |o| o.name.text);
            let words = list.iter().map(|(a, t)| format!("{} at {}", name(*a), t.map_or("player", name))).collect::<Vec<_>>().join(", ");
            let pairs = list.iter().map(|(a, t)| Ok((self.object(*a)?, t.map(|t| self.object(t)).transpose()?))).collect::<Result<Vec<_>, Stop>>()?;
            let o = |id: Id| ObjectId(id.0.into());
            let e = &mut self.b.here.engine;
            let action = if blocking {
                let blocks: Vec<_> = pairs.iter().map(|(b, a)| (*b, a.expect("an attacker"))).collect();
                if eng::check_blockers(e, &blocks).is_err() || eng::block_tax(eng::shown(e), &blocks) > 0 {
                    continue;
                }
                eng::declare_blockers(e, &blocks).map_err(|e| other(e.to_string()))?;
                GameAction::DeclareBlockers { assignments: list.iter().map(|(b, a)| (o(*b), o(a.expect("an attacker")))).collect() }
            } else {
                let you = Target::Player(antikythera_core::ids::PlayerId(1 - theirs.me));
                let attacks: Vec<_> = pairs.iter().map(|(a, t)| (*a, t.map_or(you, Target::Object))).collect();
                if eng::check_attackers(e, &attacks).is_err() || eng::attack_tax(eng::shown(e), &attacks) > 0 {
                    continue;
                }
                eng::declare_attackers(e, &attacks).map_err(|e| other(e.to_string()))?;
                let at = |t: Option<Id>| match t {
                    None => AttackTarget::Player(PlayerId(1 - theirs.me)),
                    Some(t) if theirs.obj(t).is_some_and(|o| o.is(Types::PLANESWALKER)) => AttackTarget::Planeswalker(o(t)),
                    Some(t) => AttackTarget::Battle(o(t)),
                };
                GameAction::DeclareAttackers { attacks: list.iter().map(|(a, t)| (o(*a), at(*t))).collect(), bands: vec![] }
            };
            self.log.push(format!("{}:{} [{words}]", theirs.me, if blocking { "block" } else { "attack" }));
            if self.tell {
                println!("-> {}", self.log.last().expect("one"));
            }
            self.step_there(action)?;
            return self.settle_here();
        }
        Err(other("no declaration both take"))
    }
}

/// The kind of an act: its first word.
/// Why a card or ability isn't used here: the engines' rules part, not what was read.
fn apart(a: &Act, v: &View) -> Option<&'static str> {
    let o = v.obj(a.primary()?)?;
    let index = if let Act::Activate { index, .. } = a { Some(*index) } else { None };
    match (o.name.text, index) {
        ("Heartfire Immolator", Some(_)) if o.power != 2 => Some("Heartfire Immolator deals 2 on phase, whatever its power was as it was sacrificed"),
        ("Chandra, Flameshaper", Some(2)) => Some("Chandra, Flameshaper deals her 8 damage to each target on phase"),
        ("Liliana, Dreadhorde General", Some(1)) => Some("sacrifices of several players: ENGINE_SWITCH.md"),
        ("Quilled Greatwurm", None) if o.zone == Zone::Graveyard => Some("Quilled Greatwurm from the graveyard: each engine picks the counters to remove by itself"),
        _ => None,
    }
}

fn word(a: &Act) -> String {
    format!("{a:?}").split(['(', ' ', '{']).next().expect("a word").to_string()
}

/// What the views had in them.
fn census(v: &View, met: &mut Count) {
    let mut add = |k: &str| *met.entry(k.to_string()).or_default() += 1;
    add(&format!("ask {:?}", v.ask.waiting));
    add(&format!("step {:?} {}", v.step, if v.my_turn() { "mine" } else { "theirs" }));
    let any = |f: &dyn Fn(&mtg_aky::view::Obj) -> bool| v.objs.iter().any(f);
    let on = |o: &mtg_aky::view::Obj| o.zone == Zone::Battlefield;
    for (name, has) in [
        ("a token", any(&|o| on(o) && o.token)),
        ("a token with a card's name", any(&|o| on(o) && o.token && o.name.vocab != 0)),
        ("a copy of a spell", any(&|o| o.zone == Zone::Stack && o.token)),
        ("stolen", any(&|o| on(o) && o.owner != o.controller)),
        ("a planeswalker", any(&|o| on(o) && o.loyalty > 0)),
        ("a planeswalker attacked", v.attackers().iter().any(|a| a.at.is_some())),
        ("an emblem", any(&|o| o.zone == Zone::Command)),
        ("may be played from exile", any(&|o| o.permitted)),
        ("usable elsewhere", any(&|o| o.usable_there)),
        ("face down", any(&|o| o.face_down)),
        ("pinned", any(&|o| o.pinned)),
        ("damage", any(&|o| o.damage > 0)),
        ("counters", any(&|o| on(o) && o.counters > 0 && o.loyalty == 0)),
        ("counters elsewhere", any(&|o| !on(o) && o.counters > 0)),
        ("attached", any(&|o| o.attachments > 0)),
        ("animated: a creature and land", any(&|o| on(o) && o.is_creature() && o.is_land())),
        ("combat", v.combat.is_some()),
        ("blocked without blockers", v.attackers().iter().any(|a| a.blocked && a.blockers.is_empty())),
        ("a blocker without attacker", v.combat.as_ref().is_some_and(|c| c.blockers.iter().any(|b| !c.attackers.iter().any(|a| a.blockers.contains(b))))),
        ("two on the stack", v.stack.len() > 1),
        ("an ability whose source is gone", v.stack.iter().any(|e| e.name.is_none())),
        ("an ability whose source is hidden", v.stack.iter().any(|e| e.source.is_none() && e.name.is_some())),
        ("before", v.ask.before.is_some()),
        ("X over 1 in a declare: needs", v.declare.as_ref().is_some_and(|d| !d.needs.is_empty())),
        ("a hand card of theirs shown", any(&|o| o.zone == Zone::Hand && o.owner != v.me)),
    ] {
        if has {
            add(&format!("has {name}"));
        }
    }
}

fn play(cards: &Cards, seed: u64, met: &mut Count) -> Result<(), Stop> {
    let mut g = Game::new(cards, seed)?;
    if g.tell {
        println!("{}", serde_json::to_string(&g.b.p).expect("JSON"));
    }
    for _ in 0..150 {
        g.meet()?;
        if g.over() {
            return Ok(());
        }
        let after = g.log.len();
        g.turn(seed, met).map_err(|e| match e {
            Stop::Wrong(_) if g.vague => other("triggers of one card put in another order, perhaps"),
            Stop::Wrong(mut d) => {
                d.insert(0, format!("after {}", g.log[after.saturating_sub(8)..after].join("; ")));
                Stop::Wrong(d)
            }
            e => e,
        })?;
    }
    Ok(())
}

#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn games_read_the_same() {
    let number = |n: &str| std::env::var(n).ok().map(|v| v.parse::<u64>().expect("a number"));
    let cards = format();
    let first = number("FROM").unwrap_or(0);
    let (from, to) = number("GAME").map_or((first, first + number("GAMES").unwrap_or(300)), |b| (b, b + 1));
    let next = AtomicU64::new(from);
    let now = Mutex::new(Vec::new());
    let (stops, wrong, met) = (Mutex::new(Count::new()), Mutex::new(Vec::new()), Mutex::new(Count::new()));
    let work = || loop {
        let seed = next.fetch_add(1, Ordering::Relaxed);
        if seed >= to {
            return;
        }
        let mut here = Count::new();
        // Which games run now: a crash of an engine names none.
        now.lock().unwrap().push(seed);
        if std::env::var("TELL").is_ok() {
            eprintln!("at {:?}", now.lock().unwrap());
        }
        let key = match play(&cards, seed, &mut here) {
            Ok(()) => "the end, or 150 questions".to_string(),
            Err(Stop::Other(e)) => e,
            Err(Stop::Wrong(d)) => {
                wrong.lock().unwrap().push(format!("game {seed} (phase | here):\n  {}", d.join("\n  ")));
                "DIFFERENT".to_string()
            }
        };
        now.lock().unwrap().retain(|x| *x != seed);
        *stops.lock().unwrap().entry(key).or_default() += 1;
        here.into_iter().for_each(|(k, n)| *met.lock().unwrap().entry(k).or_default() += n);
    };
    std::thread::scope(|s| {
        for _ in 0..walk::threads() {
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, work).expect("a thread");
        }
    });
    let (stops, wrong, met) = (stops.into_inner().unwrap(), wrong.into_inner().unwrap(), met.into_inner().unwrap());
    stops.iter().for_each(|(k, n)| println!("{n:6}  {k}"));
    println!("{} views compared, with", met.iter().filter(|(k, _)| k.starts_with("ask ")).map(|(_, n)| n).sum::<u32>());
    met.iter().for_each(|(k, n)| println!("{n:8}  {k}"));
    let said = SAID.lock().unwrap();
    println!("{}", said.1.join("\n"));
    said.0.iter().for_each(|(k, n)| println!("{n:8}  {k}"));
    assert!(said.1.is_empty() && !said.0.keys().any(|k| k.starts_with("TROUBLE")), "{} verdicts differ", said.1.len());
    assert!(wrong.is_empty(), "{} of {} games differ\n{}", wrong.len(), to - from, wrong.join("\n"));
}

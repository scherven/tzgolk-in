//! One position in both engines at once, for `floor.rs`: the same answers go to both, and at
//! every question the look-aheads of both floors are compared option by option. Ours goes
//! through the layer here (`walk` doesn't), and looks ahead from the game as it is: with the
//! hidden cards the same in both, all numbers have to be the same.

use std::collections::BTreeMap;

use engine::game::combat::AttackTarget;
use engine::types::actions::GameAction;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use mtg_ai::floor::{self as phase, Effect, Outcome};
use mtg_aky::act::Act;
use mtg_aky::floor::{lookahead, Trouble};
use mtg_aky::layer::{Layer, Move, Status};
use mtg_aky::support::Position;
use mtg_aky::view::{Id, Types, View, Zone};
use mtg_aky::{eng, from_aky, from_phase, words};
use rand::seq::IndexedRandom as _;
use rand::Rng as _;
use rand_chacha::ChaCha8Rng;

pub type Count = BTreeMap<String, u64>;

pub struct Pair {
    pub p: Position,
    pub there: GameState,
    pub here: Layer,
}

/// An option both have.
pub struct Both {
    pub act: Act,
    pub mv: Move,
    pub action: GameAction,
    /// As phase's view has it.
    pub words: String,
}

pub struct Question {
    pub me: u8,
    pub theirs: View,
    pub ours: View,
    pub options: Vec<Both>,
    /// Options only one of them has: "phase: ..", "here: ..".
    pub single: Vec<String>,
}

/// What both floors see of one option.
pub struct Seen {
    pub there: Option<Outcome>,
    pub here: Option<Outcome>,
    pub trouble: Trouble,
}

impl Seen {
    /// The fields that differ; empty if none.
    pub fn differs(&self) -> Vec<&'static str> {
        let (a, b) = match (&self.there, &self.here) {
            (None, None) => return Vec::new(),
            (Some(a), Some(b)) => (a, b),
            (Some(_), None) => return vec!["only on phase"],
            (None, Some(_)) => return vec!["only here"],
        };
        let near = |x: f32, y: f32| (x - y).abs() < 0.01;
        [
            ("wins", a.wins == b.wins), ("nothing", a.nothing == b.nothing), ("effect", a.effect == b.effect), ("best", near(a.best, b.best)), ("board", near(a.board, b.board)),
            ("gains", a.gains == b.gains), ("paid", a.paid == b.paid), ("complete", a.complete == b.complete),
        ].into_iter().filter(|x| !x.1).map(|x| x.0).collect()
    }
}

/// Cards that do something else on phase, against the rules or by the way they are asked, and
/// whether they can come up as an answer to anything.
const APART: [(&str, &str, bool); 7] = [
    ("Vivien Reid", "phase destroys only what flies (rules-gaps.md 2.1)", false),
    ("Broken Wings", "phase destroys only what flies (rules-gaps.md 2.1)", true),
    ("Make Your Move", "phase destroys only what has power 4 (rules-gaps.md 2.1)", true),
    ("Chandra, Flameshaper", "phase deals her 8 damage to each target", false),
    ("Heartfire Immolator", "phase forgets its prowess once it is sacrificed (CR 608.2h)", true),
    ("Etali, Primal Storm", "one free cast at a time here", false),
    ("Time Stop", "phase stops in the cleanup step, here the next turn begins", true),
];

/// Why the two differ, where that is known. What can be proved is: by asking again with the
/// reason taken away. A card with a fault of its own counts only where it is acted with (`said`:
/// the option and what led to the question) or can answer.
pub fn explained(b: &Pair, q: &Question, o: &Both, seen: &Seen, said: &str) -> Option<String> {
    if let (GameAction::OrderTriggers { .. }, 2) = (&o.action, q.options.len()) {
        // Neither says which trigger is its first: then the two options are just swapped.
        let other = q.options.iter().find(|x| x.words != o.words)?;
        let swapped = Seen { there: b.look(q, other).there, here: seen.here, trouble: Trouble::default() };
        if swapped.differs().is_empty() {
            return Some("the triggers are numbered the other way round".into());
        }
    }
    if let (Some(there), Act::Target(None) | Act::Select(_)) = (seen.there, &o.act) {
        // phase asks once for all of them, the engine goes on asking: with nothing more taken it
        // has to be the same.
        let mut l = b.here.clone();
        let w = l.waiting();
        l.take(&o.mv).ok()?;
        while matches!(l.settle(100_000), Status::Ask(me) if me == q.me) && l.waiting() == w {
            let Some(end) = l.options().iter().find(|x| matches!(&x.act, Act::Target(None)) || matches!(&x.act, Act::Select(c) if c.is_empty())).map(|x| x.mv.clone()) else { break };
            let last = lookahead::explore(&l, q.me, &end, None, &mut Trouble::default());
            let rest = Seen { there: Some(there), here: last, trouble: Trouble::default() }.differs();
            // What came of the cards already picked isn't new any more at the next question.
            if rest.is_empty() || (matches!(o.act, Act::Select(_)) && !rest.iter().any(|f| ["wins", "board", "complete", "only on phase"].contains(f))) {
                return Some("one of several, and here more may follow".into());
            }
            l.take(&end).ok()?;
        }
    }
    if let (Some(there), Some(here)) = (seen.there, seen.here) {
        if there.effect == Effect::Hidden && here.effect == Effect::None {
            // What the last resolution left behind is cleared by the next one, and phase's
            // comparison of whole states takes that for something the option did.
            let mut clean = Pair { p: b.p.clone(), there: b.there.clone(), here: b.here.clone() };
            let s = &mut clean.there;
            s.player_actions_this_way.clear();
            (s.last_effect_count, s.last_effect_amount, s.last_effect_excess_amount) = Default::default();
            s.resolving_modal_instruction = None;
            if clean.look(q, o).differs().is_empty() {
                return Some("phase: what it remembers of the last resolution counts as changed".into());
            }
        }
        if seen.differs() == ["paid"] {
            return Some("two ways equally good, and only one of them costs a card".into());
        }
    }
    let objs = &q.theirs.objs;
    APART.iter().find_map(|(n, why, answers)| {
        let at = |z: &[Zone]| objs.iter().any(|x| x.name.text == *n && z.contains(&x.zone));
        if said.contains(n) || at(&[Zone::Stack]) {
            Some(format!("{n}: {why}"))
        } else if *answers && at(&[Zone::Hand, Zone::Battlefield]) {
            Some(format!("{n} may be the answer: {why}"))
        } else {
            None
        }
    })
}

/// A card where everybody sees it: name, place, controller, tapped, size and damage, counters.
type Row = (&'static str, Zone, u8, bool, (i32, i32, i32), u32);

fn table(v: &View) -> Vec<Row> {
    let mut l: Vec<Row> = v.objs.iter().filter(|o| o.zone != Zone::Library).map(|o| {
        let on = o.zone == Zone::Battlefield;
        (o.name.text, o.zone, o.controller, on && o.tapped, if on && o.types.has(Types::CREATURE) { (o.power, o.toughness, o.damage as i32) } else { (0, 0, 0) }, o.counters)
    }).collect();
    l.sort_unstable();
    l
}

/// The answer the engines part at, or a fault.
pub type Stop = String;

impl Pair {
    /// Both at the position's question.
    pub fn new(p: Position) -> Result<Pair, Stop> {
        let (there, start) = p.to_phase()?;
        let here = p.to_aky(Some(&start))?;
        Ok(Pair { p, there, here })
    }

    fn over(&self) -> bool {
        matches!(self.there.waiting_for, WaitingFor::GameOver { .. })
    }

    /// The question both are at. None: the game is over in both.
    pub fn question(&mut self) -> Result<Option<Question>, Stop> {
        let status = self.here.settle(100_000);
        if !self.over() {
            Position::phase_settle(&mut self.there)?;
        }
        let me = match (status, self.over()) {
            (Status::Over(_), true) => return Ok(None),
            (Status::Ask(me), false) => me,
            (s, over) => return Err(format!("one is over: {s:?}, phase {over}")),
        };
        let asked = from_phase::asked(&self.there, PlayerId(me), &self.p.names(me)).map_err(|e| format!("phase: {}", e.split(':').next().unwrap_or("")))?;
        let theirs = from_phase::view(&asked).map_err(|e| format!("phase: {}", e.split(':').next().unwrap_or("")))?;
        let ours = from_aky::view(&self.here, &self.p.deck(me));
        if theirs.ask.waiting != ours.ask.waiting {
            return Err(format!("{} on phase, {} here", theirs.ask.waiting.name(), ours.ask.waiting.name()));
        }
        self.same_table(&theirs, &ours)?;
        let mut left: Vec<(Act, Move)> = self.here.options().iter().map(|o| (o.act.clone(), o.mv.clone())).collect();
        let (mut options, mut single) = (Vec::new(), Vec::new());
        // Tokens and copies have other numbers: then the words, if they are clear.
        for c in &asked.candidates {
            let Ok(act) = from_phase::act(&self.there, &c.action) else { continue };
            if act == Act::Cancel {
                continue;
            }
            let said = words::describe(&theirs, &act);
            let alike = |l: &[(Act, Move)]| l.iter().filter(|x| words::describe(&ours, &x.0) == said).count();
            let k = left.iter().position(|x| x.0 == act).or_else(|| if alike(&left) == 1 { left.iter().position(|x| words::describe(&ours, &x.0) == said) } else { None });
            match k {
                Some(k) => {
                    let (act, mv) = left.remove(k);
                    options.push(Both { act, mv, action: c.action.clone(), words: said });
                }
                None => single.push(format!("phase: {said}")),
            }
        }
        single.extend(left.iter().map(|x| format!("here: {}", words::describe(&ours, &x.0))));
        Ok(Some(Question { me, theirs, ours, options, single }))
    }

    /// The two games are still the same: what is on the table, hands, life, the stack.
    fn same_table(&self, theirs: &View, ours: &View) -> Result<(), Stop> {
        let rest = |v: &View| (v.players.iter().map(|p| (p.life, p.hand, p.library)).collect::<Vec<_>>(), v.stack.len(), v.step, v.opp_hand.iter().map(|n| n.text).collect::<Vec<_>>());
        if rest(theirs) != rest(ours) {
            return Err("parted: life, hands or the stack".into());
        }
        let (a, b) = (table(theirs), table(ours));
        if a != b {
            let untapped = |l: &[Row]| { let mut l = l.to_vec(); l.iter_mut().for_each(|x| x.3 = false); l.sort_unstable(); l };
            return Err(if untapped(&a) == untapped(&b) { "parted: others tapped for mana" } else { "parted: the table" }.into());
        }
        Ok(())
    }

    /// The same order in both libraries after each shuffled by itself.
    pub fn shuffled(&mut self) {
        let s = eng::shown(&self.here.engine);
        for (k, p) in s.players.iter().enumerate() {
            let ours: Vec<ObjectId> = p.library.iter().rev().filter_map(|&o| self.here.id(s, o)).map(|id| ObjectId(u64::from(id.0))).collect();
            let theirs: Vec<ObjectId> = self.there.players[k].library.iter().copied().collect();
            let sorted = |v: &[ObjectId]| { let mut v = v.to_vec(); v.sort(); v };
            if ours != theirs && sorted(&ours) == sorted(&theirs) {
                self.there.players[k].library = ours.into_iter().collect();
            }
        }
    }

    pub fn look(&self, q: &Question, o: &Both) -> Seen {
        let (skip, cast) = match o.action {
            GameAction::CastSpell { object_id, .. } => (object_id, true),
            GameAction::ActivateAbility { source_id, .. } => (source_id, false),
            _ => (ObjectId(u64::MAX), false),
        };
        let mut trouble = Trouble::default();
        Seen {
            there: phase::explore(&self.there, PlayerId(q.me), &o.action, skip, cast, lookahead::BUDGET as usize),
            here: lookahead::explore(&self.here, q.me, &o.mv, o.act.subject(), &mut trouble),
            trouble,
        }
    }

    /// How many cards could be cast after this land: phase's number and ours.
    pub fn lands(&self, q: &Question, o: &Both) -> (Option<usize>, Option<usize>) {
        (phase::castable_after(&self.there, PlayerId(q.me), &o.action), lookahead::castable_after(&self.here, q.me, &o.mv, &mut Trouble::default()))
    }

    /// The same answer to both.
    pub fn play(&mut self, o: &Both) -> Result<(), Stop> {
        engine::game::engine::apply_as_current(&mut self.there, o.action.clone()).map_err(|e| format!("phase refuses: {}", format!("{e:?}").split(['(', '{']).next().unwrap_or("")))?;
        self.here.take(&o.mv).map_err(|e| format!("refused here: {e}"))
    }

    /// Any attack or block of the one asked.
    pub fn declare(&mut self, q: &Question, r: &mut ChaCha8Rng) -> Result<(), Stop> {
        let d = q.ours.declare.as_ref().ok_or("no declaration")?;
        let mut list: Vec<(Id, Option<Id>)> = Vec::new();
        for (id, to) in &d.asks {
            if r.random_bool(0.6) {
                list.push((*id, *to.choose(r).expect("someone")));
            }
        }
        // What was really declared, in phase's words.
        let blocks: Vec<(Id, Id)> = if d.blocking { list.iter().filter_map(|(b, a)| Some((*b, (*a)?))).collect() } else { Vec::new() };
        let done = if d.blocking { self.here.declare(&[], &blocks) } else { self.here.declare(&list, &[]) }.map_err(|e| format!("a declaration refused here: {e}"))?;
        let there = |s: &antikythera_core::state::GameState, o| -> Result<ObjectId, Stop> {
            let ours = self.here.id(s, o).ok_or("a creature without number")?;
            // By its place: tokens have other numbers.
            let on = |v: &View| v.objs.iter().filter(|o| o.zone == Zone::Battlefield).map(|o| o.id).collect::<Vec<_>>();
            let (a, b) = (on(&q.theirs), on(&q.ours));
            let k = b.iter().position(|x| *x == ours).ok_or("a creature not seen")?;
            Ok(ObjectId(a[k].0.into()))
        };
        let s = eng::shown(&self.here.engine);
        let action = match &done {
            Move::Attack(l) => {
                let attacks = l.iter().map(|(a, t)| Ok((there(s, *a)?, match t {
                    antikythera_core::state::Target::Player(p) => AttackTarget::Player(PlayerId(p.0)),
                    antikythera_core::state::Target::Object(o) => AttackTarget::Planeswalker(there(s, *o)?),
                }))).collect::<Result<Vec<_>, Stop>>()?;
                GameAction::DeclareAttackers { attacks, bands: vec![] }
            }
            Move::Block(l) => GameAction::DeclareBlockers { assignments: l.iter().map(|(b, a)| Ok((there(s, *b)?, there(s, *a)?))).collect::<Result<Vec<_>, Stop>>()? },
            m => return Err(format!("declared {m:?}")),
        };
        engine::game::engine::apply_as_current(&mut self.there, action).map_err(|e| format!("phase refuses a declaration: {}", format!("{e:?}").split(['(', '{']).next().unwrap_or("")))?;
        Ok(())
    }
}

/// Where the tables differ once `o` is taken and the stack is empty, everyone passing. For
/// looking into a difference.
pub fn apart(b: &Pair, o: &Both) -> Vec<String> {
    let mut b = Pair { p: b.p.clone(), there: b.there.clone(), here: b.here.clone() };
    if let Err(e) = b.play(o) {
        return vec![e];
    }
    for _ in 0..20 {
        let q = match b.question() {
            Ok(Some(q)) => q,
            Ok(None) => return vec!["the game is over in both".into()],
            Err(e) => {
                let Status::Ask(me) = b.here.settle(100_000) else { return vec![e] };
                let ours = from_aky::view(&b.here, &b.p.deck(me));
                let theirs = from_phase::asked(&b.there, PlayerId(me), &b.p.names(me)).ok().and_then(|a| from_phase::view(&a).ok().map(|v| table(&v)));
                let (mut x, mut y) = (theirs.unwrap_or_default(), table(&ours));
                x.retain(|l| if let Some(k) = y.iter().position(|m| m == l) { y.remove(k); false } else { true });
                return std::iter::once(e).chain(x.iter().map(|l| format!("phase {l:?}"))).chain(y.iter().map(|l| format!("here  {l:?}"))).collect();
            }
        };
        let Some(pass) = q.options.iter().find(|o| o.act == Act::Pass).filter(|_| !q.ours.stack.is_empty()) else {
            return vec![format!("alike up to {}", q.ours.ask.waiting.name())];
        };
        if let Err(e) = b.play(pass) {
            return vec![e];
        }
    }
    Vec::new()
}

/// Where phase's state is another once `action` is taken and all is resolved, everyone passing:
/// the paths `differs` may have gone by. For looking into a difference.
pub fn changes(s: &GameState, action: &GameAction) -> Vec<String> {
    let shown = |s: &GameState| {
        let mut s = s.clone();
        s.public_state_dirty = engine::types::game_state::PublicStateDirty::all_dirty();
        engine::game::public_state::finalize_display_state(&mut s);
        serde_json::to_value(&s).expect("a state")
    };
    let mut end = s.clone();
    if let Err(e) = engine::game::engine::apply_as_current(&mut end, action.clone()) {
        return vec![format!("refused: {e:?}")];
    }
    for _ in 0..40 {
        if end.stack.is_empty() || !matches!(end.waiting_for, WaitingFor::Priority { .. }) || engine::game::engine::apply_as_current(&mut end, GameAction::PassPriority).is_err() {
            break;
        }
    }
    fn walk(a: &serde_json::Value, b: &serde_json::Value, at: &str, out: &mut Vec<String>) {
        use serde_json::Value::Object;
        match (a, b) {
            (Object(x), Object(y)) => {
                for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                    let none = serde_json::Value::Null;
                    walk(x.get(k).unwrap_or(&none), y.get(k).unwrap_or(&none), &format!("{at}.{k}"), out);
                }
            }
            _ if a != b => out.push(format!("{at}: {} -> {}", short(a), short(b))),
            _ => {}
        }
    }
    let mut out = vec![format!("at {}", mtg_room::game::short_debug(&end.waiting_for))];
    walk(&shown(s), &shown(&end), "", &mut out);
    out
}

fn short(v: &serde_json::Value) -> String {
    v.to_string().chars().take(90).collect()
}

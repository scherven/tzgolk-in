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
use mtg_aky::floor::against::both_floors;
use mtg_aky::floor::{doom, lookahead, rules, Trouble};
use mtg_aky::layer::{Layer, Move, Status};
use mtg_aky::support::Position;
use mtg_aky::view::{Id, Types, View, Zone};
use mtg_aky::{eng, from_aky, from_phase, words};
use mtg_aky::waiting::Waiting;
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
    /// How long each took.
    pub took: [std::time::Duration; 2],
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
        // Of two ways to win either will do.
        let near = |x: f32, y: f32| (x - y).abs() < 0.01 || a.wins && b.wins;
        [
            ("wins", a.wins == b.wins), ("nothing", a.nothing == b.nothing), ("effect", a.effect == b.effect), ("best", near(a.best, b.best)), ("board", near(a.board, b.board)),
            ("gains", a.gains == b.gains), ("paid", a.paid == b.paid), ("complete", a.complete == b.complete),
        ].into_iter().filter(|x| !x.1).map(|x| x.0).collect()
    }
}

/// Cards that do something else on phase, against the rules or by the way they are asked, and
/// whether they can come up as an answer to anything.
const APART: [(&str, &str, bool); 9] = [
    ("Vivien Reid", "phase destroys only what flies (rules-gaps.md 2.1)", false),
    ("Broken Wings", "phase destroys only what flies (rules-gaps.md 2.1)", true),
    ("Make Your Move", "phase destroys only what has power 4 (rules-gaps.md 2.1)", true),
    ("Chandra, Flameshaper", "phase deals her 8 damage to each target", false),
    ("Heartfire Immolator", "phase forgets its prowess once it is sacrificed (CR 608.2h)", true),
    ("Etali, Primal Storm", "one free cast at a time here", false),
    ("Squad Rallier", "what it looks at next was put on the bottom at random", false),
    ("Witness Protection", "phase leaves a land that has become a creature as it is (CR 613.7)", false),
    ("Time Stop", "phase stops in the cleanup step, here the next turn begins", true),
];

/// The budgets with which look-aheads cut short are done once more. MORE: another after them.
fn more() -> &'static [u32] {
    static MORE: std::sync::LazyLock<Vec<u32>> = std::sync::LazyLock::new(|| [1000].into_iter().chain(std::env::var("MORE").ok().map(|v| v.parse().expect("a number"))).collect());
    &MORE
}

/// Why the two differ, where that is known. What can be proved is: by asking again with the
/// reason taken away. A card with a fault of its own counts only where it is acted with (`said`:
/// the option and what led to the question) or can answer.
pub fn explained(b: &Pair, q: &Question, o: &Both, seen: &Seen, said: &str) -> Option<String> {
    // Where the budget runs out each sees another part (among answers without saying so): with
    // more of it they have to agree.
    let whole = [seen.there, seen.here].iter().all(|o| o.is_some_and(|o| o.complete));
    for budget in more() {
        let more = b.look_within(q, o, *budget);
        let read = [more.there, more.here].iter().all(|o| o.is_some_and(|o| o.complete));
        if read && more.differs().is_empty() {
            return Some(format!("alike with a budget of {budget}{}", if whole { ", though neither called itself incomplete" } else { "" }));
        }
        if read {
            break;
        }
    }
    if let (GameAction::OrderTriggers { .. }, 2) = (&o.action, q.options.len()) {
        // Neither says which trigger is its first: then the two options are just swapped.
        let other = q.options.iter().find(|x| x.words != o.words)?;
        let swapped = Seen { there: b.look(q, other).there, here: seen.here, trouble: Trouble::default(), took: Default::default() };
        if swapped.differs().is_empty() {
            return Some("the two triggers are numbered the other way round".into());
        }
    }
    if let (Some(there), Act::Target(None) | Act::FreeCast(None) | Act::Select(_)) = (seen.there, &o.act) {
        // phase asks once for all of them, the engine goes on asking: with nothing more taken it
        // has to be the same.
        let mut l = b.here.clone();
        let w = l.waiting();
        l.take(&o.mv).ok()?;
        while matches!(l.settle(100_000), Status::Ask(me) if me == q.me) && l.waiting() == w {
            let Some(end) = l.options().iter().find(|x| matches!(&x.act, Act::Target(None) | Act::FreeCast(None)) || matches!(&x.act, Act::Select(c) if c.is_empty())).map(|x| x.mv.clone()) else { break };
            let last = lookahead::explore(&l, q.me, &end, None, &mut Trouble::default());
            let rest = Seen { there: Some(there), here: last, trouble: Trouble::default(), took: Default::default() }.differs();
            // What came of the cards already picked isn't new any more at the next question.
            if rest.is_empty() || (matches!(o.act, Act::Select(_)) && !rest.iter().any(|f| ["wins", "board", "complete", "only on phase"].contains(f))) {
                return Some("one of several, and here more may follow".into());
            }
            l.take(&end).ok()?;
        }
    }
    if let (Some(there), Some(here)) = (seen.there, seen.here) {
        if q.ours.ask.waiting == Waiting::ChooseFromZoneChoice && seen.differs() == ["effect"] && (there.effect, here.effect) == (Effect::Hidden, Effect::Seen) {
            return Some("here the cards looked at are exiled once one is chosen, on phase before".into());
        }
        if let (Act::Cast(id), Effect::Seen, Effect::None) = (&o.act, there.effect, here.effect) {
            // Cast from the hand it would lie in the graveyard, which neither counts.
            if q.ours.obj(*id).is_some_and(|x| x.zone == Zone::Graveyard) {
                return Some("a card cast from the graveyard is exiled, which phase counts as something seen".into());
            }
        }
        if there.effect == Effect::Seen && here.effect == Effect::None {
            // Consuming Aberration in a graveyard counts the card that went there.
            let elsewhere = |c: &str| {
                let id = c.strip_prefix(".objects.").and_then(|c| c.split_once('.')).and_then(|(id, _)| id.parse().ok());
                let away = id.is_some_and(|id| !b.there.battlefield.contains(&ObjectId(id)));
                away && [".power:", ".toughness:", ".layer_base_power:", ".layer_base_toughness:"].iter().any(|n| c.contains(n))
            };
            let all = changes(b, q, o);
            if all.iter().all(|c| c.starts_with("at ") || elsewhere(c)) && all.iter().any(|c| elsewhere(c)) {
                return Some("phase: the size of a card that isn't on the battlefield counts as changed".into());
            }
        }
        if there.effect == Effect::Hidden && here.effect == Effect::None {
            // What the last resolution left behind is cleared by the next one, and phase's
            // comparison of whole states takes that for something the option did.
            let mut clean = Pair { p: b.p.clone(), there: b.there.clone(), here: b.here.clone() };
            let s = &mut clean.there;
            s.player_actions_this_way.clear();
            (s.last_effect_count, s.last_effect_amount, s.last_effect_excess_amount) = Default::default();
            s.resolving_modal_instruction = None;
            // phase counts what it notes on the card used: its mode, its leave to come at any time,
            // and the turn a card was discarded in.
            let split = q.ours.ask.waiting == Waiting::AssignCombatDamage;
            let noted = |c: &str| c.starts_with("at ") || split && c.starts_with(".combat:") || [".chosen_modes:", ".cast_timing_permission:", ".cost_x_paid:", ".departed_activated_abilities:", ".played_from_zone:", ".discarded_turn:", ".player_actions_this_way:", ".resolving_modal_instruction:", ".departed_stack_spells:", ".pending_trigger_order:", ".pending_trigger_construction_priority_recipient:", ".completed_hidden_search_audiences:"].iter().any(|n| c.contains(n));
            if changes(&clean, q, o).iter().all(|c| noted(c)) {
                return Some("phase: what it notes on a card counts as changed".into());
            }
            if changes(&clean, q, o).iter().all(|c| noted(c) || c.starts_with(".players.mana_pool")) {
                return Some("phase taps more lands than the cost needs, and the mana left counts".into());
            }
            if clean.look(q, o).differs().is_empty() {
                return Some("phase: what it remembers of the last resolution counts as changed".into());
            }
        }
        if q.ours.ask.waiting == Waiting::SurveilChoice && seen.differs() == ["gains"] {
            let mut l = b.here.clone();
            l.take(&o.mv).ok()?;
            if matches!(l.settle(100_000), Status::Ask(_)) && l.waiting() == Waiting::LibraryTopArrangement {
                return Some("here the order of the cards left on top is still to be chosen, and another order counts as something gained".into());
            }
        }
        if b.order_asked_here(o) {
            return Some("the order of triggers is asked here, not on phase: they are alike, or were put in order before".into());
        }
        let mut after = Pair { p: b.p.clone(), there: b.there.clone(), here: b.here.clone() };
        let paid = matches!(o.act, Act::Activate { .. } | Act::Cast { .. });
        if after.play(o).is_ok() && (after.tapped_lands(paid) || after.question().is_err_and(|e| e.contains("tapped for mana"))) {
            return Some("other lands are tapped for it, and what can be done with the rest differs".into());
        }
        if there.wins && here.wins && seen.differs() == ["effect"] {
            return Some("both win, by another line: with an answer of one's own a line tells no effect".into());
        }
        if seen.differs() == ["paid"] {
            return Some("two ways equally good, and only one of them costs a card".into());
        }
        if seen.differs().iter().all(|f| ["board", "paid"].contains(f)) {
            return Some("two ways equally good, and they leave different boards".into());
        }
    }
    let objs = &q.theirs.objs;
    let on = |n: &str| objs.iter().any(|x| x.name.text == n && x.zone == Zone::Battlefield);
    if let (true, Some(there)) = (on("Evolving Wilds"), seen.there) {
        // Each engine shuffles in its own way. Is what comes out a matter of the cards on top?
        let best = |k| lookahead::explore(&b.here.deal(q.me, k).ok()?, q.me, &o.mv, o.act.subject(), &mut Trouble::default()).map(|x| x.best);
        let all: Vec<f32> = (0..16).filter_map(best).collect();
        if all.iter().any(|x| *x < there.best) && all.iter().any(|x| *x >= there.best) || all.iter().any(|x| *x > there.best) && all.contains(&there.best) {
            return Some("a library is shuffled on the way (Evolving Wilds), and what lies on top then counts".into());
        }
    }
    if objs.iter().filter(|x| x.name.text == "Fishing Pole" && x.zone == Zone::Battlefield).count() > 1 && matches!(o.act, Act::Activate { .. }) {
        return Some("two Fishing Poles on one creature: here it is asked which of them is tapped".into());
    }
    if on("Embercleave") && (on("Akroma's Memorial") || said.contains("Akroma's Memorial")) {
        return Some("Embercleave falls off a creature with protection from red, on phase its bonus stays (known, reader-check)".into());
    }
    if (on("Cat Collector") || said.contains("Cat Collector")) && b.there.players[q.theirs.active as usize].life_gained_this_turn > 0 {
        return Some("Cat Collector: phase takes for the first life gained this turn what came after it (rules-gaps.md 2.3)".into());
    }
    APART.iter().find_map(|(n, why, answers)| {
        let at = |z: &[Zone]| objs.iter().any(|x| x.name.text == *n && z.contains(&x.zone));
        let waits = b.there.stack.iter().any(|e| b.there.objects.get(&e.source_id).is_some_and(|x| x.name.as_str() == *n));
        if said.contains(n) || at(&[Zone::Stack]) || waits {
            Some(format!("{n}: {why}"))
        } else if *answers && (at(&[Zone::Hand, Zone::Battlefield]) || q.theirs.opp_hand.iter().any(|x| x.text == *n)) {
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
            (s, over) => {
                let mut why = format!("one is over: {s:?}, phase {over}");
                if let (Status::Ask(me), Ok(_)) = (s, std::env::var("BOARD")) {
                    let v = from_aky::view(&self.here, &self.p.deck(me));
                    why += &format!(", here {:?} {}: {:?}", v.step, v.ask.waiting.name(), v.options.iter().map(|a| words::describe(&v, a)).collect::<Vec<_>>());
                }
                return Err(why);
            }
        };
        let short = |e: String| format!("phase: {}", if std::env::var("BOARD").is_ok() { &e } else { e.split(':').next().unwrap_or("") });
        let asked = from_phase::asked(&self.there, PlayerId(me), &self.p.names(me)).map_err(short)?;
        let theirs = from_phase::view(&asked).map_err(short)?;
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
        // Of two creatures of one name the position may have equipped another.
        let worn = |v: &View| { let mut l: Vec<_> = v.objs.iter().filter(|o| o.zone == Zone::Battlefield && !o.token && o.attachments > 0).map(|o| (o.id, o.attachments)).collect(); l.sort_unstable(); l };
        if table(theirs) == table(ours) && worn(theirs) != worn(ours) {
            return Err("parted: what an Aura or Equipment is on".into());
        }
        let (a, b) = (table(theirs), table(ours));
        if a != b {
            let untapped = |l: &[Row]| { let mut l = l.to_vec(); l.iter_mut().for_each(|x| x.3 = false); l.sort_unstable(); l };
            return Err(if untapped(&a) == untapped(&b) { "parted: others tapped for mana" } else { "parted: the table" }.into());
        }
        Ok(())
    }

    /// Whether other lands are tapped on phase than here, right after a play: that is how it
    /// was paid, before anyone else is asked.
    /// `paid`: it is, so more of them count too (phase leaves mana in the pool).
    fn tapped_lands(&self, paid: bool) -> bool {
        let s = eng::shown(&self.here.engine);
        let mut ours: Vec<u64> = s.battlefield.iter().filter(|&&id| s.objects[id].tapped).filter_map(|&id| self.here.id(s, id)).map(|id| u64::from(id.0)).collect();
        let mut theirs: Vec<u64> = self.there.battlefield.iter().filter(|id| self.there.objects.get(id).is_some_and(|o| o.tapped)).map(|id| id.0).collect();
        ours.sort_unstable();
        theirs.sort_unstable();
        (paid || ours.len() == theirs.len()) && ours != theirs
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
        self.look_within(q, o, lookahead::BUDGET)
    }

    pub fn look_within(&self, q: &Question, o: &Both, budget: u32) -> Seen {
        let (skip, cast) = match o.action {
            GameAction::CastSpell { object_id, .. } => (object_id, true),
            GameAction::ActivateAbility { source_id, .. } => (source_id, false),
            _ => (ObjectId(u64::MAX), false),
        };
        let mut trouble = Trouble::default();
        let begun = std::time::Instant::now();
        let there = phase::explore(&self.there, PlayerId(q.me), &o.action, skip, cast, budget as usize);
        let middle = std::time::Instant::now();
        let here = lookahead::explore_within(&self.here, q.me, &o.mv, o.act.subject(), (budget, lookahead::RESPONSES), &mut trouble);
        Seen { there, here, trouble, took: [middle - begun, middle.elapsed()] }
    }

    /// Bans and forced plays are facts: what does nothing here does nothing in worlds with
    /// other hidden cards, and a sure win wins in all of them, also with other libraries.
    /// What does nothing is tried without responses: what the opponent then does isn't the
    /// option's doing. A win is one only where the opponent can't answer. `Err`:
    /// the world that shows it to be no fact. Else the facts there are.
    pub fn facts(&self, q: &Question, o: &Both, here: &Outcome) -> Result<Vec<&'static str>, String> {
        let t = &mut Trouble::default();
        let nothing = here.nothing && here.effect == Effect::None;
        let alone = !rules::can_answer(&q.ours, 1 - q.me);
        let sure = here.wins && alone && lookahead::wins_surely(&self.here, q.me, &o.mv, o.act.subject(), t).is_some();
        for seed in 0..if nothing || sure { 8 } else { 0 } {
            let w = self.here.deal(q.me, seed)?;
            let Some(out) = lookahead::explore_within(&w, q.me, &o.mv, o.act.subject(), (1000, if sure { lookahead::RESPONSES } else { 0 }), t) else { return Err(format!("world {seed}: nothing resolved")) };
            if nothing && !(out.nothing && out.effect == Effect::None) || sure && !out.wins {
                return Err(format!("world {seed}: {out:?}"));
            }
        }
        if *t != Trouble::default() {
            return Err(format!("{t:?}"));
        }
        Ok([("does nothing", nothing), ("wins surely", sure), ("wins by luck", here.wins && alone && !sure), ("wins unless answered", here.wins && !alone)].into_iter().filter(|x| x.1).map(|x| x.0).collect())
    }

    /// phase asks for no order of triggers that are alike, or that it has put in order
    /// before (`decision_templates`): we do (ENGINE_SWITCH.md).
    pub fn order_asked_here(&self, o: &Both) -> bool {
        let mut a = Pair { p: self.p.clone(), there: self.there.clone(), here: self.here.clone() };
        a.play(o).is_ok() && a.question().is_err()
            && a.here.waiting() == Waiting::OrderTriggers && !matches!(a.there.waiting_for, WaitingFor::OrderTriggers { .. })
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
    after(b, o, true)
}

/// `deep`: the answers to the questions on the way that differ are followed too.
fn after(b: &Pair, o: &Both, deep: bool) -> Vec<String> {
    let mut b = Pair { p: b.p.clone(), there: b.there.clone(), here: b.here.clone() };
    if let Err(e) = b.play(o) {
        return vec![e];
    }
    let mut out = Vec::new();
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
                return out.into_iter().chain([e]).chain(x.iter().map(|l| format!("phase {l:?}"))).chain(y.iter().map(|l| format!("here  {l:?}"))).collect();
            }
        };
        for o in &q.options {
            let seen = b.look(&q, o);
            out.push(format!("then seat {} {}: {:?} {:?} {:?}", q.me, o.words, seen.differs(), seen.there.map(|o| o.best), seen.here.map(|o| o.best)));
            if deep && !seen.differs().is_empty() {
                out.extend(after(&b, o, false).into_iter().map(|l| format!("   {l}")));
            }
        }
        let Some(pass) = q.options.iter().find(|o| o.act == Act::Pass).filter(|_| !q.ours.stack.is_empty()) else {
            out.push(format!("alike up to {}", q.ours.ask.waiting.name()));
            return out;
        };
        if let Err(e) = b.play(pass) {
            return vec![e];
        }
    }
    out
}

/// What phase's `differs` goes by once `o` is taken and all is resolved, everyone passing and
/// taking the last answer. For looking into a difference: its lists are copied here.
pub fn changes(b: &Pair, q: &Question, o: &Both) -> Vec<String> {
    let shown = |s: &GameState| {
        let mut s = s.clone();
        s.public_state_dirty = engine::types::game_state::PublicStateDirty::all_dirty();
        engine::game::public_state::finalize_display_state(&mut s);
        serde_json::to_value(&s).expect("a state")
    };
    let mut end = b.there.clone();
    let mut next = Some(o.action.clone());
    for _ in 0..40 {
        let Some(a) = next else { break };
        if let Err(e) = engine::game::engine::apply_as_current(&mut end, a) {
            return vec![format!("refused: {e:?}")];
        }
        next = if matches!(end.waiting_for, WaitingFor::Priority { .. }) {
            (!end.stack.is_empty()).then_some(GameAction::PassPriority)
        } else {
            from_phase::asked(&end, PlayerId(q.me), &b.p.names(q.me)).ok().and_then(|a| a.candidates.iter().rev().map(|c| c.action.clone()).find(|a| !matches!(a, GameAction::CancelCast)))
        };
    }
    let skip = match o.action {
        GameAction::CastSpell { object_id: id, .. } | GameAction::ActivateAbility { source_id: id, .. } => id.0.to_string(),
        _ => String::new(),
    };
    let mut out = vec![format!("at {}", mtg_room::game::short_debug(&end.waiting_for))];
    walk(&shown(&b.there), &shown(&end), 0, "", &skip, &mut out);
    out
}

fn walk(a: &serde_json::Value, b: &serde_json::Value, at: u8, path: &str, skip: &str, out: &mut Vec<String>) {
    use serde_json::Value;
    const COUNTS: [&str; 12] =
        ["this_turn", "this_game", "last_", "next_", "lki_", "journal", "stamps", "marks", "tally", "revision", "this_step", "last_turn"];
    // Effects whose names look like counts.
    const EFFECTS: [&str; 4] = ["combat_phase_skip_next_turn", "pending_next_spell_modifiers", "next_game_chooser", "extra_loyalty_activations_this_turn"];
    const STATE: [&str; 21] = [
        "waiting_for", "stack", "exile", "battlefield", "pending_cast", "has_pending_cast", "allows_cancel_cast", "activation_reversal", "announced_source_x",
        "rng", "rng_seed", "tracked_object_sets", "chain_tracked_set_id", "tracked_set_publication_generation", "settled_discards_this_way", "priority_player",
        "priority_passes", "priority_pass_count", "log", "product_knowledge",
        // Prevention: `shields`, which asks for an attack to prevent.
        "pending_damage_replacements",
    ];
    const PLAYER: [&str; 5] = ["hand", "library", "graveyard", "opponent_spells_cast_since_own_last_turn", "life"];
    // Tapping, moving and counters are the fingerprint's and `better_than`'s.
    const OBJECT: [&str; 14] = [
        "tapped", "zone", "incarnation", "mana_ability_index", "has_mana_ability", "cast_controller", "cast_from_zone", "cast_spell_keywords", "colors_spent_to_cast",
        "exiled_by", "trigger_base_set_instance", "trigger_definitions", "timestamp", "controller",
    ];
    const SOURCE: [&str; 12] = [
        "counters", "power", "toughness", "loyalty", "damage_marked", "keywords", "abilities", "attachments", "attached_to", "back_face", "static_definitions",
        "replacement_definitions",
    ];
    let none = Value::Null;
    let (Value::Object(x), Value::Object(y)) = (a, b) else { return };
    for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
        let ignored = (at < 4 && !EFFECTS.contains(&k.as_str()) && (COUNTS.iter().any(|c| k.contains(c)) || k.starts_with("mana_spent")))
            || (at == 0 && STATE.contains(&k.as_str()))
            || (at == 1 && PLAYER.contains(&k.as_str()))
            || ((2..4).contains(&at) && OBJECT.contains(&k.as_str()))
            || (at == 3 && SOURCE.contains(&k.as_str()));
        let (p, q) = (x.get(k).unwrap_or(&none), y.get(k).unwrap_or(&none));
        if ignored || p == q {
            continue;
        }
        let here = format!("{path}.{k}");
        match (at, k.as_str(), p, q) {
            (0, "objects", Value::Object(p), Value::Object(q)) => {
                for (id, o) in p {
                    if let Some(n) = q.get(id) {
                        walk(o, n, if id == skip { 3 } else { 2 }, &format!("{here}.{id}"), skip, out);
                    }
                }
            }
            (0, "players", Value::Array(p), Value::Array(q)) => p.iter().zip(q).for_each(|(o, n)| walk(o, n, 1, &here, skip, out)),
            _ => out.push(format!("{here}: {} -> {}", short(p), short(q))),
        }
    }
}

fn short(v: &serde_json::Value) -> String {
    v.to_string().chars().take(90).collect()
}

/// Whether phase, with X chosen, still asks what to pay with.
fn paid_later(b: &Pair, q: &Question, o: &Both) -> bool {
    let mut b = Pair { p: b.p.clone(), there: b.there.clone(), here: b.here.clone() };
    q.ours.ask.waiting == Waiting::ChooseXValue && b.play(o).is_ok() && b.question().is_err() && matches!(b.there.waiting_for, WaitingFor::ManaPayment { .. } | WaitingFor::PayCost { .. })
}

/// Whether what either calls a sure loss is one if chance is taken as it comes in the worlds
/// looked at: then a card is drawn or a coin flipped on the way (ENGINE_SWITCH.md).
fn lost_by_luck(b: &Pair, q: &Question, s: &mtg_aky::floor::against::Side) -> bool {
    let mut t = Trouble::default();
    let mut more = |k: u64, _: &mut Trouble| b.here.deal(q.me, 0xD00D ^ k).ok();
    let dead = doom::lost(&b.here, &mut more, &q.ours, None, (4_000, true), &mut t);
    if std::env::var("CHANGES").is_ok() {
        println!("sure losses, chance as it comes: {dead:?} {t:?} {:?} {:?}", q.ours.options, q.options.iter().map(|o| &o.words).collect::<Vec<_>>());
    }
    // Of two options that both lose for certain, chance on the way of one leaves the other struck.
    t == Trouble::default() && dead.len() == q.ours.options.len() && [&s.phase, &s.here].into_iter().flatten().filter_map(|x| x.strip_suffix(" struck loses_now")).all(|words| {
        let act = q.options.iter().find(|o| o.words == words).map(|o| &o.act);
        act.and_then(|act| q.ours.options.iter().position(|a| a == act)).is_some_and(|i| dead[i])
    })
}

/// Whether the two verdicts are alike in what is certain.
fn advice(s: &mtg_aky::floor::against::Side) -> bool {
    let facts = |l: &[String]| l.iter().filter(|x| !x.contains(" leans ")).cloned().collect::<Vec<_>>();
    facts(&s.phase) == facts(&s.here)
}

/// Both floors, each with everything of its own, at a question of both engines: what each
/// bans, plays and advises must be the same but for the deliberate differences
/// (`against::certain`). Where it isn't, the look-aheads of the options are compared: those
/// that differ have to be explained, and `differ` gets what isn't. `log`: what led here.
pub fn whole(b: &Pair, q: &Question, at: &str, log: &str, count: &mut Count, differ: &mut Vec<String>) {
    let s = match both_floors(&b.p, &b.there, &b.here, true) {
        Ok(s) => s,
        Err(e) => return *count.entry(format!("no two verdicts: {}", e.split(':').take(2).collect::<Vec<_>>().join(":").chars().take(90).collect::<String>())).or_default() += 1,
    };
    *count.entry("questions".into()).or_default() += 1;
    let what = |x: &String| x.rsplitn(3, ' ').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
    for (who, list) in [("phase", &s.phase), ("here", &s.here)] {
        list.iter().for_each(|x| *count.entry(format!("{who}: {}", what(x))).or_default() += 1);
    }
    s.trouble.iter().for_each(|(t, n)| *count.entry(format!("TROUBLE {t}")).or_default() += u64::from(*n));
    if s.phase == s.here {
        return;
    }
    let (x, y): (Vec<_>, Vec<_>) = (s.phase.iter().filter(|x| !s.here.contains(x)).collect(), s.here.iter().filter(|x| !s.phase.contains(x)).collect());
    let mut kinds: Vec<String> = x.iter().map(|x| format!("phase {}", what(x))).chain(y.iter().map(|x| format!("here {}", what(x)))).collect();
    kinds.sort();
    kinds.dedup();
    let (mut whys, mut open) = (Vec::new(), Vec::new());
    let mut winners = 0;
    for o in &q.options {
        let seen = b.look(q, o);
        if std::env::var("CHANGES").is_ok() {
            println!("{at} {}: {:?}\n  phase {:?}\n  here  {:?}", o.words, seen.differs(), seen.there, seen.here);
            println!("  {}\n  {}", apart(b, o).join("\n  "), changes(b, q, o).join("\n  "));
        }
        winners += usize::from(seen.there.is_some_and(|o| o.wins) && seen.here.is_some_and(|o| o.wins));
        if !seen.differs().is_empty() {
            match explained(b, q, o, &seen, &format!("{log}; {}", o.words)) {
                Some(why) => whys.push(why),
                None if paid_later(b, q, o) => whys.push("what is given up as a cost is chosen after X on phase, before it here".into()),
                // Then it is no fact for that one (`Outcome::complete`), and advice goes by what was
                // read. phase also stops where it asks how to pay.
                None if advice(&s) && [seen.there, seen.here].iter().flatten().any(|o| !o.complete) => whys.push("one of them, or both, didn't read all lines to their end".into()),
                // Of an option on which the verdicts agree it is looked at in `random_boards_come_out_alike`.
                None if !x.iter().chain(&y).any(|s| s.starts_with(&o.words)) => {}
                None => open.push(format!("{}: {:?}\n    phase {:?}\n    here  {:?}", o.words, seen.differs(), seen.there, seen.here)),
            }
        }
    }
    if !q.single.is_empty() {
        whys.push("an option only one of them has".into());
    }
    if q.ours.declare.is_none() && kinds.iter().all(|k| k.ends_with(" struck loses_now")) && lost_by_luck(b, q, &s) {
        whys.push("a card is drawn or a coin flipped on the way to a loss".into());
    }
    if advice(&s) && winners > 0 && kinds.iter().any(|k| k.ends_with(" leans wins_now")) {
        whys.push("a win that hangs on hidden cards: each tries it in worlds of its own".into());
    }
    // Neither looks at such a question with more than twelve options, and phase has one more,
    // to take the spell back.
    if q.options.len() == 12 && s.phase.is_empty() && matches!(q.ours.ask.waiting, Waiting::ModeChoice | Waiting::AbilityModeChoice | Waiting::ChooseXValue) {
        whys.push("too many options for phase, which counts taking it back as one".into());
    }
    // ENGINE_SWITCH.md: phase plays the first, we the shortest.
    if winners > 1 && x.iter().chain(&y).all(|s| s.ends_with(" wins_now")) {
        whys.push("several plays win".into());
    }
    whys.sort();
    whys.dedup();
    let certain = kinds.iter().any(|k| !k.contains(" leans "));
    *count.entry(format!("{} verdict: {} | {}", if certain { "ANOTHER CERTAIN" } else { "another" }, kinds.join(", "), if whys.is_empty() { "no reason known".into() } else { whys.join(" + ") })).or_default() += 1;
    if whys.is_empty() || !open.is_empty() {
        differ.push(format!("{at}, seat {}, turn {}, {:?} {}: only phase {x:?}, only here {y:?}, {whys:?}\n  {}\n  after {}", q.me, q.ours.turn, q.ours.step, q.ours.ask.waiting.name(), open.join("\n  "), log.split("; ").collect::<Vec<_>>().into_iter().rev().take(5).rev().collect::<Vec<_>>().join("; ")));
    }
}

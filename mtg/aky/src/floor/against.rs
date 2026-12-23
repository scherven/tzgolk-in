//! Both floors on the same decisions.
//!
//! - [`rules`]: phase's games, judged by `mtg_ai::floor::judge` and by our
//!   [`decide`] on the view made of the decision. Our rules get phase's own
//!   look-aheads ([`Theirs`]), so whatever differs is in the rules or in the view.
//!   `tests/rules.rs` runs it; `aky-play check rules` for many games.
//! - [`pressed`]: the same on crowded boards of random cards with little life left,
//!   played on for a while: what is rare in whole games (sure losses, forced attacks,
//!   planeswalkers, emblems, stolen creatures) is common there.
//! - [`floors`]: the positions of `tests/positions.json` set up in both engines, each
//!   floor with everything of its own (`aky-play check floors`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use engine::types::game_state::GameState;
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use mtg_ai::combat::{Declaration, To};
use mtg_ai::doom as their_doom;
use mtg_ai::floor::{self as theirs, Outcome, Verdict, Why};
use mtg_ai::play::{PlayDecision, PlayGame};
use rand::Rng as _;
use rand_chacha::rand_core::SeedableRng as _;
use rand_chacha::ChaCha8Rng;
use selfplay::cli::{Agent, Args};
use selfplay::game::Game as _;

use super::rules::{board, by_numbers, can_answer, decide, idle_step, may_answer, Ahead};
use super::{spent, Scene, Trouble};
use crate::check::EXPECTED;
use crate::layer::Layer;
use crate::support::Position;
use crate::view::View;
use crate::{eng, from_aky, from_phase, steps};

/// Options looked at per look-ahead, as phase's rules ask for.
const BUDGET: usize = 48;
/// Differences written out; the others are counted.
const WRITTEN: usize = 40;

/// phase's look-aheads at a decision, for our rules.
struct Theirs<'a> {
    world: &'a GameState,
    d: &'a PlayDecision,
    /// Options that do nothing and are advised against here, not struck ([`certain`]).
    of_use: Vec<usize>,
    /// What [`Ahead::doomed`] said last.
    dead: Vec<bool>,
}

impl Theirs<'_> {
    fn look(&self, i: usize, subject: Option<(ObjectId, bool)>) -> Option<Outcome> {
        let (skip, cast) = subject.unwrap_or((ObjectId(u64::MAX), false));
        theirs::explore(self.world, self.d.me, &self.d.candidates[i].action, skip, cast, BUDGET)
    }
}

impl Ahead for Theirs<'_> {
    fn explore(&mut self, i: usize) -> Option<Outcome> {
        use engine::types::actions::GameAction::{ActivateAbility, CastSpell};
        self.look(i, match self.d.candidates[i].action {
            CastSpell { object_id, .. } => Some((object_id, true)),
            ActivateAbility { source_id, .. } => Some((source_id, false)),
            _ => None,
        })
    }

    fn passing(&mut self, pass: usize) -> Option<f32> {
        self.look(pass, None).map(|o| o.best)
    }

    fn wins_anyway(&mut self, i: usize) -> bool {
        theirs::wins_anyway(self.world, self.d.me, &self.d.candidates[i].action)
    }

    fn wins_surely(&mut self, _: usize) -> Option<u32> {
        Some(0)
    }

    fn of_use(&mut self, view: &View, i: usize) -> bool {
        use engine::types::actions::GameAction::ActivateAbility;
        // What happens on the way phase's look-ahead doesn't tell. Something given up for it
        // may have been anything.
        let mut left = 0;
        let spends = match &self.d.candidates[i].action {
            // Its source, to a graveyard from play or from the hand.
            ActivateAbility { source_id, ability_index, .. } => {
                let o = &self.world.objects[source_id];
                let gone = o.abilities.get(*ability_index).is_none_or(|a| format!("{:?}", a.cost).contains("Sacrifice"));
                left = if gone { spent::EVENTS } else { 0 };
                o.zone == engine::types::zones::Zone::Hand || gone
            }
            _ => true,
        };
        let yes = spent::of_use(view, spends, left);
        self.of_use.extend(yes.then_some(i));
        yes
    }

    /// phase doesn't ask.
    fn undisturbed(&mut self) -> bool {
        true
    }

    fn castable_after(&mut self, land: usize) -> Option<usize> {
        theirs::castable_after(self.world, self.d.me, &self.d.candidates[land].action)
    }

    fn doomed(&mut self) -> Vec<bool> {
        let actions: Vec<_> = self.d.candidates.iter().map(|c| &c.action).collect();
        let options = self.d.step.as_ref().map_or(their_doom::Options::Actions(&actions), their_doom::Options::Step);
        self.dead = their_doom::doomed(self.world, self.d.me, options);
        self.dead.clone()
    }
}

/// What a comparison has looked at.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Tally {
    pub games: u64,
    pub decisions: u64,
    /// With two or more options, by question ("step" for one creature of an attack or
    /// block): how many, and how many of them the floor said something about.
    pub judged: BTreeMap<String, (u64, u64)>,
    /// Options by what phase's floor said of them ("forced wins", "struck nothing",
    /// "leans land"): a reason that never came up isn't proved.
    pub reasons: BTreeMap<String, u64>,
    /// Decisions a view can't hold, by kind (`check::EXPECTED`).
    pub no_view: BTreeMap<String, u64>,
    /// How phase's games ended ("game_over": by the rules).
    pub ends: BTreeMap<String, u64>,
    /// Who starts: phase asks, and its floor answers; nobody is asked here.
    pub who_starts: u64,
    pub differ: u64,
    /// The first of the differences, in words.
    pub differences: Vec<String>,
}

impl Tally {
    pub fn add(&mut self, other: Tally) {
        self.games += other.games;
        self.decisions += other.decisions;
        for (k, (n, said)) in other.judged {
            let e = self.judged.entry(k).or_default();
            *e = (e.0 + n, e.1 + said);
        }
        for (mine, theirs) in [(&mut self.reasons, other.reasons), (&mut self.no_view, other.no_view), (&mut self.ends, other.ends)] {
            theirs.into_iter().for_each(|(k, n)| *mine.entry(k).or_default() += n);
        }
        self.who_starts += other.who_starts;
        self.differ += other.differ;
        self.differences.extend(other.differences);
        self.differences.truncate(WRITTEN);
    }

    fn differs(&mut self, what: String) {
        self.differ += 1;
        if self.differences.len() < WRITTEN {
            self.differences.push(what);
        }
    }
}

/// phase's verdict with the deliberate difference of the rules: only what is certain is
/// struck or forced, the rest is advised, for the same reason.
/// - "Does nothing": struck only at priority, and not where the play may be of use all the
///   same (`of_use`).
/// - A block that dies by the numbers: only if it is `dead` when played out.
/// - A win: only if nobody [may answer](super::rules::may_answer).
/// - A lethal attack: only if it is `sure` ([`lethal`](super::rules::lethal)).
///
/// (What is struck for nothing and a sure loss as well stays struck as that: of two reasons
/// to strike phase gives the first.)
fn certain(v: &Verdict, view: &View, step: Option<&Declaration>, of_use: &[usize], dead: &[bool], sure: bool) -> Verdict {
    let mut out = Verdict { struck: Vec::new(), forced: v.forced, leans: v.leans.clone() };
    if let (Some(d), Some((k, Why::Lethal)), false) = (step, v.forced, sure) {
        out.forced = None;
        out.prefer(k, d.options().len(), Why::Lethal);
    }
    if let Some((k, Why::Wins)) = v.forced.filter(|_| may_answer(view, view.opp())) {
        out.forced = None;
        out.prefer(k, view.options.len(), Why::Wins);
    }
    let dies = |i: usize| dead.get(i) == Some(&true);
    for &(i, why) in &v.struck {
        let stands = match why {
            Why::Nothing => view.ask.waiting == crate::waiting::Waiting::Priority && !of_use.contains(&i),
            Why::Survive => dies(i),
            _ => true,
        };
        if stands {
            out.strike(i, why);
            continue;
        }
        out.lean(i, why);
        if dies(i) {
            out.strike(i, Why::Loses);
        }
    }
    // A ban says more than advice for the same reason.
    let Verdict { struck, leans, .. } = &mut out;
    leans.retain(|l| !struck.contains(l));
    in_order(out)
}

fn in_order(mut v: Verdict) -> Verdict {
    v.struck.sort_by_key(|s| s.0);
    v.leans.sort_by_key(|l| l.0);
    v
}

/// Each reason of a verdict, in order: list, option, name.
fn said(v: &Verdict) -> Vec<(&'static str, usize, &'static str)> {
    let list = |what, l: &[(usize, Why)]| l.iter().map(|(i, w)| (what, *i, w.name())).collect::<Vec<_>>();
    [list("forced", v.forced.as_slice()), list("struck", &v.struck), list("leans", &v.leans)].concat()
}

/// Who plays the games: any two for a game. `floor` and `floor_random` follow facts and
/// advice, then the heuristic's scores or chance; `net:PATH[@T]` is a net of phase's
/// program, asked in steps; `phase` is phase's own AI (whose decisions nobody sees).
pub const BOTS: [&str; 5] = ["heuristic", "random", "floor", "floor_random", "phase"];

/// Game `deal` of phase between two of [`BOTS`], every decision judged by both floors,
/// whoever plays. Every seat but phase's AI is asked creature by creature and **without
/// a floor in the game**: that would play what it forces by itself, unseen here, and just
/// the facts would be missing.
pub fn rules(deal: u64, bots: [&str; 2]) -> Tally {
    rules_damaged(deal, bots, |_| {})
}

/// The same with every view changed first: what the comparison must notice
/// (`tests/rules.rs`).
pub fn rules_damaged(deal: u64, bots: [&str; 2], damage: fn(&mut View)) -> Tally {
    let mut tally = Tally { games: 1, ..Tally::default() };
    let mut g = PlayGame::new(2, deal);
    let mode = |bot| if bot == "phase" { mtg_ai::combat::PHASE } else { mtg_ai::combat::STEPS };
    (0..2).for_each(|s| g.set_mode(s, mode(bots[s as usize])));
    let mut rng = ChaCha8Rng::seed_from_u64(deal);
    while let Some(seat) = g.to_move() {
        tally.decisions += 1;
        let d = g.decision();
        let v = if d.candidates.len() >= 2 {
            compare(&g.world(), d, &format!("deal {deal}, turn {}", d.view.turn_number), damage, &mut tally)
        } else {
            Verdict::default()
        };
        let k = match bots[seat as usize] {
            // phase's AI leaves to the list what it can't do.
            "heuristic" | "phase" => choose(d, Verdict::default(), None),
            "random" => choose(d, Verdict::default(), Some(&mut rng)),
            "floor" => choose(d, v, None),
            "floor_random" => choose(d, v, Some(&mut rng)),
            net => d.index_of(ask(net, &g, &mut rng)).expect("an offered id"),
        };
        let id = d.ids[k];
        g.apply(id);
    }
    let stats = g.stats().expect("statistics");
    *tally.ends.entry(stats["end"].as_str().unwrap_or("unknown").into()).or_default() += 1;
    tally
}

/// An option that has an id: the best the verdict and its advice leave.
fn choose(d: &PlayDecision, mut v: Verdict, random: Option<&mut ChaCha8Rng>) -> usize {
    (0..d.ids.len()).filter(|&i| d.ids[i] == u16::MAX).for_each(|i| v.strike(i, Why::Loses));
    if v.forced.is_some_and(|f| d.ids[f.0] == u16::MAX) {
        v.forced = None;
    }
    let scores: &[f32] = if random.is_some() { &[] } else { &d.heuristic };
    let k = theirs::pick(&v, d.ids.len(), scores, random);
    // The floor may have struck all that phase still takes.
    if d.ids[k] != u16::MAX { k } else { d.ids.iter().position(|&id| id != u16::MAX).expect("an offered id") }
}

/// A net's action. Each file is loaded once.
fn ask(spec: &str, g: &PlayGame, rng: &mut ChaCha8Rng) -> u16 {
    static NETS: Mutex<BTreeMap<String, &'static Agent<PlayGame>>> = Mutex::new(BTreeMap::new());
    let net = *NETS.lock().expect("the nets").entry(spec.into()).or_insert_with(|| Box::leak(Box::new(Agent::parse(spec, &PlayGame::spec()))));
    crate::puzzle::net(net, g, rng)
}

/// The decision with every payment left to the engine, as it is here: the floor doesn't
/// look at how a cast is paid, so its rules can be compared all the same.
fn paid_by_itself(d: &PlayDecision) -> PlayDecision {
    use engine::types::actions::GameAction::{ActivateAbility, CastSpell};
    let mut d = d.clone();
    for c in &mut d.candidates {
        if let CastSpell { payment_mode, .. } | ActivateAbility { payment_mode, .. } = &mut c.action {
            *payment_mode = Default::default();
        }
    }
    d
}

/// Our own declaration, made of the view, at the step `d` has reached.
fn same_step(view: &View, d: &Declaration) -> Option<Declaration> {
    let mut ours = steps::start(view)?;
    while ours.asked() != d.asked() {
        let x = ours.asked()?;
        let to = d.attacks().iter().find(|a| a.0 == x).map(|a| To::Attack(a.1)).or(d.blocks().iter().find(|b| b.0 == x).map(|b| To::Block(b.1)));
        let k = ours.options().iter().position(|o| *o == to.unwrap_or(To::Stay))?;
        if !ours.choose(k) {
            return None;
        }
    }
    Some(ours)
}

/// Judges a decision with both; what differs goes into `tally`. Returns phase's verdict.
fn compare(world: &GameState, d: &PlayDecision, at: &str, damage: fn(&mut View), tally: &mut Tally) -> Verdict {
    let v = theirs::judge(world, d.me, &d.candidates, d.step.as_ref());
    let mut made = from_phase::view(d);
    if made.as_ref().is_err_and(|why| why.starts_with("payment_mode")) {
        *tally.no_view.entry("payment_mode".into()).or_default() += 1;
        made = from_phase::view(&paid_by_itself(d));
    }
    let mut view = match made {
        Ok(v) => v,
        Err(why) => {
            let kind = why.split(':').next().unwrap_or_default();
            *tally.no_view.entry(kind.into()).or_default() += 1;
            return v;
        }
    };
    damage(&mut view);
    if view.ask.waiting == crate::waiting::Waiting::ChooseStartingPlayer {
        tally.who_starts += 1;
        return v;
    }
    let waiting = view.ask.waiting.name();
    let step = d.step.as_ref().map(|d| same_step(&view, d));
    if step.as_ref().is_some_and(Option::is_none) {
        tally.differs(format!("{at}, seat {}, {waiting}: the view has no such step", view.me));
        return v;
    }
    let step = step.flatten();
    let mut ahead = Theirs { world, d, of_use: Vec::new(), dead: Vec::new() };
    let ours = decide(&view, step.as_ref(), &mut ahead);
    let sure = step.as_ref().is_some_and(|d| super::rules::lethal(&view, d));
    let (a, b) = (said(&certain(&v, &view, step.as_ref(), &ahead.of_use, &ahead.dead, sure)), said(&in_order(ours)));
    let kind = if d.step.is_some() { "step" } else { waiting };
    let e = tally.judged.entry(kind.into()).or_default();
    *e = (e.0 + 1, e.1 + u64::from(!a.is_empty()));
    for (list, _, why) in &a {
        *tally.reasons.entry(format!("{list} {why}")).or_default() += 1;
    }
    for (_, _, why) in said(&v).iter().filter(|x| x.0 == "struck" && x.2 == Why::Nothing.name()) {
        *tally.reasons.entry(format!("struck {why} on phase, {kind}")).or_default() += 1;
    }
    let at = format!("{at}, seat {}, {:?}, {waiting}", view.me, view.step);
    if a != b {
        let options: Vec<String> = view.options.iter().map(|o| crate::words::describe(&view, o)).collect();
        tally.differs(format!("{at}: phase {a:?} | here {b:?} | {options:?}"));
    }
    // What the rules read, also where no rule asked for it. Phase's floor judges in a
    // dealt world; the facts below must be the same in it as in what the seat sees.
    let their_board = theirs::value(world, d.me);
    if board(&view) != their_board {
        tally.differs(format!("{at}: the board counts {their_board} on phase, {} here", board(&view)));
    }
    if idle_step(&view) != theirs::idle_step(world, d.me) {
        tally.differs(format!("{at}: idle here {}", idle_step(&view)));
    }
    for p in 0..2 {
        let facts = [(can_answer(&view, p), theirs::can_answer(world, d.me, PlayerId(p)), "can answer"), (by_numbers(&view, p), theirs::by_numbers(world, d.me, PlayerId(p)), "goes by the numbers")];
        for (ours, theirs, what) in facts {
            if ours != theirs {
                tally.differs(format!("{at}: seat {p} {what}: {theirs} on phase, {ours} here"));
            }
        }
    }
    v
}

/// Cards of the format by what they are for on a board, from this engine's tables.
struct Kinds {
    creatures: Vec<&'static str>,
    on_creatures: Vec<&'static str>,
    others: Vec<&'static str>,
    all: Vec<&'static str>,
}

fn kinds() -> &'static Kinds {
    static KINDS: std::sync::OnceLock<Kinds> = std::sync::OnceLock::new();
    KINDS.get_or_init(|| {
        use antikythera_core::card::{CardType, Subtype};
        let pool = &crate::cards::cards().pool;
        let mut k = Kinds { creatures: vec![], on_creatures: vec![], others: vec![], all: vec![] };
        for n in &mtg_ai::ctx::ctx().vocab.names {
            let Some(c) = pool.lookup(n).and_then(|r| pool.get(r).printed.as_ref()) else { continue };
            let has = |t| c.types.contains(t);
            k.all.push(n);
            if has(CardType::Creature) {
                k.creatures.push(n);
            } else if c.has_subtype(Subtype::AURA) || c.has_subtype(Subtype::EQUIPMENT) {
                k.on_creatures.push(n);
            } else if !has(CardType::Instant) && !has(CardType::Sorcery) {
                k.others.push(n);
            }
        }
        k
    })
}

/// A crowded board of random cards; most sides have 1 to 8 life.
pub fn crowded(seed: u64) -> Position {
    use mtg_room::puzzle::{Card, Side};
    use rand::seq::IndexedRandom as _;
    let k = kinds();
    let r = &mut ChaCha8Rng::seed_from_u64(seed);
    let mut on: Vec<String> = Vec::new();
    let mut sides = [Side::default(), Side::default()];
    for side in &mut sides {
        let some = |from: &[&str], n: std::ops::Range<usize>, r: &mut ChaCha8Rng| (0..r.random_range(n)).map(|_| from.choose(r).expect("cards").to_string()).collect::<Vec<_>>();
        let creatures = some(&k.creatures, 0..6, r);
        let lands = some(&["Plains", "Island", "Swamp", "Mountain", "Forest"], 1..8, r);
        let others = some(&k.others, 0..3, r);
        on.extend(creatures.iter().cloned());
        side.life = Some(if r.random_bool(0.8) { r.random_range(1..9) } else { 20 });
        side.battlefield = lands.into_iter().chain(creatures).chain(others).map(|name| Card::Full { name, tapped: r.random_bool(0.15) }).collect();
        (side.hand, side.graveyard) = (some(&k.all, 0..5, r), some(&k.all, 0..4, r));
    }
    let [me, opp] = sides;
    let mut p = Position::new(me, opp, Vec::new());
    p.name = format!("board {seed}");
    for s in 0..2 {
        if let (true, Some(host)) = (r.random_bool(0.4), on.choose(r)) {
            let what = k.on_creatures.choose(r).expect("cards").to_string();
            p.sides[s].battlefield.push(Card::Name(what.clone()));
            p.more[s].attached.push((what, host.clone()));
        }
    }
    (p.turn, p.theirs) = (r.random_range(5..12), r.random_bool(0.5));
    p
}

/// Decisions a crowded board is played on for.
const PRESSED: usize = 60;

/// Board `seed`, played on by chance that seldom only passes; every decision judged by
/// both.
pub fn pressed(seed: u64, damage: fn(&mut View)) -> Tally {
    let mut tally = Tally { games: 1, ..Tally::default() };
    let end = pressed_to(seed, damage, &mut tally).map_or_else(|e| e.split(':').next().unwrap_or_default().to_string(), String::from);
    tally.ends.insert(end, 1);
    tally
}

fn pressed_to(seed: u64, damage: fn(&mut View), tally: &mut Tally) -> Result<&'static str, String> {
    use engine::types::game_state::WaitingFor;
    let p = crowded(seed);
    let mut s = p.phase_start().map_err(|e| format!("not set up: {e}"))?;
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0xB0A2);
    let decks = [p.names(0), p.names(1)];
    let both = [PlayerId(0), PlayerId(1)].into();
    for _ in 0..10 * PRESSED {
        if matches!(s.waiting_for, WaitingFor::GameOver { .. }) {
            return Ok("game_over");
        }
        if tally.decisions >= PRESSED as u64 {
            return Ok("enough");
        }
        let Some((_, seat)) = phase_ai::auto_play::eligible_ai_decision(&s, &both) else {
            if phase_ai::contest::settle_headless_contest(&mut s, &both, &mut rng) {
                continue;
            }
            return Err("nobody is asked".into());
        };
        let mut d = from_phase::asked(&s, seat, &decks[usize::from(seat.0)])?;
        let world = mtg_room::obs::sample_world(&s, seat);
        let at = format!("board {seed}, turn {}, decision {}", s.turn_number, tally.decisions);
        let action = loop {
            if d.candidates.len() >= 2 {
                tally.decisions += 1;
                compare(&world, &d, &at, damage, tally);
            }
            let mut v = Verdict::default();
            let calm = |a: &engine::types::actions::GameAction| matches!(a, engine::types::actions::GameAction::PassPriority | engine::types::actions::GameAction::CancelCast);
            // Seldom passes or stays, never backs out while there is another way.
            for i in 0..d.candidates.len() {
                if calm(&d.candidates[i].action) && rng.random_bool(0.6) || d.step.is_some() && i == 0 && rng.random_bool(0.3) {
                    v.lean(i, Why::Idle);
                }
            }
            let k = choose(&d, v, Some(&mut rng));
            match d.step.clone() {
                None => break d.candidates[k].action.clone(),
                Some(mut step) => {
                    if !step.choose(k) {
                        break step.finish(&s);
                    }
                    d.step_to(step);
                }
            }
        };
        // A target phase lists without having checked it: the first that it takes.
        let before = s.clone();
        if engine::game::engine::apply_as_current(&mut s, action).is_err() {
            let other = d.candidates.iter().find_map(|c| {
                let mut next = before.clone();
                engine::game::engine::apply_as_current(&mut next, c.action.clone()).is_ok().then_some(next)
            });
            s = other.ok_or("every option refused")?;
        }
    }
    // Boards on which nobody can do anything any more.
    Ok("nothing_to_choose")
}

/// One position in both engines, each floor as it is in its game. What each says of
/// the options both have (options one of them has alone are named), and whether that is
/// the same. An option on one side alone is a difference too, unless the position names
/// one of the deliberate ones: else a question whose options all go by other words would
/// pass with nothing compared.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Side {
    pub name: String,
    pub same: bool,
    pub phase: Vec<String>,
    pub here: Vec<String>,
    pub only_phase: Vec<String>,
    pub only_here: Vec<String>,
    pub trouble: BTreeMap<String, u32>,
}

pub fn floors(p: &Position) -> Result<Side, String> {
    let (state, start) = p.to_phase()?;
    both_floors(p, &state, &p.to_aky(Some(&start))?, false)
}

/// The same at any question both engines are at in a game that began at `p`. `open`: both look
/// ahead with the hidden cards as they are, so that no difference is one of luck.
pub fn both_floors(p: &Position, state: &GameState, layer: &Layer, open: bool) -> Result<Side, String> {
    let seat = eng::seat(&layer.engine).ok_or("the game is over")?;
    let me = PlayerId(seat);
    let d = from_phase::asked(state, me, &p.names(seat))?;
    let (view, ours) = (from_phase::view(&d)?, from_aky::view(layer, &p.deck(seat)));
    let world = if open { state.clone() } else { mtg_room::obs::sample_world(state, me) };
    let v = theirs::judge(&world, me, &d.candidates, d.step.as_ref());
    let step: Option<Declaration> = steps::start(&ours);
    if step.is_some() != d.step.is_some() {
        return Err("a declaration on one side only".into());
    }
    let mut trouble = Trouble::default();
    let scene = Scene { view: &ours, step: step.as_ref(), layer, seed: 1 };
    let shown = open.then(|| layer.clone());
    let w = match &shown {
        Some(world) => {
            let (w, t) = super::rules::judge_in(&scene, Some(world.clone()));
            t.seen.into_iter().for_each(|(why, n)| *trouble.seen.entry(why).or_default() += n);
            w
        }
        None => super::judge(&scene, &mut trouble),
    };
    let name = |view: &View, step: Option<&Declaration>, i: usize| match step {
        Some(s) => format!("{:?}: {:?}", s.asked(), s.options()[i]),
        None => crate::words::describe(view, &view.options[i]),
    };
    // A step has the same options in the same order: then their words are equal too.
    let words = |view: &View, step: Option<&Declaration>| (0..step.map_or(view.options.len(), |s| s.options().len())).map(|i| name(view, step, i)).collect::<Vec<_>>();
    let (a, b) = (words(&view, d.step.as_ref()), words(&ours, step.as_ref()));
    // The one deliberate difference in what they say.
    let here = |i: usize| b.iter().position(|x| *x == a[i]);
    let spent: Vec<usize> = v.struck.iter().filter(|s| s.1 == Why::Nothing && here(s.0).is_some_and(|k| super::rules::of_use(&scene, k, shown.clone()))).map(|s| s.0).collect();
    let sure = step.as_ref().is_some_and(|s| super::rules::lethal(&ours, s) && super::numbers::undisturbed(eng::shown(&layer.engine)));
    let dead = Theirs { world: &world, d: &d, of_use: vec![], dead: vec![] }.doomed();
    let v = certain(&v, &view, d.step.as_ref(), &spent, &dead, sure);
    let both = |i: usize, from: &[String], to: &[String]| to.contains(&from[i]);
    let list = |v: &Verdict, from: &[String], to: &[String]| {
        let mut l: Vec<String> = said(v).into_iter().filter(|x| both(x.1, from, to)).map(|(list, i, why)| format!("{} {list} {why}", from[i])).collect();
        l.sort();
        l
    };
    let alone = |from: &[String], to: &[String]| from.iter().filter(|x| !to.contains(x)).cloned().collect::<Vec<_>>();
    let (phase, here) = (list(&v, &a, &b), list(&w, &b, &a));
    let (only_phase, only_here) = (alone(&a, &b), alone(&b, &a));
    let apart = p.differs.is_empty() && !(only_phase.is_empty() && only_here.is_empty());
    Ok(Side { name: p.name.clone(), same: phase == here && !apart && trouble == Trouble::default(), phase, here, only_phase, only_here, trouble: trouble.seen })
}

/// Pairs of players, one after the other.
const PAIRS: [[&str; 2]; 5] = [["heuristic", "heuristic"], ["random", "random"], ["floor", "floor_random"], ["floor", "phase"], ["random", "heuristic"]];

/// Games `seed`..`seed + games`, in turn between [`PAIRS`].
pub fn many(games: u64, seed: u64, threads: usize) -> Tally {
    each(games, seed, threads, &|k, deal| rules(deal, PAIRS[(k % PAIRS.len() as u64) as usize]))
}

/// Boards `seed`..`seed + boards` ([`pressed`]).
pub fn many_pressed(boards: u64, seed: u64, threads: usize) -> Tally {
    each(boards, seed, threads, &|_, seed| pressed(seed, |_| {}))
}

/// `one(k, seed + k)` for k below `n`. A line with everything so far after every 100, so
/// that a run cut off isn't lost.
fn each(n: u64, seed: u64, threads: usize, one: &(dyn Fn(u64, u64) -> Tally + Sync)) -> Tally {
    let (next, all) = (AtomicU64::new(0), Mutex::new(Tally::default()));
    let work = || loop {
        let k = next.fetch_add(1, Ordering::Relaxed);
        if k >= n {
            return;
        }
        let one = one(k, seed + k);
        let mut all = all.lock().expect("the tally");
        all.add(one);
        if all.games % 100 == 0 {
            eprintln!("{}", serde_json::json!(*all));
        }
    };
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, work).expect("a thread");
        }
    });
    all.into_inner().expect("the tally")
}

/// `aky-play check rules --games N [--boards N] [--net net:PATH] [--seed 1] [--threads 3]`:
/// prints the counts, then "ok" or the first differences, and whether that is all well.
/// With `--net` the games are between that net and the others in turn.
pub fn check_rules(args: &[String]) -> bool {
    // Switches of phase's floor alone: what they change would show as differences.
    for name in ["MTG_FLOOR_OFF", "MTG_FLOOR_QUICK", "MTG_FLOOR_RESPONSES", "MTG_FLOOR_COMPARE", "MTG_FLOOR_AGAINST"] {
        if std::env::var_os(name).is_some() {
            println!("{name} is set: it changes phase's floor, and there is nothing like it here. Unset it.");
            return false;
        }
    }
    let a = Args::parse(args);
    let has = |name: &str| args.iter().any(|x| x == name);
    let (seed, threads) = (a.num("seed", 1), a.num("threads", 3));
    let boards = if has("--boards") { a.num("boards", 0) } else { 0 };
    let games = a.num("games", if boards > 0 { 0 } else { 300 });
    let mut t = if has("--net") {
        let net = a.req("net");
        each(games, seed, threads, &|k, deal| rules(deal, [[net, net], [net, "floor"], ["heuristic", net]][(k % 3) as usize]))
    } else {
        many(games, seed, threads)
    };
    t.add(many_pressed(boards, seed, threads));
    println!("{}", serde_json::json!(Tally { differences: Vec::new(), ..t.clone() }));
    let unforeseen: Vec<&String> = t.no_view.keys().filter(|k| !EXPECTED.iter().any(|e| e.0 == *k)).collect();
    println!("{}", if t.differ == 0 { "ok".into() } else { t.differences.join("\n") });
    if !unforeseen.is_empty() {
        println!("no view, unforeseen: {unforeseen:?}");
    }
    t.differ == 0 && unforeseen.is_empty()
}

/// The positions of `tests/floor.json`: one for each effect and trap of the look-ahead.
fn effects() -> Vec<Position> {
    #[derive(serde::Deserialize)]
    struct Case {
        position: Position,
    }
    let text = std::fs::read_to_string(crate::support::test_file("floor.json")).expect("tests/floor.json");
    let cases: Vec<Case> = serde_json::from_str(&text).expect("tests/floor.json");
    cases.into_iter().map(|c| c.position).collect()
}

/// `aky-play check floors [--only NAME]`: the positions of `tests/positions.json` and
/// `tests/floor.json`, one JSON line each, then the counts.
pub fn check_floors(args: &[String]) -> bool {
    let a = Args::parse(args);
    let only = args.iter().position(|x| x == "--only").map(|_| a.req("only"));
    let (mut n, mut same, mut failed) = (0, 0, 0);
    for p in crate::support::positions().iter().chain(&effects()).filter(|p| p.only_here.is_none() && only.is_none_or(|o| p.name == o)) {
        n += 1;
        match floors(p) {
            Ok(s) => {
                same += usize::from(s.same);
                println!("{}", serde_json::json!(s));
            }
            Err(e) => {
                failed += 1;
                println!("{}", serde_json::json!({"name": p.name, "failed": e}));
            }
        }
    }
    println!("{}", serde_json::json!({"positions": n, "same": same, "differ": n - same - failed, "failed": failed}));
    n > 0 && same == n
}

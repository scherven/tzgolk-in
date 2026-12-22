//! Both floors on the same decisions.
//!
//! - [`rules`]: phase's games, judged by `mtg_ai::floor::judge` and by our
//!   [`decide`] on the view made of the decision. Our rules get phase's own
//!   look-aheads ([`Theirs`]), so whatever differs is in the rules or in the view.
//!   `tests/rules.rs` runs it; `aky-play check rules` for many games.
//! - [`floors`]: the positions of `tests/positions.json` set up in both engines, each
//!   floor with everything of its own (`aky-play check floors`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use engine::types::game_state::GameState;
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use mtg_ai::combat::Declaration;
use mtg_ai::doom as their_doom;
use mtg_ai::floor::{self as theirs, Outcome, Verdict, Why};
use mtg_ai::play::{PlayDecision, PlayGame};
use rand08::SeedableRng as _;
use selfplay::cli::Args;
use selfplay::game::Game as _;

use super::rules::{board, by_numbers, can_answer, decide, idle_step, Ahead};
use super::{Scene, Trouble};
use crate::check::EXPECTED;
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

    fn castable_after(&mut self, land: usize) -> Option<usize> {
        theirs::castable_after(self.world, self.d.me, &self.d.candidates[land].action)
    }

    fn doomed(&mut self) -> Vec<bool> {
        let actions: Vec<_> = self.d.candidates.iter().map(|c| &c.action).collect();
        let options = self.d.step.as_ref().map_or(their_doom::Options::Actions(&actions), their_doom::Options::Step);
        their_doom::doomed(self.world, self.d.me, options)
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

/// Each reason of a verdict, in order: list, option, name.
fn said(v: &Verdict) -> Vec<(&'static str, usize, &'static str)> {
    let list = |what, l: &[(usize, Why)]| l.iter().map(|(i, w)| (what, *i, w.name())).collect::<Vec<_>>();
    [list("forced", v.forced.as_slice()), list("struck", &v.struck), list("leans", &v.leans)].concat()
}

/// Game `deal` of phase between two bots (`random` is the runner's own), every
/// decision judged by both, whoever plays. Every seat is asked creature by creature, as
/// a net with a floor is.
pub fn rules(deal: u64, bots: [&str; 2]) -> Tally {
    rules_damaged(deal, bots, |_| {})
}

/// The same with every view changed first: what the comparison must notice
/// (`tests/rules.rs`).
pub fn rules_damaged(deal: u64, bots: [&str; 2], damage: fn(&mut View)) -> Tally {
    let mut tally = Tally { games: 1, ..Tally::default() };
    let mut g = PlayGame::new(2, deal);
    let mode = |bot| if bot == "random" || bot == "heuristic" { mtg_ai::combat::STEPS } else { PlayGame::bot_mode(bot) };
    (0..2).for_each(|s| g.set_mode(s, mode(bots[s as usize])));
    let mut rng = rand08::rngs::SmallRng::seed_from_u64(deal);
    let mut legal = Vec::new();
    while let Some(seat) = g.to_move() {
        tally.decisions += 1;
        let d = g.decision();
        if d.candidates.len() >= 2 {
            compare(&g.world(), d, &format!("deal {deal}, turn {}", d.view.turn_number), damage, &mut tally);
        }
        legal.clear();
        g.legal(&mut legal);
        let bot = PlayGame::bot(match bots[seat as usize] { "random" => "floor_random", b => b }).expect("a bot of phase's");
        let k = bot(&g, &legal, &mut rng);
        g.apply(legal[k]);
    }
    let stats = g.stats().expect("statistics");
    *tally.ends.entry(stats["end"].as_str().unwrap_or("unknown").into()).or_default() += 1;
    tally
}

fn compare(world: &GameState, d: &PlayDecision, at: &str, damage: fn(&mut View), tally: &mut Tally) {
    let mut view = match from_phase::view(d) {
        Ok(v) => v,
        Err(why) => {
            let kind = why.split(':').next().unwrap_or_default();
            *tally.no_view.entry(kind.into()).or_default() += 1;
            return;
        }
    };
    damage(&mut view);
    if view.ask.waiting == crate::waiting::Waiting::ChooseStartingPlayer {
        tally.who_starts += 1;
        return;
    }
    let waiting = view.ask.waiting.name();
    let v = theirs::judge(world, d.me, &d.candidates, d.step.as_ref());
    let ours = decide(&view, d.step.as_ref(), &mut Theirs { world, d });
    let (a, b) = (said(&v), said(&ours));
    let kind = if d.step.is_some() { "step" } else { waiting };
    let e = tally.judged.entry(kind.into()).or_default();
    *e = (e.0 + 1, e.1 + u64::from(!a.is_empty()));
    for (list, _, why) in &a {
        *tally.reasons.entry(format!("{list} {why}")).or_default() += 1;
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
}

/// One position in both engines, each floor as it is in its game. What each says of
/// the options both have (options one of them has alone are named), and whether that is
/// the same.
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
    let layer = p.to_aky(Some(&start))?;
    let seat = eng::seat(&layer.engine).ok_or("the game is over")?;
    let me = PlayerId(seat);
    let d = from_phase::asked(&state, me, &p.names(seat))?;
    let (view, ours) = (from_phase::view(&d)?, from_aky::view(&layer, &p.deck(seat)));
    let v = theirs::judge(&mtg_room::obs::sample_world(&state, me), me, &d.candidates, d.step.as_ref());
    let step: Option<Declaration> = steps::start(&ours);
    if step.is_some() != d.step.is_some() {
        return Err("a declaration on one side only".into());
    }
    let mut trouble = Trouble::default();
    let w = super::judge(&Scene { view: &ours, step: step.as_ref(), layer: &layer, seed: 1 }, &mut trouble);
    let name = |view: &View, step: Option<&Declaration>, i: usize| match step {
        Some(s) => format!("{:?}: {:?}", s.asked(), s.options()[i]),
        None => crate::words::describe(view, &view.options[i]),
    };
    // A step has the same options in the same order: then their words are equal too.
    let words = |view: &View, step: Option<&Declaration>| (0..step.map_or(view.options.len(), |s| s.options().len())).map(|i| name(view, step, i)).collect::<Vec<_>>();
    let (a, b) = (words(&view, d.step.as_ref()), words(&ours, step.as_ref()));
    let both = |i: usize, from: &[String], to: &[String]| to.contains(&from[i]);
    let list = |v: &Verdict, from: &[String], to: &[String]| {
        let mut l: Vec<String> = said(v).into_iter().filter(|x| both(x.1, from, to)).map(|(list, i, why)| format!("{} {list} {why}", from[i])).collect();
        l.sort();
        l
    };
    let alone = |from: &[String], to: &[String]| from.iter().filter(|x| !to.contains(x)).cloned().collect::<Vec<_>>();
    let (phase, here) = (list(&v, &a, &b), list(&w, &b, &a));
    Ok(Side { name: p.name.clone(), same: phase == here && trouble == Trouble::default(), phase, here, only_phase: alone(&a, &b), only_here: alone(&b, &a), trouble: trouble.seen })
}

/// Games `seed`..`seed + games`, a third each between heuristic, random and floor
/// players. A line with everything so far after every 100 games, so that a run cut off
/// isn't lost.
pub fn many(games: u64, seed: u64, threads: usize) -> Tally {
    let (next, all) = (AtomicU64::new(0), Mutex::new(Tally::default()));
    let work = || loop {
        let k = next.fetch_add(1, Ordering::Relaxed);
        if k >= games {
            return;
        }
        let bots = [["heuristic", "heuristic"], ["random", "random"], ["floor", "floor_random"]][(k % 3) as usize];
        let one = rules(seed + k, bots);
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

/// `aky-play check rules --games N [--seed 1] [--threads 3]`: prints the counts, then
/// "ok" or the first differences, and whether that is all well.
pub fn check_rules(args: &[String]) -> bool {
    let a = Args::parse(args);
    let t = many(a.num("games", 300), a.num("seed", 1), a.num("threads", 3));
    println!("{}", serde_json::json!(Tally { differences: Vec::new(), ..t.clone() }));
    let unforeseen: Vec<&String> = t.no_view.keys().filter(|k| !EXPECTED.iter().any(|e| e.0 == *k)).collect();
    println!("{}", if t.differ == 0 { "ok".into() } else { t.differences.join("\n") });
    if !unforeseen.is_empty() {
        println!("no view, unforeseen: {unforeseen:?}");
    }
    t.differ == 0 && unforeseen.is_empty()
}

/// `aky-play check floors [--only NAME]`: one JSON line per position, then the counts.
pub fn check_floors(args: &[String]) -> bool {
    let a = Args::parse(args);
    let only = args.iter().position(|x| x == "--only").map(|_| a.req("only"));
    let (mut n, mut same, mut failed) = (0, 0, 0);
    for p in crate::support::positions().iter().filter(|p| p.only_here.is_none() && only.is_none_or(|o| p.name == o)) {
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

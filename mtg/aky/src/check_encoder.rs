//! `check encoder` and `check golden` (`check.rs`): real phase games, and at every
//! decision a seat is asked, phase's own inputs against ours made from the same
//! position by `from_phase::view`.
//!
//! What is compared: the kind, the action ids, every byte of the observation, the
//! sparse ids (sorted: phase writes them in the order of a hash map), every byte of
//! every row, the critic's inputs, the heuristic's scores to the bit, the order of the
//! creatures and each one as combat sees it, and at a damage split the list of
//! options (`steps::splits`). Each decision is compared as it was asked, with the
//! floor's advice and strikes, and one asked without a floor once more as if it had
//! one, with advice made up: the answer and advice bytes of every option.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use engine::game::combat::AttackTarget;
use engine::types::game_state::{CombatDamageAssignmentMode, WaitingFor};
use engine::types::identifiers::ObjectId;
use mtg_ai::combat::{self, Declaration, Fighter, Prompt, To};
use mtg_ai::encoder::Encoder;
use mtg_ai::floor::Why;
use mtg_ai::play::{combat_obs, PlayDecision, PlayGame, D_ACT, D_HIDDEN, D_OBS};
use rand08::rngs::SmallRng;
use rand08::{Rng, SeedableRng};
use selfplay::game::Game;

use crate::act::Act;
use crate::check::EXPECTED;
use crate::encode::Decision;
use crate::names::HIDDEN;
use crate::support::{diff, dropped_numbers, test_file, Golden};
use crate::view::{Obj, View, Zone};
use crate::{from_phase, steps};

/// What a decision gives a net, whichever encoder made it; sparse ids sorted.
#[derive(Debug, PartialEq)]
pub struct Bytes {
    pub obs: Vec<u8>,
    pub sparse: Vec<u32>,
    pub rows: Vec<u8>,
    pub hidden: Vec<u8>,
    pub hidden_sparse: Vec<u32>,
}

impl Bytes {
    pub fn of(d: &impl Encoder) -> Bytes {
        let (mut legal, mut obs, mut sparse) = (Vec::new(), vec![0; D_OBS], Vec::new());
        d.legal(&mut legal);
        d.encode(&mut obs);
        d.encode_sparse(&mut sparse);
        let mut rows = vec![0; legal.len() * D_ACT];
        d.action_features(&legal, &mut rows);
        let (mut hidden, mut hidden_sparse) = (vec![0; D_HIDDEN], Vec::new());
        d.encode_hidden(&mut hidden);
        d.encode_hidden_sparse(&mut hidden_sparse);
        sparse.sort();
        hidden_sparse.sort();
        Bytes { obs, sparse, rows, hidden, hidden_sparse }
    }
}

/// The options taken in a declaration before the open step, `start` being its first.
pub fn taken(now: &Declaration, start: &Declaration) -> Result<Vec<usize>, String> {
    let (mut at, mut out) = (start.clone(), Vec::new());
    while at.asked() != now.asked() {
        let x = at.asked().ok_or("the declaration ends before the open step")?;
        let attack = now.attacks().iter().find(|a| a.0 == x).map(|a| To::Attack(a.1));
        let to = attack.or(now.blocks().iter().find(|b| b.0 == x).map(|b| To::Block(b.1))).unwrap_or(To::Stay);
        let k = at.options().iter().position(|o| *o == to).ok_or_else(|| format!("creature {} hasn't the option {to:?}", x.0))?;
        out.push(k);
        at.choose(k);
    }
    Ok(out)
}

/// Why ours can't be made: a kind of `from_phase`'s errors, or a fault.
enum No {
    Cant(String),
    Wrong(String),
}

/// Our decision for one of phase's, with its advice and strikes, rows as phase
/// writes them.
fn ours(d: &PlayDecision) -> Result<Decision, No> {
    let view = from_phase::view(d).map_err(No::Cant)?;
    let step = match &d.step {
        None => None,
        Some(now) => {
            let mut s = steps::start(&view).ok_or_else(|| No::Wrong("no creature to ask about".into()))?;
            for k in taken(now, &s).map_err(No::Wrong)? {
                s.choose(k);
            }
            if (s.attacks(), s.blocks()) != (now.attacks(), now.blocks()) {
                return Err(No::Wrong("the declaration so far is another".into()));
            }
            Some(s)
        }
    };
    let mut o = Decision::new(Arc::new(view), d.mode, step);
    if o.len() != d.ids.len() {
        return Err(No::Wrong(format!("{} options, phase has {}", o.len(), d.ids.len())));
    }
    o.like_phase = true;
    o.advice = d.advice.clone();
    o.ids.iter_mut().zip(&d.ids).filter(|(_, there)| **there == u16::MAX).for_each(|(id, _)| *id = u16::MAX);
    Ok(o)
}

/// Where two lists of bytes differ, as "place: ours | phase's", the first few.
fn bytes(ours: &[u8], theirs: &[u8], per_row: usize) -> String {
    let at: Vec<usize> = (0..ours.len().max(theirs.len())).filter(|&i| ours.get(i) != theirs.get(i)).collect();
    let one = |i: &usize| {
        let place = if per_row > 0 { format!("row {} byte {}", i / per_row, i % per_row) } else { format!("byte {i}") };
        format!("{place}: {:?} | {:?}", ours.get(*i), theirs.get(*i))
    };
    format!("{} places, {}", at.len(), at.iter().take(6).map(one).collect::<Vec<_>>().join(", "))
}

/// What differs between the two encoders at a decision, in words.
fn differ(d: &PlayDecision, o: &Decision, a: &Bytes, b: &Bytes) -> Vec<String> {
    let mut out = o.view.faults();
    let mut found = Vec::new();
    let mut add = |same: bool, how: &dyn Fn() -> String| {
        if !same {
            found.push(how());
        }
    };
    add(o.kind() == d.kind(), &|| format!("kind: {} | {}", o.kind(), d.kind()));
    add(o.ids == d.ids, &|| format!("ids: {:?} | {:?}", o.ids, d.ids));
    let bits = |s: &[f32]| s.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    add(bits(&o.heuristic) == bits(&d.heuristic), &|| format!("scores: {:?} | {:?}", o.heuristic, d.heuristic));
    add(a.obs == b.obs, &|| format!("observation: {}", bytes(&a.obs, &b.obs, 0)));
    add(a.sparse == b.sparse, &|| format!("sparse ids: {:?} | {:?}", a.sparse, b.sparse));
    add(a.rows == b.rows, &|| format!("rows: {}", bytes(&a.rows, &b.rows, D_ACT)));
    add(a.hidden == b.hidden, &|| format!("hidden: {:?} | {:?}", a.hidden, b.hidden));
    add(a.hidden_sparse == b.hidden_sparse, &|| format!("hidden sparse ids: {:?} | {:?}", a.hidden_sparse, b.hidden_sparse));
    for seat in [0, 1] {
        let here: Vec<Fighter> = o.view.creatures(seat).map(steps::fighter).collect();
        let there: Vec<Fighter> = combat::creatures(&d.view, engine::types::player::PlayerId(seat)).into_iter().map(Fighter::new).collect();
        add(here == there, &|| format!("creatures of seat {seat}: {here:?} | {there:?}"));
    }
    if let (Some(a), Some(b)) = (&o.step, &d.step) {
        out.extend(prompts(a.prompt(), b.prompt()));
    }
    if let (WaitingFor::AssignCombatDamage { trample, assignment_modes, .. }, Some(split)) = (&d.view.waiting_for, &o.view.ask.split) {
        let free = assignment_modes.contains(&CombatDamageAssignmentMode::AsThoughUnblocked);
        let list = steps::splits(split, false, trample.is_some(), free);
        add(list == o.view.options, &|| format!("splits: {list:?} | {:?}", o.view.options));
    }
    out.extend(found);
    out
}

/// The planeswalkers that may be attacked.
fn walkers(p: &Prompt) -> BTreeSet<u64> {
    let walker = |t: &To| match t {
        To::Attack(AttackTarget::Planeswalker(x)) => Some(x.0),
        _ => None,
    };
    p.asks.iter().flat_map(|a| a.1.iter().filter_map(walker)).collect()
}

/// What differs in the fixed parts of a declaration: all of `Prompt`, also what no byte
/// of this decision shows. Lists in which the order says nothing are sorted; an attacker
/// that takes one blocker, like most, has no entry in ours. phase notes the loyalty of
/// every card that has one, wherever it lies; read is that of planeswalkers that can be
/// attacked, so those are compared.
fn prompts(ours: &Prompt, theirs: &Prompt) -> Vec<String> {
    let text = |p: &Prompt| {
        let sorted = |l: &[ObjectId]| l.iter().map(|x| x.0).collect::<BTreeSet<_>>();
        let map = |m: &HashMap<ObjectId, u32>| m.iter().map(|(x, n)| (x.0, *n)).collect::<BTreeMap<_, _>>();
        let mut needs = map(&p.needs);
        needs.retain(|_, n| *n != 1);
        let mut loyalty = map(&p.loyalty);
        loyalty.retain(|x, _| walkers(p).contains(x));
        [
            ("who", format!("{:?} {} {} {}", p.me, p.blocking, p.my_life, p.their_life)),
            ("asks", format!("{:?}", p.asks)),
            ("mine", format!("{:?}", p.mine)),
            ("theirs", format!("{:?}", p.theirs)),
            ("stops_mine", format!("{:?}", p.stops_mine)),
            ("stops_theirs", format!("{:?}", p.stops_theirs)),
            ("needs", format!("{needs:?}")),
            ("at_me", format!("{:?}", sorted(&p.at_me))),
            ("attackers", format!("{:?}", sorted(&p.attackers))),
            ("pinned", format!("{:?}", sorted(&p.pinned))),
            ("loyalty", format!("{loyalty:?}")),
        ]
    };
    text(ours).into_iter().zip(text(theirs)).filter(|(a, b)| a != b).map(|(a, b)| format!("declaration, {}: {} | {}", a.0, a.1, b.1)).collect()
}

/// Rare things a decision has that a fault could hide behind: counted, so that a clean
/// run says how often it has met them.
fn rare(d: &PlayDecision, v: &View) -> Vec<&'static str> {
    let free = matches!(&d.view.waiting_for, WaitingFor::AssignCombatDamage { assignment_modes, .. } if assignment_modes.contains(&CombatDamageAssignmentMode::AsThoughUnblocked));
    let mine = |o: &Obj| o.owner == v.me && v.deck.iter().any(|(n, _)| *n == o.name);
    let p = d.step.as_ref().map(Declaration::prompt);
    [
        ("a creature that can't attack", p.is_some_and(|p| !p.pinned.is_empty())),
        ("an attacker that takes two blockers", p.is_some_and(|p| p.needs.values().any(|n| *n > 1))),
        ("a planeswalker that can be attacked", p.is_some_and(|p| !walkers(p).is_empty())),
        ("damage as though unblocked", free),
        ("a token of a card in the deck", v.objs.iter().any(|o| o.token && mine(o))),
        ("a card under another's control", v.objs.iter().any(|o| o.on_battlefield() && o.owner != o.controller)),
        ("the same in exile", v.objs.iter().any(|o| o.zone == Zone::Exile && o.owner != o.controller)),
        ("an emblem", v.objs.iter().any(|o| o.zone == Zone::Command)),
        ("a hidden card", v.objs.iter().any(|o| o.name.text == HIDDEN)),
    ]
    .into_iter()
    .filter_map(|(name, holds)| holds.then_some(name))
    .collect()
}

/// The variant of an option, for counting what has been seen.
fn variant(a: &Act) -> String {
    let text = format!("{a:?}");
    match a {
        Act::Other(o) => format!("Other {}", o.kind.0),
        _ => text.split(['(', ' ', '{']).next().unwrap_or_default().to_string(),
    }
}

/// Counts over all games.
#[derive(Default, serde::Serialize)]
struct Tally {
    games: usize,
    decisions: usize,
    rows: usize,
    /// Decisions at a step of an attack or block; with advice; with options struck.
    steps: usize,
    advised: usize,
    struck: usize,
    /// Compared once more as if a floor judged them.
    as_floor: usize,
    /// Decisions whose position, read anew by `from_phase::position`, gave the same view.
    positions: usize,
    /// Rows in which phase leaves out a number that a game here writes.
    dropped_numbers: usize,
    /// Options without an id.
    unnamed: usize,
    questions: BTreeMap<String, usize>,
    /// Decisions in which an option of this kind was compared.
    options: BTreeMap<String, usize>,
    advice: BTreeMap<&'static str, usize>,
    /// Decisions with something rare in them (`rare`).
    rare: BTreeMap<&'static str, usize>,
    /// Decisions a view can't hold, by kind.
    cant: BTreeMap<String, usize>,
    /// Decisions with a difference.
    wrong: usize,
    /// Nanoseconds: both encoders write all inputs of a decision, from what they hold.
    #[serde(skip)]
    ns: [u128; 2],
    /// Of the encoding here: ids and scores, made when the decision is.
    #[serde(skip)]
    ns_new: u128,
    /// The first differences and each kind's first example.
    #[serde(skip)]
    examples: Vec<String>,
}

impl Tally {
    fn add(&mut self, t: Tally) {
        self.games += t.games;
        self.decisions += t.decisions;
        self.rows += t.rows;
        self.steps += t.steps;
        self.advised += t.advised;
        self.struck += t.struck;
        self.as_floor += t.as_floor;
        self.positions += t.positions;
        self.dropped_numbers += t.dropped_numbers;
        self.unnamed += t.unnamed;
        self.wrong += t.wrong;
        self.ns_new += t.ns_new;
        self.ns.iter_mut().zip(t.ns).for_each(|(a, b)| *a += b);
        for (to, from) in [(&mut self.questions, t.questions), (&mut self.options, t.options), (&mut self.cant, t.cant)] {
            from.into_iter().for_each(|(k, n)| *to.entry(k).or_default() += n);
        }
        t.advice.into_iter().for_each(|(k, n)| *self.advice.entry(k).or_default() += n);
        t.rare.into_iter().for_each(|(k, n)| *self.rare.entry(k).or_default() += n);
        self.examples.extend(t.examples);
    }

    /// One decision as it was asked. Returns our side, for more tests with it.
    fn compare(&mut self, d: &PlayDecision, at: &str) -> Option<Decision> {
        self.decisions += 1;
        let o = match ours(d) {
            Ok(o) => o,
            Err(No::Cant(why)) => {
                let kind = why.split(':').next().unwrap_or_default().to_string();
                let n = self.cant.entry(kind.clone()).or_default();
                *n += 1;
                if *n == 1 && !EXPECTED.iter().any(|e| e.0 == kind) {
                    self.examples.push(format!("{at}: {why}"));
                }
                return None;
            }
            Err(No::Wrong(why)) => {
                self.fail(at, vec![why]);
                return None;
            }
        };
        let t = Instant::now();
        let a = Bytes::of(&o);
        let between = Instant::now();
        let b = Bytes::of(d);
        self.ns[0] += (between - t).as_nanos();
        self.ns[1] += between.elapsed().as_nanos();
        let t = Instant::now();
        std::hint::black_box(Decision::new(Arc::clone(&o.view), o.mode, o.step.clone()));
        self.ns_new += t.elapsed().as_nanos();
        let wrong = differ(d, &o, &a, &b);
        if !wrong.is_empty() {
            self.fail(at, wrong);
        }
        self.rows += o.live();
        self.steps += usize::from(o.step.is_some());
        self.advised += usize::from(o.advice.iter().any(Option::is_some));
        self.struck += usize::from(o.live() + o.unnamed < o.len());
        self.unnamed += o.unnamed;
        *self.questions.entry(format!("{:?}", o.view.ask.waiting)).or_default() += 1;
        rare(d, &o.view).into_iter().for_each(|k| *self.rare.entry(k).or_default() += 1);
        o.advice.iter().flatten().for_each(|w| *self.advice.entry(w.name()).or_default() += 1);
        let mut kinds: Vec<String> = o.view.options.iter().map(variant).collect();
        kinds.sort();
        kinds.dedup();
        kinds.into_iter().for_each(|k| *self.options.entry(k).or_default() += 1);
        Some(o)
    }

    fn fail(&mut self, at: &str, wrong: Vec<String>) {
        self.wrong += 1;
        if self.examples.len() < 40 {
            self.examples.push(format!("{at}:\n  {}", wrong.join("\n  ")));
        }
    }
}

/// How the seats are asked and who plays them, by the game's number: (mode, share of
/// random moves; the others are the heuristic's best) per seat.
fn players(deal: u64) -> [(u8, f64); 2] {
    match deal % 6 {
        0 => [(combat::STEPS, 1.0); 2],
        1 => [(combat::STEPS, 0.1); 2],
        2 => [(combat::FLOOR, 1.0); 2],
        3 => [(combat::FLOOR, 0.1); 2],
        4 => [(combat::FLOOR, 0.1), (combat::STEPS, 1.0)],
        _ => [(combat::STEPS, 0.1), (combat::FLOOR, 1.0)],
    }
}

/// One phase game; `each` sees every decision a seat is asked, with its number.
fn play(deal: u64, each: &mut dyn FnMut(&PlayGame, &PlayDecision, usize, &mut SmallRng)) {
    let mut rng = SmallRng::seed_from_u64(deal ^ 0xE4C0);
    let mut g = PlayGame::new(2, deal);
    let who = players(deal);
    (0..2).for_each(|s| g.set_mode(s, who[usize::from(s)].0));
    let mut k = 0;
    while let Some(seat) = g.to_move() {
        let d = g.decision();
        each(&g, d, k, &mut rng);
        let live: Vec<usize> = (0..d.ids.len()).filter(|&i| d.ids[i] != u16::MAX).collect();
        let i = if rng.gen_bool(who[usize::from(seat)].1) {
            live[rng.gen_range(0..live.len())]
        } else {
            live.iter().copied().rev().max_by(|&a, &b| d.heuristic[a].total_cmp(&d.heuristic[b])).expect("an option")
        };
        let id = d.ids[i];
        g.apply(id);
        k += 1;
    }
}

/// The decision as a floor would have left it: every option with a reason against it
/// or none, by chance.
fn as_floor(d: &PlayDecision, rng: &mut SmallRng) -> PlayDecision {
    let mut d = d.clone();
    d.mode = combat::FLOOR;
    d.advice = d.ids.iter().map(|_| rng.gen_bool(0.5).then(|| Why::ALL[rng.gen_range(0..Why::ALL.len())])).collect();
    d
}

/// `from_phase::position` at a decision: the same view as from the decision, but for the
/// opponent's hand. It is asked with a world the seat may play on in: the game's own
/// state with the hidden cards dealt anew. What the seat sees (`d.view`) would not do:
/// phase's filter drops which abilities have been used up and who may look at a card.
/// False if it can't be asked: a later step of a declaration, in which the creatures
/// before this one stay out.
fn again(g: &PlayGame, d: &PlayDecision, o: &Decision) -> Result<bool, Vec<String>> {
    if d.step.as_ref().is_some_and(|s| steps::start(&o.view).is_none_or(|t| t.asked() != s.asked())) {
        return Ok(false);
    }
    let mut p = from_phase::position(&g.world(), d.me, &d.deck).map_err(|e| vec![e])?;
    p.opp_hand.clone_from(&o.view.opp_hand);
    if p == *o.view { Ok(true) } else { Err(diff(&p, &o.view)) }
}

fn compare_game(deal: u64) -> Tally {
    let mut t = Tally { games: 1, ..Tally::default() };
    play(deal, &mut |g, d, k, rng| {
        let at = format!("game {deal} decision {k} {}", format!("{:.60?}", d.view.waiting_for).chars().take(60).collect::<String>());
        let Some(mut o) = t.compare(d, &at) else { return };
        if d.mode != combat::FLOOR {
            let f = as_floor(d, rng);
            (o.mode, o.advice) = (f.mode, f.advice.clone());
            let (a, b) = (Bytes::of(&o), Bytes::of(&f));
            t.as_floor += 1;
            if a != b {
                t.fail(&format!("{at}, as with a floor"), vec![bytes(&a.rows, &b.rows, D_ACT)]);
            }
        }
        // Only where the game asks as `position` does: in steps, from the first one.
        if d.mode == combat::STEPS && d.step.as_ref().is_none_or(|s| s.attacks().is_empty() && s.blocks().is_empty()) {
            match again(g, d, &o) {
                Ok(true) => t.positions += 1,
                Ok(false) => {}
                Err(wrong) => t.fail(&format!("{at}, by its position"), wrong),
            }
        }
        t.dropped_numbers += dropped_numbers(&o);
    });
    t
}

/// "--name N" for each name, with its default. Anything else ends the program.
fn numbers<const N: usize>(args: &[String], names: [(&str, u64); N]) -> [u64; N] {
    let mut out = names.map(|n| n.1);
    let mut args = args.iter();
    while let Some(a) = args.next() {
        let k = names.iter().position(|n| a.strip_prefix("--") == Some(n.0));
        match (k, args.next().and_then(|n| n.parse().ok())) {
            (Some(k), Some(n)) => out[k] = n,
            _ => {
                eprintln!("aky-play check: {a}? It takes {}, each with a number", names.map(|n| format!("--{}", n.0)).join(", "));
                std::process::exit(2);
            }
        }
    }
    out
}

/// Runs `one` for games `seed..seed + games` on `threads` threads and hands each result to
/// `done`, one at a time. A game that panics is an `Err` with its number.
fn in_parallel<T: Send>(seed: u64, games: u64, threads: u64, one: impl Fn(u64) -> T + Sync, done: impl FnMut(u64, Result<T, String>) + Send) {
    let (next, done) = (AtomicU64::new(seed), Mutex::new(done));
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            // phase's states are deep: the default stack of a thread is small for them.
            let work = || loop {
                let deal = next.fetch_add(1, Ordering::Relaxed);
                if deal >= seed + games {
                    break;
                }
                let r = catch_unwind(AssertUnwindSafe(|| one(deal))).map_err(|e| {
                    let text = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
                    format!("game {deal}: panic: {}", text.unwrap_or_default())
                });
                (done.lock().expect("no panic while counting"))(deal, r);
            };
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, work).expect("a thread");
        }
    });
}

/// `check encoder --games N [--seed S] [--threads T]`. Counts so far go to stderr every
/// 50 games, the total to stdout.
pub fn encoder(args: &[String]) {
    let [games, seed, threads] = numbers(args, [("games", 2000), ("seed", 0), ("threads", 3)]);
    let mut total = Tally::default();
    let mut panics = Vec::new();
    let line = |t: &Tally| {
        let mut v = serde_json::to_value(t).expect("counts");
        let per = |ns: u128| (ns as f64 / t.decisions.max(1) as f64 / 10.0).round() / 100.0;
        v["combat_obs"] = combat_obs().into();
        v["us_per_decision"] = serde_json::json!({"ids_and_scores": per(t.ns_new), "inputs": per(t.ns[0]), "phase_inputs": per(t.ns[1])});
        v.to_string()
    };
    in_parallel(seed, games, threads, compare_game, |_, r: Result<Tally, String>| {
        match r {
            Ok(t) => {
                t.examples.iter().for_each(|e| eprintln!("{e}"));
                total.add(t);
            }
            Err(e) => {
                eprintln!("{e}");
                panics.push(e);
            }
        }
        if (total.games + panics.len()) % 50 == 0 {
            eprintln!("{}", line(&total));
        }
    });
    println!("{}", line(&total));
    let strange: Vec<&String> = total.cant.keys().filter(|k| !EXPECTED.iter().any(|e| e.0 == *k)).collect();
    if total.wrong == 0 && strange.is_empty() && panics.is_empty() {
        return println!("ok");
    }
    println!("{} of {} decisions differ; kinds a view can't hold and that nobody expects: {strange:?}; {} games panicked", total.wrong, total.decisions, panics.len());
    total.examples.iter().chain(&panics).take(20).for_each(|e| println!("{e}"));
    std::process::exit(1);
}

/// What a decision has that the golden file must hold, and how many of each.
fn rarities(d: &PlayDecision, g: &Golden, o: &Decision) -> Vec<(String, usize)> {
    let v = &g.view;
    let mut out = vec![(format!("ask {:?} {}", v.ask.waiting, g.mode), 3)];
    out.extend(v.options.iter().map(|a| (format!("option {}", variant(a)), 2)));
    out.extend(g.advice.iter().flatten().map(|w| (format!("advice {w}"), 3)));
    let creatures = |s: u8| v.creatures(s).len();
    for (name, holds, n) in [
        ("struck", !g.struck.is_empty(), 12),
        ("first step of an attack", d.step.as_ref().is_some_and(|s| !s.is_block()) && g.steps.is_empty(), 6),
        ("later step of an attack", d.step.as_ref().is_some_and(|s| !s.is_block()) && g.steps.len() > 1, 12),
        ("first step of a block", d.step.as_ref().is_some_and(|s| s.is_block()) && g.steps.is_empty(), 6),
        ("later step of a block", d.step.as_ref().is_some_and(|s| s.is_block()) && g.steps.len() > 1, 12),
        ("two blockers needed", v.declare.as_ref().is_some_and(|d| d.blocking && !d.needs.is_empty()), 3),
        ("a planeswalker to attack", v.declare.as_ref().is_some_and(|d| !d.blocking && d.asks.iter().any(|a| a.1.len() > 1)), 3),
        ("a planeswalker attacked", v.attackers().iter().any(|a| a.at.is_some()), 2),
        ("blocks", !v.ask.waiting.name().starts_with("Declare") && v.attackers().iter().any(|a| !a.blockers.is_empty()), 4),
        ("a number phase drops", o.like_phase && g.mode == combat::FLOOR && dropped_numbers(o) > 0, 6),
        ("a creature targeted before", v.ask.before.is_some(), 3),
        ("a hidden card", v.objs.iter().any(|o| o.name.text == HIDDEN), 2),
        ("an emblem", v.objs.iter().any(|o| o.zone == Zone::Command), 2),
        ("a copy or token with counters", v.objs.iter().any(|o| o.token && o.counters > 0), 2),
        ("a source that is gone", v.stack.iter().any(|e| e.name.is_none()), 2),
        ("an ability on the stack", v.stack.iter().any(|e| e.name.is_some() && e.source.and_then(|s| v.obj(s)).is_some_and(|o| o.zone != Zone::Stack)), 3),
        ("more creatures than places", creatures(0).max(creatures(1)) > 12, 2),
        ("more options than places", o.unnamed > 0, 1),
        ("negative power", v.objs.iter().any(|o| o.on_battlefield() && o.power < 0), 2),
    ] {
        if holds {
            out.push((name.to_string(), n));
        }
    }
    out
}

/// `check golden [--games N] [--seed S] [--threads T]`: writes `tests/golden/encoder.jsonl`.
/// For each rare thing the shortest lines that have it, so the file stays small. Lines
/// go in only if our encoder agrees: the file is for later changes, `check encoder` says
/// whether the encoder is right.
pub fn golden(args: &[String]) {
    let [games, seed, threads] = numbers(args, [("games", 300), ("seed", 0), ("threads", 3)]);
    assert!(!combat_obs(), "make the file without MTG_COMBAT_OBS");
    type Line = (usize, u64, usize, String);
    let mut best: BTreeMap<String, Vec<Line>> = BTreeMap::new();
    let (mut wrong, mut wanted) = (Vec::new(), BTreeMap::new());
    let one = |deal: u64| {
        let mut out: Vec<(Vec<(String, usize)>, Line)> = Vec::new();
        play(deal, &mut |_, d, k, rng| {
            let asked = [Some(d.clone()), (d.mode != combat::FLOOR && k % 4 == 0).then(|| as_floor(d, rng))];
            for d in asked.iter().flatten() {
                let Ok(o) = ours(d) else { continue };
                let steps = d.step.as_ref().map_or(Ok(Vec::new()), |s| taken(s, &steps::start(&o.view).expect("a declaration"))).expect("the steps so far");
                let g = Golden::of(d, &steps).expect("a view, since ours was made");
                let text = serde_json::to_string(&g).expect("JSON");
                out.push((rarities(d, &g, &o), (text.len(), deal, k, text)));
            }
        });
        out
    };
    let mut n = 0;
    in_parallel(seed, games, threads, one, |_, r| {
        n += 1;
        match r {
            Ok(lines) => {
                for (names, line) in lines {
                    for (name, most) in names {
                        wanted.insert(name.clone(), most);
                        let list = best.entry(name).or_default();
                        let at = list.partition_point(|l| *l < line);
                        if at < most && !list.contains(&line) {
                            list.insert(at, line.clone());
                            list.truncate(most);
                        }
                    }
                }
            }
            Err(e) => wrong.push(e),
        }
        if n % 20 == 0 {
            eprintln!("{n} games, {} rare things, {} short of what is wanted", best.len(), best.iter().filter(|(k, l)| l.len() < wanted[*k]).count());
        }
    });
    let mut lines: Vec<Line> = best.values().flatten().cloned().collect();
    lines.sort_by(|a, b| (a.1, a.2, &a.3).cmp(&(b.1, b.2, &b.3)));
    lines.dedup();
    for l in &lines {
        let g: Golden = serde_json::from_str(&l.3).expect("the line just written");
        wrong.extend(g.check().unwrap_or_else(|e| vec![e]).into_iter().map(|w| format!("game {} decision {}: {w}", l.1, l.2)));
    }
    let held: BTreeMap<&String, usize> = best.iter().map(|(k, l)| (k, l.len())).collect();
    println!("{}", serde_json::json!({"games": n, "lines": lines.len(), "bytes": lines.iter().map(|l| l.0 + 1).sum::<usize>(), "held": held}));
    if !wrong.is_empty() {
        println!("nothing written:\n{}", wrong.join("\n"));
        std::process::exit(1);
    }
    let path = test_file("golden/encoder.jsonl");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    std::fs::write(&path, lines.into_iter().map(|l| l.3 + "\n").collect::<String>()).expect("the file");
    println!("ok: {}", path.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differences_are_told_by_row_and_byte() {
        let (a, mut b) = (vec![0u8; 2 * D_ACT], vec![0u8; 2 * D_ACT]);
        b[D_ACT + 104] = 1;
        assert_eq!(bytes(&a, &b, D_ACT), "1 places, row 1 byte 104: Some(0) | Some(1)");
        assert_eq!(bytes(&a[..1], &[], 0), "1 places, byte 0: Some(0) | None");
    }
}

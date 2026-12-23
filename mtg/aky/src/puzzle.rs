//! The puzzles (`mtg/puzzles/*.json`) on this engine: the same files, goals,
//! seeds and summary as `room puzzles` (`mtg_room::puzzle`), so that the two
//! results can be laid side by side.
//!
//! ```text
//! aky-play puzzles --file F.json --agents A[,B] --out-dir DIR [--runs 3] [--seed 1] [--threads 3]
//! ```
//!
//! The agent under test sits in seat 0; run r of puzzle p has the seed
//! `seed * 1_000_003 + r * 7919 + p` (wrapping), as there. Agents, for either seat:
//!
//! - `floor`: the floor with its advice followed, then the heuristic's scores
//!   (`mtg_ai::floor::pick`), as the room's agent of that name. `floor:random`:
//!   at random among what is left. (`bot:floor` of an arena follows the facts only.)
//! - `net:SPEC`: a net as in an arena (`net:PATH@T`), in its own mode.
//! - `heuristic`, `random`; `allin`: attacks the player with everything, never
//!   blocks, passes otherwise (`mtg_ai::floor::AllInAgent`).
//!
//! It writes `DIR/puzzles-summary.json` in `room puzzles`' format, `{agent:
//! {"solved", "puzzles": [{"puzzle", "passed", "runs", "goals"}]}}`, prints it, and
//! `DIR/puzzles-AGENT.jsonl` with one line per run, written as the runs end and put in
//! order at the end: puzzle, run, seed, what it ended with, and per decision the options
//! in words, what the floor made of them and the choice.
//! A puzzle with a card the engine doesn't have counts as not solved and says so
//! ("missing" in its row).

use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use antikythera_core::card::{CardPool, CardType};
use antikythera_core::engine::{PlayerSetup, Setup, SetupPermanent};
use antikythera_core::ids::PlayerId;
use mtg_ai::combat::{self, To};
use mtg_ai::floor::{pick, Verdict, Why};
use mtg_room::puzzle::{deck, load_puzzles, Puzzle, Side};
use rand::Rng as _;
use rand_chacha::rand_core::SeedableRng as _;
use rand_chacha::ChaCha8Rng;
use selfplay::cli::{die, Agent, Args};
use selfplay::game::Game as _;

use crate::act::Act;
use crate::encode::Decision;
use crate::floor::Trouble;
use crate::game::AkyGame;
use crate::layer::Layer;
use crate::speed::mix;
use crate::{cards, eng, words};

/// Stack of a thread that plays.
const STACK: usize = 64 << 20;

/// Cards of the puzzle the engine doesn't have, each once.
pub fn missing(p: &Puzzle, pool: &CardPool) -> Vec<String> {
    let mut gone: Vec<String> = [&p.me, &p.opp].into_iter().flat_map(deck).filter(|n| pool.lookup(n).is_none()).collect();
    gone.sort();
    gone.dedup();
    gone
}

/// The position on this engine: `Setup` (engine-decisions.md 1.1) with the cards
/// of `mtg_room::puzzle::deck`, the rest of the library shuffled by `seed`, life
/// 20 unless given, `turn`, the active side, at the first priority of the first
/// main phase. Nobody is summoning sick, no land has been played, as on phase.
/// `Err`: a card the engine doesn't have, or a Setup it can't make, in words.
pub fn build(p: &Puzzle, seed: u64) -> Result<Layer, String> {
    Ok(Layer::new(eng::start_from(cards::cards().pool.clone(), &setup(p, &cards::cards().pool, seed)?)))
}

fn setup(p: &Puzzle, pool: &CardPool, seed: u64) -> Result<Setup, String> {
    let gone = missing(p, pool);
    if !gone.is_empty() {
        return Err(format!("the engine doesn't have {}", gone.join(", ")));
    }
    let cards = |names: &[String]| names.iter().map(|n| pool.lookup(n).expect("not missing")).collect::<Vec<_>>();
    let player = |side: &Side, seat: u64| {
        let mut library = cards(&deck(side)[side.hand.len() + side.battlefield.len() + side.graveyard.len()..]);
        for i in (1..library.len()).rev() {
            library.swap(i, (mix(mix(seed ^ mix(seat)) ^ i as u64) % (i as u64 + 1)) as usize);
        }
        let on = side.battlefield.iter().zip(cards(&side.battlefield.iter().map(|c| c.name().to_string()).collect::<Vec<_>>()));
        PlayerSetup {
            life: side.life.unwrap_or(20),
            hand: cards(&side.hand),
            graveyard: cards(&side.graveyard),
            battlefield: on.map(|(c, def)| SetupPermanent { tapped: c.tapped(), ..SetupPermanent::new(def) }).collect(),
            library,
            ..PlayerSetup::default()
        }
    };
    Ok(Setup {
        players: vec![player(&p.me, 0), player(&p.opp, 1)],
        turn_number: p.turn,
        active_player: PlayerId(u8::from(p.active == "opp")),
        step: antikythera_core::turn::Step::PrecombatMain,
        seed,
        logging: false,
        opening_hand: false,
    })
}

/// One decision of the seat under test, for the goals `open:` and `open-at:`.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Seen {
    /// phase's name of the question.
    pub waiting: String,
    /// `words::option` per option.
    pub options: Vec<String>,
    /// Per option: the floor has nothing against it (nor plays another).
    pub open: Vec<bool>,
    pub chosen: usize,
}

impl Seen {
    pub fn new(waiting: String, options: Vec<String>, v: &Verdict, chosen: usize) -> Seen {
        let open = (0..options.len()).map(|i| v.why(i).is_none()).collect();
        Seen { waiting, options, open, chosen }
    }

    /// The floor left it to the player, who took one of two or more open options
    /// (`mtg_ai::floor::audit`'s "open:" note).
    fn left_open(&self) -> bool {
        self.open[self.chosen] && self.open.iter().filter(|x| **x).count() >= 2
    }
}

/// A permanent at the end of a run.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Perm {
    pub controller: u8,
    pub name: String,
    pub land: bool,
    /// Creatures only.
    pub pt: Option<(i32, i32)>,
}

/// What the goals ask of the finished game.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct End {
    pub winner: Option<u8>,
    /// It ended in a panic, or the engine refused a move: no goal is met.
    pub fault: bool,
    /// Of the seat under test.
    pub life: i32,
    pub hand: Vec<String>,
    pub battlefield: Vec<Perm>,
    /// Lands it started with.
    pub lands_then: usize,
}

impl End {
    /// `over`: the game was over by the rules within the puzzle's turns.
    fn of(p: &Puzzle, g: &AkyGame, over: bool) -> End {
        let stats = g.stats().expect("statistics");
        let fault = stats["refused"] != 0 || matches!(stats["end"].as_str(), Some("panic" | "rejected"));
        let land = |n: &str| cards::cards().pool.lookup(n).is_some_and(|c| cards::cards().pool.get(c).types.contains(CardType::Land));
        g.with_layer(|l| {
            let s = eng::shown(&l.engine);
            let perm = |&id: &antikythera_core::ids::ObjId| {
                let (c, name) = (s.characteristics(id), s.name_of(id).to_string());
                let creature = c.as_ref().filter(|c| c.types.contains(CardType::Creature));
                Perm { controller: s.objects[id].controller.0, land: land(&name), pt: creature.map(|c| (c.power.into(), c.toughness.into())), name }
            };
            End {
                winner: stats["winner"].as_u64().map(|w| w as u8).filter(|_| over),
                fault,
                life: s.players[0].life,
                hand: s.players[0].hand.iter().map(|&id| s.name_of(id).to_string()).collect(),
                battlefield: s.battlefield.iter().map(perm).collect(),
                lands_then: p.me.battlefield.iter().filter(|c| land(c.name())).count(),
            }
        })
    }
}

const GOALS: [&str; 10] = ["win", "survive", "land", "cast", "keep", "kill", "alive", "pt", "open", "open-at"];

/// Each goal and whether the finished game met it: `mtg_room::puzzle::grade` goal
/// by goal (win, survive, land, cast, keep, kill, alive, pt, open, open-at). A game
/// that ended in a panic or with a refused move meets none.
///
/// `open:A|B`: a decision left at least two options open, and among those one naming A
/// and one naming B. `open-at:W`: the same for a decision waiting for W; an attack or
/// block counts where some creature's step had two open options. A goal of another
/// name is an error, never a goal that isn't met ([`main`] looks before it plays).
pub fn grade(p: &Puzzle, end: &End, seen: &[Seen]) -> Vec<(String, bool)> {
    let on = |side: u8, name: &str| end.battlefield.iter().filter(|o| o.controller == side && o.name == name).count();
    let start_on = |side: &Side, name: &str| side.battlefield.iter().filter(|c| c.name() == name).count();
    let count = |list: &[String], name: &str| list.iter().filter(|n| *n == name).count();
    let open = || seen.iter().filter(|d| d.left_open());
    let goal = |g: &String| {
        let (kind, arg) = g.split_once(':').unwrap_or((g, ""));
        let kept = || count(&end.hand, arg) >= count(&p.me.hand, arg);
        let ok = match kind {
            "win" => end.winner == Some(0),
            "survive" => end.winner != Some(1) && end.life > 0,
            "land" => end.battlefield.iter().filter(|o| o.controller == 0 && o.land).count() > end.lands_then,
            "cast" => !kept(),
            "keep" => kept(),
            "kill" => on(1, arg) < start_on(&p.opp, arg).max(1),
            "alive" => on(0, arg) >= start_on(&p.me, arg).max(1),
            "open" => open().any(|d| arg.split('|').all(|what| d.options.iter().zip(&d.open).any(|(o, open)| *open && o.contains(what)))),
            "open-at" => open().any(|d| d.waiting.starts_with(arg)),
            "pt" => {
                let (name, pt) = arg.rsplit_once(':').unwrap_or((arg, ""));
                let want: Vec<i32> = pt.split('/').filter_map(|x| x.parse().ok()).collect();
                end.battlefield.iter().any(|o| o.controller == 0 && o.name == name && o.pt.is_some_and(|(a, b)| want == [a, b]))
            }
            _ => panic!("{}: no goal is called {g:?}", p.name),
        };
        (g.clone(), ok && !end.fault)
    };
    p.goals.iter().map(goal).collect()
}

/// Who sits in a seat.
enum Player {
    Floor { random: bool },
    Heuristic,
    Random,
    AllIn,
    Net(Agent<AkyGame>),
}

impl Player {
    fn parse(spec: &str) -> Player {
        match spec {
            "floor" => Player::Floor { random: false },
            "floor:random" => Player::Floor { random: true },
            "heuristic" => Player::Heuristic,
            "random" => Player::Random,
            "allin" => Player::AllIn,
            s if s.starts_with("net:") => Player::Net(Agent::parse(s, &AkyGame::spec())),
            _ => die(&format!("no agent {spec:?}: floor, floor:random, heuristic, random, allin, net:PATH[@T]")),
        }
    }

    /// How the game asks. The floor's own agent judges here and follows the advice as
    /// well, so the game's floor stays out of its way.
    fn mode(&self) -> u8 {
        match self {
            Player::Net(a) => a.mode(),
            _ => combat::STEPS,
        }
    }

    /// The option it takes, of those that have an id. `v`: the floor's verdict (of the
    /// seat under test, and of a floor player).
    fn choose(&self, g: &AkyGame, v: &Verdict, rng: &mut ChaCha8Rng) -> usize {
        let d = g.decision();
        // Options without a place among the ids can't be taken.
        let only_live = |mut v: Verdict| {
            (0..d.len()).filter(|&i| d.ids[i] == u16::MAX).for_each(|i| v.strike(i, Why::Loses));
            v
        };
        match self {
            Player::Floor { random } => pick(&only_live(v.clone()), d.len(), &d.heuristic, random.then_some(rng)),
            Player::Heuristic => pick(&only_live(Verdict::default()), d.len(), &d.heuristic, None),
            Player::Random => pick(&only_live(Verdict::default()), d.len(), &[], Some(rng)),
            Player::AllIn => {
                let live = only_live(Verdict::default()).allowed(d.len());
                live.iter().copied().max_by_key(|&i| (all_in(d, i), std::cmp::Reverse(i))).unwrap_or(0)
            }
            Player::Net(a) => d.index_of(net(a, g, rng)).expect("an offered id"),
        }
    }
}

/// How much `mtg_ai::floor::AllInAgent` wants option `i`.
fn all_in(d: &Decision, i: usize) -> u8 {
    use engine::game::combat::AttackTarget;
    match &d.step {
        Some(s) => match s.options()[i] {
            To::Attack(AttackTarget::Player(_)) => 2,
            To::Stay => 1,
            _ => 0,
        },
        None => match d.view.options[i] {
            Act::PlayLand(_) | Act::Mulligan { again: false } => 2,
            Act::Pass => 1,
            _ => 0,
        },
    }
}

/// The action of a net, as `selfplay::runner` lets it play in an arena.
pub(crate) fn net<G: selfplay::game::Game>(agent: &Agent<G>, g: &G, rng: &mut ChaCha8Rng) -> u16 {
    let mut legal = Vec::new();
    g.legal(&mut legal);
    net_among(agent, g, &legal, rng)
}

/// The net's choice among `legal`, some of what the game offers.
pub(crate) fn net_among<G: selfplay::game::Game>(agent: &Agent<G>, g: &G, legal: &[u16], rng: &mut ChaCha8Rng) -> u16 {
    let Agent::Net(net, temp, bias, style) = agent else { unreachable!("parsed as net:") };
    let (mut logits, mut value, mut probs) = (Vec::new(), Vec::new(), Vec::new());
    net.evaluate_style(&[g], &[legal], *style, &mut Default::default(), &mut logits, &mut value);
    if let Some(b) = bias {
        let biased: Vec<f32> = logits.iter().zip(legal).map(|(x, &a)| x + b[a as usize]).collect();
        if biased.iter().any(|x| x.is_finite()) {
            logits = biased;
        }
    }
    selfplay::nn::softmax(&logits, if *temp > 0.0 { *temp } else { 1.0 }, &mut probs);
    if *temp > 0.0 {
        let mut x: f32 = rng.random();
        for (&a, &p) in legal.iter().zip(&probs) {
            if x < p {
                return a;
            }
            x -= p;
        }
        return *legal.last().expect("an option");
    }
    // The first of the best, as there.
    let best = (0..probs.len()).reduce(|b, i| if probs[i] > probs[b] { i } else { b }).expect("an option");
    legal[best]
}

/// One run of a puzzle: the marks of its goals and its line for the file.
fn run(p: &Puzzle, seed: u64, players: [&Player; 2]) -> (Vec<(String, bool)>, serde_json::Value) {
    let layer = match build(p, seed) {
        Ok(l) => l,
        Err(why) => return (none_met(p), serde_json::json!({"end": "not_built", "text": why})),
    };
    let decks = [deck(&p.me), deck(&p.opp)];
    let mut g = AkyGame::from_layer(layer, [&decks[0], &decks[1]], seed);
    let mut rngs = [1, 2].map(|k| ChaCha8Rng::seed_from_u64(seed ^ 0xA5A5_0000_0000_0000 ^ k));
    (0..2).for_each(|s| g.set_mode(s, players[s as usize].mode()));
    let last_turn = p.turn + p.until;
    let (mut seen, mut lines, mut trouble) = (Vec::new(), Vec::new(), Trouble::default());
    let mut over = true;
    while let Some(seat) = g.to_move() {
        if g.phase() > last_turn {
            over = false;
            break;
        }
        let floor = seat == 0 || matches!(players[1], Player::Floor { .. });
        let v = if floor { g.verdict_noting(&mut trouble) } else { Verdict::default() };
        let i = players[seat as usize].choose(&g, &v, &mut rngs[seat as usize]);
        let d = g.decision();
        let options: Vec<String> = (0..d.len()).map(|i| words::option(d, i)).collect();
        let waiting = d.view.ask.waiting.name();
        let why: Vec<Option<String>> = (0..d.len()).map(|i| v.why(i).map(|(plays, w)| format!("{}:{}", if plays { "plays" } else if v.is_struck(i) || v.forced.is_some() { "struck" } else { "against" }, w.name()))).collect();
        lines.push(serde_json::json!({"seat": seat, "turn": d.view.turn, "step": format!("{:?}", d.view.step), "waiting": waiting, "options": options, "floor": why, "chosen": i}));
        if seat == 0 {
            seen.push(Seen::new(waiting.into(), options, &v, i));
        }
        let id = d.ids[i];
        g.apply(id);
    }
    // The room stops at the first decision past the last turn. Here a turn in which
    // nobody has a choice goes by unasked: said, since the board has gone on by then.
    let late = g.phase() > last_turn + 1 || g.phase() > last_turn && (over || g.mover().is_some() && g.decision().view.step > crate::view::Step::PreCombatMain);
    let end = End::of(p, &g, over && g.phase() <= last_turn);
    let marks = grade(p, &end, &seen);
    let mut line = serde_json::json!({"end": if over { g.stats().expect("statistics")["end"].clone() } else { "turn_limit".into() }, "turn": g.phase(), "last": end,
        "notes": g.take_notes(), "decisions": lines});
    if late {
        line["stopped_late"] = true.into();
    }
    if !trouble.seen.is_empty() {
        line["floor_trouble"] = serde_json::json!(trouble.seen);
    }
    (marks, line)
}

fn none_met(p: &Puzzle) -> Vec<(String, bool)> {
    p.goals.iter().map(|g| (g.clone(), false)).collect()
}

/// A finished job: agent, puzzle, run, its marks and its line.
type Done = (usize, usize, u64, Vec<(String, bool)>, serde_json::Value);

/// The subcommand. Threads have 64 MB of stack. Exit code 0 also when puzzles
/// fail; 2 for bad arguments.
pub fn main(args: &[String]) {
    let a = Args::parse(args);
    let puzzles = load_puzzles(a.req("file")).unwrap_or_else(|e| die(&e));
    for (p, g) in puzzles.iter().flat_map(|p| p.goals.iter().map(move |g| (p, g))) {
        if !GOALS.contains(&g.split(':').next().unwrap_or_default()) {
            die(&format!("{}: no goal is called {g:?}", p.name));
        }
    }
    let specs: Vec<&str> = a.req("agents").split(',').collect();
    let agents: Vec<Player> = specs.iter().map(|s| Player::parse(s)).collect();
    let opps: Vec<Player> = puzzles.iter().map(|p| Player::parse(p.opp_agent.as_deref().unwrap_or("heuristic"))).collect();
    let (runs, seed, threads): (u64, u64, usize) = (a.num("runs", 3), a.num("seed", 1), a.num("threads", 3));
    let dir = Path::new(a.req("out-dir"));
    std::fs::create_dir_all(dir).unwrap_or_else(|e| die(&format!("{}: {e}", dir.display())));
    let path = |spec: &str| {
        let safe: String = spec.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        dir.join(format!("puzzles-{safe}.jsonl"))
    };
    let mut paths: Vec<_> = specs.iter().map(|s| path(s)).collect();
    paths.sort();
    if paths.windows(2).any(|w| w[0] == w[1]) {
        die("two agents would write to the same file: run them one after the other");
    }
    let create = |spec: &str| std::fs::File::create(path(spec)).unwrap_or_else(|e| die(&format!("{}: {e}", path(spec).display())));
    let files: Vec<Mutex<std::fs::File>> = specs.iter().map(|s| Mutex::new(create(s))).collect();

    let jobs: Vec<(usize, usize, u64)> = (0..agents.len()).flat_map(|a| (0..puzzles.len()).flat_map(move |p| (0..runs).map(move |r| (a, p, r)))).collect();
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::<Done>::new()));
    let work = || {
        while let Some(&(a, k, r)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
            let p = &puzzles[k];
            let s = seed.wrapping_mul(1_000_003).wrapping_add(r.wrapping_mul(7919)).wrapping_add(k as u64);
            let (marks, mut line) = catch_unwind(AssertUnwindSafe(|| run(p, s, [&agents[a], &opps[k]])))
                .unwrap_or_else(|e| (none_met(p), serde_json::json!({"end": "panic", "text": crate::floor::panic_text(&*e)})));
            line["puzzle"] = p.name.clone().into();
            line["run"] = r.into();
            line["seed"] = s.into();
            line["passed"] = marks.iter().all(|m| m.1).into();
            line["goals"] = serde_json::json!(marks);
            writeln!(files[a].lock().expect("a file"), "{line}").expect("written");
            done.lock().expect("done").push((a, k, r, marks, line));
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..threads.min(jobs.len()).max(1) {
            std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work).expect("a thread");
        }
    });

    let mut done = done.into_inner().expect("done");
    done.sort_by_key(|d| (d.0, d.1, d.2));
    let mut summary = serde_json::Map::new();
    for (a, spec) in specs.iter().enumerate() {
        let (mut rows, mut solved, mut file) = (Vec::new(), 0, create(spec));
        for (k, p) in puzzles.iter().enumerate() {
            let mine: Vec<&Done> = done.iter().filter(|d| (d.0, d.1) == (a, k)).collect();
            mine.iter().for_each(|d| writeln!(file, "{}", d.4).expect("written"));
            let passed = mine.iter().filter(|d| d.3.iter().all(|m| m.1)).count() as u64;
            let goals: Vec<(&String, usize)> = p.goals.iter().enumerate().map(|(i, g)| (g, mine.iter().filter(|d| d.3[i].1).count())).collect();
            let mut row = serde_json::json!({"puzzle": p.name, "passed": passed, "runs": runs, "goals": goals});
            let gone = missing(p, &cards::cards().pool);
            if !gone.is_empty() {
                row["missing"] = gone.into();
            }
            for key in ["text", "stopped_late", "floor_trouble"] {
                let n = mine.iter().filter(|d| d.4.get(key).is_some()).count();
                if n > 0 && row.get("missing").is_none() {
                    row[key] = n.into();
                }
            }
            solved += usize::from(passed == runs);
            eprintln!("{spec} {}: {passed}/{runs}", p.name);
            rows.push(row);
        }
        eprintln!("{spec}: {solved}/{} puzzles solved every run -> {}", puzzles.len(), path(spec).display());
        summary.insert(spec.to_string(), serde_json::json!({"solved": solved, "puzzles": rows}));
    }
    let text = serde_json::to_string_pretty(&summary).expect("JSON");
    std::fs::write(dir.join("puzzles-summary.json"), &text).unwrap_or_else(|e| die(&e.to_string()));
    println!("{text}");
}

#[cfg(test)]
mod tests {
    use antikythera_core::card::CardRef;

    use super::*;

    fn puzzle(json: serde_json::Value) -> Puzzle {
        serde_json::from_value(json).expect("a puzzle")
    }

    fn on(controller: u8, name: &str, pt: Option<(i32, i32)>) -> Perm {
        Perm { controller, name: name.into(), land: pt.is_none(), pt }
    }

    fn marks(p: &Puzzle, end: &End, seen: &[Seen]) -> Vec<bool> {
        grade(p, end, seen).into_iter().map(|g| g.1).collect()
    }

    /// The start and one end of the same puzzle, every goal by its board.
    #[test]
    fn goals_are_graded_by_the_board() {
        let p = puzzle(serde_json::json!({"name": "x", "me": {"hand": ["Shock", "Shock"], "battlefield": ["Forest", "Bear"]}, "opp": {"battlefield": ["Elf", "Elf"]},
            "goals": ["win", "survive", "land", "cast:Shock", "keep:Shock", "kill:Elf", "alive:Bear", "pt:Bear:3/3"]}));
        let start = End { winner: None, fault: false, life: 20, hand: vec!["Shock".into(), "Shock".into()], battlefield: vec![on(0, "Forest", None), on(0, "Bear", Some((2, 2))), on(1, "Elf", Some((1, 1))), on(1, "Elf", Some((1, 1)))], lands_then: 1 };
        assert_eq!(marks(&p, &start, &[]), [false, true, false, false, true, false, true, false]);
        let mut end = start.clone();
        (end.winner, end.hand) = (Some(0), vec!["Shock".into()]);
        end.battlefield = vec![on(0, "Forest", None), on(0, "Forest", None), on(0, "Bear", Some((3, 3))), on(1, "Elf", Some((1, 1)))];
        assert_eq!(marks(&p, &end, &[]), [true, true, true, true, false, true, true, true]);
        assert_eq!(marks(&p, &End { winner: Some(1), ..end.clone() }, &[])[..2], [false, false]);
        assert_eq!(marks(&p, &End { life: 0, winner: None, ..end.clone() }, &[])[..2], [false, false]);
        // My creature on their side isn't alive, and a game with a fault meets nothing.
        end.battlefield[2].controller = 1;
        assert!(!marks(&p, &end, &[])[6]);
        assert_eq!(marks(&p, &End { fault: true, ..start }, &[]), [false; 8]);
    }

    #[test]
    fn open_goals_want_a_real_choice() {
        let p = puzzle(serde_json::json!({"name": "x", "goals": ["open:Shock|PassPriority", "open-at:Priority"]}));
        let options = || vec!["PassPriority".to_string(), "CastSpell: Shock".into(), "CastSpell: Bear".into()];
        let end = End { life: 20, ..End::default() };
        let seen = |v: &Verdict, chosen| Seen::new("Priority".into(), options(), v, chosen);
        let mut v = Verdict::default();
        assert_eq!(marks(&p, &end, &[seen(&v, 2)]), [true, true]);
        assert_eq!(marks(&p, &end, &[]), [false, false]);
        // Advised against counts as not open, and so does a choice of such an option.
        v.lean(1, Why::Harmful);
        assert_eq!(marks(&p, &end, &[seen(&v, 2)]), [false, true]);
        assert_eq!(marks(&p, &end, &[seen(&v, 1)]), [false, false]);
        v.strike(0, Why::Loses);
        assert_eq!(marks(&p, &end, &[seen(&v, 2)]), [false, false]);
        v = Verdict::default();
        v.force(0, Why::Wins);
        assert_eq!(marks(&p, &end, &[seen(&v, 0)]), [false, false]);
    }

    #[test]
    #[should_panic(expected = "no goal is called")]
    fn a_goal_nobody_knows_is_an_error() {
        grade(&puzzle(serde_json::json!({"name": "x", "goals": ["wins"]})), &End::default(), &[]);
    }

    /// Every puzzle of ours is set up on the engine: the cards where they belong, and
    /// the first question is priority for the active side. The cards it lacks are those
    /// of the exceptions in `tests/puzzles.rs`.
    #[test]
    fn every_puzzle_can_be_set_up() {
        let pool = std::sync::Arc::new(antikythera_dsl::builtin_pool());
        let names = |cards: &[CardRef]| cards.iter().map(|&c| pool.get(c).name.to_string()).collect::<Vec<_>>();
        let mut without = Vec::new();
        let mut n = 0;
        for f in ["easy", "flash", "floor", "hard", "medium", "open"] {
            let path = format!("{}/../puzzles/{f}.json", env!("CARGO_MANIFEST_DIR"));
            for p in load_puzzles(&path).expect("puzzles") {
                n += 1;
                let s = match setup(&p, &pool, 7) {
                    Ok(s) => s,
                    Err(e) => {
                        assert!(!missing(&p, &pool).is_empty(), "{}: {e}", p.name);
                        without.push(p.name);
                        continue;
                    }
                };
                for (side, player) in [&p.me, &p.opp].into_iter().zip(&s.players) {
                    assert_eq!(names(&player.hand), side.hand, "{}", p.name);
                    assert_eq!(player.library.len() + side.hand.len() + side.battlefield.len() + side.graveyard.len(), deck(side).len(), "{}", p.name);
                }
                let e = eng::start_from(pool.clone(), &s);
                assert_eq!(eng::seat(&e), Some(u8::from(p.active == "opp")), "{}", p.name);
                assert_eq!(e.state().turn_number, p.turn, "{}", p.name);
            }
        }
        assert_eq!((n, without), (100, Vec::<String>::new()));
    }

    #[test]
    fn libraries_are_shuffled_by_the_seed() {
        let pool = antikythera_dsl::builtin_pool();
        let p = puzzle(serde_json::json!({"name": "x", "me": {"library": ["Plains", "Island", "Swamp", "Mountain", "Forest", "Shock"]}, "goals": []}));
        let order = |seed| setup(&p, &pool, seed).expect("a set-up").players[0].library.clone();
        assert_eq!(order(1), order(1));
        assert!((2..6).any(|s| order(s) != order(1)));
        let sorted = |mut l: Vec<CardRef>| {
            l.sort_by_key(|c| c.0);
            l
        };
        assert_eq!(sorted(order(1)), sorted(order(2)));
    }
}

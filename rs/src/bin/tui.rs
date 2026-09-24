//! Watch a game. Read-only for now; human play drops in as extra key handlers.
//!
//!     cargo run --release --bin tui -- [seed]

use std::io;
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use rand::SeedableRng;
use ratatui::prelude::*;

use tzolkin::eval::{self, margin, Ranking};
use tzolkin::explain::{ExplainView, Explained};
use tzolkin::game::Game;
use tzolkin::ids::PlayerId;
use tzolkin::moves::sample_legal_move;
use tzolkin::record::{Agent, TurnOutcome};
use tzolkin::ui::{self, App, MoveSource, Thinking};

const SHOWN: usize = 10;

/// How long the `full` view will walk a move list before giving up and saying
/// the position is wider than it could finish.
const FULL_VIEW_BUDGET: Duration = Duration::from_secs(5);

const HELP: &str = "\
tui -- watch a game

USAGE
  cargo run --release --bin tui -- [SEED] [--agent SPEC] [--seat N SPEC]... [--view VIEW]

OPTIONS
  --agent SPEC   who plays when you press `n` or turn on autoplay, and whose
                 ranking the `agent` view shows. Every seat, unless a --seat
                 overrides one. Without it the rollout policy plays and the
                 move list is scored by the built-in evaluator.
  --seat N SPEC  put SPEC in seat N (0=R 1=G 2=B 3=Y), overriding --agent.
                 Repeatable. Two of one agent against two of another is
                 exactly what this is for:

                   tui 7 --agent 'mcts:8192:heuristic:deeper' \\
                     --seat 0 'mcts:8192:heuristic:deeper,tilt=agri' \\
                     --seat 1 'mcts:8192:heuristic:deeper,tilt=agri'

                 The Players panel then carries a key letter per seat and a
                 line under it saying which agent each key is, spelling out
                 only the part of the two names that differs.
  --view VIEW    which move list to open on: sampled | full | agent.
                 Defaults to `agent` with an agent, `full` without.
  --explain SEAT follow one seat (0-3, or R G B Y) through the whole game and
                 explain every move it makes. Needs an agent in every seat,
                 and starts on autoplay:

                   tui 7 --agent 'mcts:8192:data/net/ckpt/genm0004.safetensors@0.5:deeper,pri=eval' \\
                     --explain 0

                 See EXPLAIN below.

AGENT SPECS  (the same ones arena and selfplay take)
  random                              the rollout policy
  heuristic[:K]                       one ply, over K sampled turns
  heuristic:full                      one ply, over EVERY legal move
  minimax[:DEPTH[:MS[:WIDTH]]]        paranoid alpha-beta; exhaustive first ply
  greedy:K:EVAL / greedy:full:EVAL    one ply over any evaluator
  mcts:SIMS[:EVAL][:FLAGS]            tree search; FLAGS is a comma-separated
                                      key=value list over MctsConfig, e.g.
                                      mcts:2048:pri=1ply,ptemp=4
  ...:tilt=agri|causal[,tiltk=K]      the same search over an evaluator that
                                      values research higher early, per track.
                                      agri favours Agriculture by far the most;
                                      causal is proportional to the measured
                                      value of each track. docs/FINDINGS-tilt.md
  PATH.safetensors                    shorthand for mcts on a trained net

VIEWS  (cycle with `t`)
  sampled   ten draws from the rollout policy -- instant, and biased
  full      the ten best of EVERY legal move, by eval::margin
  agent     the agent's own ranking. For minimax and the one-ply agents that
            is every legal move, scored -- backed-up search values in the first
            case, the evaluator's in the second. For mcts it is the whole turns
            the tree actually walked, scored by visit share in percent, and the
            status line says so: a tree holds only the paths its simulations
            took, so that shortlist is not drawn from the whole move space and
            the panel does not claim it is.

KEYS
  j/k    move the selection        n    let the current player act
  enter  play the highlighted move r    recompute the list
  t      next view                 a    autoplay          q  quit

WHILE IT IS THINKING
  Every search runs on a worker thread, so the screen keeps redrawing and the
  Thinking pane says which search of the two a turn costs is running, what the
  first one returned, and how long it is taking against the last one. The keys
  that would change the position are refused until it lands; j/k and q are not.

Scores are `margin` -- this player's estimated final score less the best
opponent's, so positive means ahead -- except in the `agent` view under an mcts
agent, where the column is a visit share in percent. The status line always
names the scale in use.

EXPLAIN  (--explain SEAT)
  The right column becomes that seat's reasoning for its last move, read from
  the search that chose it -- nothing is searched twice, so the reasons are the
  move's own. The bottom strip is what the move did and what it expects next.
    WEIGHED   the whole turns its search completed. share = % of the sims that
              finished a turn and played this one (MCTS plays the most-visited);
              ~pts = the backed-up value as points ahead of the table average;
              P(win) and final = the net's trained rank and score heads at the
              position the turn leads to (a heuristic agent: its estimate).
    WHY       the move played against the best alternative: the search's own
              numbers, the outlook, `gains` -- eval::components for the mover,
              differenced (the heuristic's attribution, not the net's; the net
              has none) -- and what it does to the best rival's estimate.
    closest   the least certain link in the chain of sub-decisions.
    expects   the most-visited path past this turn, one line per complete turn,
    next      until the tree thins out.
  Keys: a pause/resume, n take one turn while paused, q quit.
";

fn main() -> io::Result<()> {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return Ok(());
    }

    let argv: Vec<String> = std::env::args().skip(1).collect();
    // `--seat N SPEC` takes two words, so the seed can no longer be "the first
    // thing that parses as a number" -- seat indices parse as numbers too.
    // Walked in order instead, which also means a mistyped flag is an error
    // rather than a silently ignored word.
    let mut seed: u64 = 7;
    let mut agent_spec: Option<String> = None;
    let mut seat_specs: [Option<String>; 4] = [const { None }; 4];
    let mut view: Option<String> = None;
    let mut explain_seat: Option<PlayerId> = None;
    let mut i = 0;
    let next = |i: &mut usize, what: &str| -> String {
        *i += 1;
        match argv.get(*i) {
            Some(v) => v.clone(),
            None => {
                eprintln!("tui: {what} needs a value");
                std::process::exit(2);
            }
        }
    };
    while i < argv.len() {
        match argv[i].as_str() {
            "--agent" => agent_spec = Some(next(&mut i, "--agent")),
            "--view" => view = Some(next(&mut i, "--view")),
            "--explain" => {
                let s = next(&mut i, "--explain");
                let seat = match s.to_ascii_uppercase().as_str() {
                    "0" | "R" => 0,
                    "1" | "G" => 1,
                    "2" | "B" => 2,
                    "3" | "Y" => 3,
                    _ => {
                        eprintln!("tui: --explain takes a seat 0..3 or R G B Y, got {s:?}");
                        std::process::exit(2);
                    }
                };
                explain_seat = Some(PlayerId(seat));
            }
            "--seat" => {
                let n = next(&mut i, "--seat");
                let spec = next(&mut i, "--seat N SPEC");
                match n.parse::<usize>() {
                    Ok(n) if n < 4 => seat_specs[n] = Some(spec),
                    _ => {
                        eprintln!("tui: --seat takes a seat 0..3 then a spec, got {n:?}");
                        std::process::exit(2);
                    }
                }
            }
            a => match a.parse::<u64>() {
                Ok(v) => seed = v,
                Err(_) => {
                    eprintln!("tui: unknown option {a}; --help lists them");
                    std::process::exit(2);
                }
            },
        }
        i += 1;
    }

    // The specs are the arena's and self-play's:
    //   heuristic:32                          the one-ply baseline
    //   mcts:800                              search on the heuristic evaluator
    //   mcts:8192:heuristic:deeper            the champion
    //   mcts:8192:heuristic:deeper,tilt=agri  the champion, research-tilted
    //   ckpt/gen0007.safetensors              shorthand for mcts on a net
    //
    // Records its decision nodes — that is what fills the search panel, and
    // with plain `parse_agent(s, false)` the panel came up empty the first
    // time. It does **not** explore: `record` used to imply self-play, so this
    // viewer was running MCTS with 0.25 Dirichlet noise deliberately scrambling
    // its root priors and playout-cap randomisation dropping seven turns in
    // eight to an eighth of the budget. Noise is a replay-buffer device; a
    // human watching wants the policy the search actually believes.
    let build = |what: &str, spec: &str| -> Arc<dyn tzolkin::record::Agent> {
        match tzolkin::record::parse_analysis_agent(spec) {
            Ok(a) => Arc::from(a),
            Err(e) => {
                eprintln!("tui: {what} {spec}: {e}");
                std::process::exit(2);
            }
        }
    };
    // `--seat N` first, `--agent` for the rest. Each seat gets its **own
    // instance**, never a shared one, even where two seats were named the same
    // spec: `AgentSpec` hands every instance a distinct MCTS seed, and four
    // seats sharing one would search identically off one reused tree and
    // contend on the single `Mutex` inside `SearchAgent`.
    let mut seats = ui::Seats::default();
    for p in PlayerId::ALL {
        let (what, spec) = match &seat_specs[p.idx()] {
            Some(s) => (format!("--seat {}", p.idx()), Some(s)),
            None => ("--agent".to_string(), agent_spec.as_ref()),
        };
        if let Some(spec) = spec {
            seats.set(p, build(&what, spec));
        }
    }

    // Explaining is watching a game play itself, so every seat needs someone to
    // play it: a seat left to the human would stall autoplay on its first turn.
    let explain = match explain_seat {
        None => None,
        Some(p) => {
            if let Some(q) = PlayerId::ALL.iter().find(|q| seats.of(**q).is_none()) {
                eprintln!(
                    "tui: --explain needs an agent in every seat, and seat {} has none; \
                     pass --agent SPEC (with --seat overrides if you like)",
                    q.idx()
                );
                std::process::exit(2);
            }
            Some(tzolkin::explain::ExplainView::new(p, seats.name(p).to_string()))
        }
    };

    // Opening on the agent's own ranking is the point of passing `--agent`;
    // without one there is nothing to ask, so the built-in exhaustive scoring
    // is the default instead.
    let source = match view.as_deref() {
        Some("sampled") => MoveSource::Sampled,
        Some("full") => MoveSource::Full,
        Some("agent") => MoveSource::Agent,
        Some(other) => {
            eprintln!("tui: --view {other}: try sampled, full or agent");
            std::process::exit(2);
        }
        None if seats.any() => MoveSource::Agent,
        None => MoveSource::Full,
    };

    // With an agent named, let each seat draft its own starting tiles —
    // otherwise the board you are watching them play was set up by a coin
    // flip. Per seat, so a tilted agent's draft is its own: the tiles include
    // a research level, and that is the first decision the tilt touches.
    let mut game = Game::new(seed);
    if seats.any() {
        let (fresh, deal) = Game::new_undrafted(seed);
        game = fresh;
        let mut rng = rand::rngs::StdRng::seed_from_u64(seed ^ 0xD8AF7);
        for p in PlayerId::ALL {
            let kept = match seats.of(p) {
                Some(a) => a.draft(&game.state, p, deal[p.idx()], &mut rng),
                None => [deal[p.idx()][0], deal[p.idx()][1]],
            };
            game.keep_tiles(p, kept);
        }
    }

    let mut app = App {
        game,
        seats,
        thinking: None,
        last_decisions: Vec::new(),
        last_played: None,
        ranking: Ranking::default(),
        selected: 0,
        source,
        focus: None,
        // Explaining is watching: the game plays itself and `a` pauses it.
        autoplay: explain.is_some(),
        status: format!("seed {seed}"),
    };
    let mut explain = explain;
    enable_raw_mode()?;
    io::stdout().execute(EnterAlternateScreen)?;
    let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))?;

    let res = run(&mut term, &mut app, &mut explain);

    disable_raw_mode()?;
    io::stdout().execute(LeaveAlternateScreen)?;
    term.show_cursor()?;
    res
}

/// A search running off the draw loop.
///
/// One detached thread per job, not a persistent worker: jobs are at most a few
/// a second, `Agent` is `Send + Sync`, and a `spawn` costs nothing measurable
/// against 8,192 simulations. Quitting mid-search drops the receiver, the
/// worker's `send` fails, and the thread ends on its own.
struct Bg {
    rx: mpsc::Receiver<Job>,
    started: Instant,
}

/// Which kind of search a `Bg` is running. Only [`Cost`] needs to tell them
/// apart — the two cost very differently and the pane compares each against its
/// own kind — and the finished `Job` says which arrived.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The agent choosing what to play.
    Turn,
    /// Rebuilding the shortlist for the position now on screen. Under an mcts
    /// agent this is `ranked_turns` — a second full-budget search, and the one
    /// that used to freeze the terminal after *every* move rather than only on
    /// `n`.
    Rank,
}

enum Job {
    Turn(PlayerId, Box<Option<TurnOutcome>>),
    /// The followed seat's turn under `--explain`: the move, and the reasons
    /// read out of the search that chose it.
    Explained(
        PlayerId,
        Box<Option<TurnOutcome>>,
        Option<Box<tzolkin::record::TurnExplanation>>,
    ),
    Rank(Box<Ranking>),
}

/// What each kind of search cost last time. The Thinking pane has no simulation
/// counter to draw a fraction from, so this is the only honest scale it can put
/// the running clock against.
#[derive(Default)]
struct Cost {
    turn: Option<Duration>,
    rank: Option<Duration>,
}

impl Cost {
    fn of(&self, k: Kind) -> Option<Duration> {
        match k {
            Kind::Turn => self.turn,
            Kind::Rank => self.rank,
        }
    }
}

fn run<B: Backend>(
    term: &mut Terminal<B>,
    app: &mut App,
    explain: &mut Option<ExplainView>,
) -> io::Result<()> {
    let mut last_step = Instant::now();
    let mut bg: Option<Bg> = None;
    let mut cost = Cost::default();
    // The opening list is a full-budget search of its own. Starting it here
    // rather than before the alternate screen is why the board is visible, with
    // a running clock on it, instead of a blank terminal for the first second.
    // Under --explain there is no list on screen to fill, so no search for it.
    if explain.is_none() {
        begin_rank(app, &mut bg, &cost, Vec::new(), None);
    }

    loop {
        // The clock the pane draws comes from the job's own start, so a frame
        // the loop was late for shows the real elapsed time rather than a count
        // of how many frames were drawn.
        if let (Some(t), Some(b)) = (app.thinking.as_mut(), bg.as_ref()) {
            t.elapsed = b.started.elapsed();
        }
        term.draw(|f| match explain.as_ref() {
            Some(x) => ui::draw_panes(f, app, Some(x), Some(x)),
            None => ui::draw(f, app),
        })?;

        if let Some(b) = &bg {
            match b.rx.try_recv() {
                Ok(job) => {
                    let took = b.started.elapsed();
                    bg = None;
                    land(app, job, took, &mut cost, &mut bg, explain);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    bg = None;
                    app.thinking = None;
                    app.status = "the search thread stopped without an answer".into();
                }
            }
        }

        // Short enough that the spinner reads as animation rather than as a
        // stutter, and short enough that a finished search is picked up within
        // one frame of finishing.
        let wait = if bg.is_some() { 40 } else { 90 };
        if event::poll(Duration::from_millis(wait))? {
            if let Event::Key(k) = event::read()? {
                if k.kind != KeyEventKind::Press {
                    continue;
                }
                // Refusing the mutating keys mid-search is not politeness: a
                // second `n` would queue a turn against a position the first one
                // is about to replace. `help` stops offering them at the same
                // moment, so the footer never advertises a key that is refused.
                let busy = bg.is_some();
                match k.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                    KeyCode::Char('j') | KeyCode::Down => app.step_selection(1),
                    KeyCode::Char('k') | KeyCode::Up => app.step_selection(-1),
                    KeyCode::Char('a') => app.autoplay = !app.autoplay,
                    // Pinning the Board panel's gear reads nothing the search
                    // owns, so it is allowed mid-search like `j`/`k`.
                    KeyCode::Char('g') => app.step_focus(),
                    _ if busy => {
                        app.status = "still searching — that key is refused until it lands".into()
                    }
                    // The shortlist keys act on a list --explain never builds.
                    KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Char('r') | KeyCode::Char('t')
                        if explain.is_some() =>
                    {
                        app.status = "not under --explain: a pauses, n takes one turn".into()
                    }
                    KeyCode::Enter | KeyCode::Char(' ') => play_selected(app, &mut bg, &cost),
                    KeyCode::Char('n') => step(app, &mut bg, &cost, explain.as_ref()),
                    KeyCode::Char('r') => begin_rank(app, &mut bg, &cost, Vec::new(), None),
                    KeyCode::Char('t') => {
                        app.source = app.source.next();
                        begin_rank(app, &mut bg, &cost, Vec::new(), None);
                    }
                    _ => {}
                }
            }
        }

        // Autoplay waits for the search rather than racing it: the gap is a
        // pause for the human between turns, not a timer the engine has to
        // beat.
        if app.autoplay && bg.is_none() && last_step.elapsed() > Duration::from_millis(250) {
            step(app, &mut bg, &cost, explain.as_ref());
            last_step = Instant::now();
            if app.game.state.over {
                app.autoplay = false;
            }
        }
    }
}

/// Take a finished search and, if it was only the first half of a turn, start
/// the second.
fn land(
    app: &mut App,
    job: Job,
    took: Duration,
    cost: &mut Cost,
    bg: &mut Option<Bg>,
    explain: &mut Option<ExplainView>,
) {
    match job {
        Job::Turn(p, outcome) => {
            let known = play_out(app, p, *outcome, took, cost);
            advance(app);
            after_turn(app, bg, cost, known, explain.is_some());
        }
        Job::Explained(p, outcome, why) => {
            let before = app.game.state;
            let played = outcome.as_ref().as_ref().map(|o| o.mv.clone());
            let decisions = outcome
                .as_ref()
                .as_ref()
                .map(|o| ui::decisions_from(&o.nodes))
                .unwrap_or_default();
            let known = play_out(app, p, *outcome, took, cost);
            if let Some(x) = explain.as_mut() {
                x.turns += 1;
                x.last = Some(Explained {
                    who: p,
                    day: before.day,
                    before,
                    played,
                    took,
                    why: why.map(|b| *b),
                    decisions,
                });
            }
            advance(app);
            after_turn(app, bg, cost, known, explain.is_some());
        }
        Job::Rank(r) => {
            cost.rank = Some(took);
            app.ranking = *r;
            app.selected = 0;
            app.thinking = None;
            app.status = format!("{} · {:.0} ms", app.ranking.note, took.as_secs_f64() * 1e3);
        }
    }
}

/// Apply an agent's turn to the game, returning what the Thinking pane should
/// say it knows.
fn play_out(
    app: &mut App,
    p: PlayerId,
    outcome: Option<TurnOutcome>,
    took: Duration,
    cost: &mut Cost,
) -> Vec<String> {
    cost.turn = Some(took);
    // `decisions_from` keeps only the nodes whose visit indices really are
    // edge indices, so a one-ply or minimax agent leaves this empty and the
    // search pane says so instead of inventing rows.
    app.last_decisions.clear();
    let colour = app.game.state.players[p.idx()].color;
    let mut known = vec![format!("{:.1}s to choose the move", took.as_secs_f64())];
    if let Some(o) = outcome {
        app.last_decisions = ui::decisions_from(&o.nodes);
        let text = ui::row_text(&o.mv);
        known.push(format!("chose {text}"));
        app.last_played = Some(format!("{colour} played {text}"));
        app.game.play(p, &o.mv);
    } else {
        known.push("no legal move — passed".into());
        app.last_played = Some(format!("{colour} had no legal move"));
    }
    known
}

/// Stage 2 of a turn: rank what the next player faces. Not under --explain,
/// which shows no list and so owes it no search — except at the end, where
/// `begin_rank` is also what writes the final scores to the status line.
fn after_turn(
    app: &mut App,
    bg: &mut Option<Bg>,
    cost: &Cost,
    known: Vec<String>,
    explaining: bool,
) {
    if explaining && !app.game.state.over {
        app.thinking = None;
        app.status = known.join(" · ");
        return;
    }
    // The move is settled and named in `known`, so the pane is reporting a
    // result while the second search runs rather than showing a bare clock
    // for the whole turn.
    begin_rank(app, bg, cost, known, Some(2));
}

/// Play whichever move is highlighted.
fn play_selected(app: &mut App, bg: &mut Option<Bg>, cost: &Cost) {
    if app.game.state.over {
        app.status = "game over".into();
        return;
    }
    let Some(m) = app.selected_move().cloned() else {
        return;
    };
    let p = app.game.state.current;
    app.game.play(p, &m);
    // A hand-played move is not the search's, so the pane must stop attributing
    // the last agent turn's reasoning to the position on screen.
    app.last_decisions.clear();
    app.last_played = None;
    advance(app);
    begin_rank(app, bg, cost, vec![format!("you played {}", ui::row_text(&m))], None);
}

/// Let the current player take its own turn, then advance.
fn step(app: &mut App, bg: &mut Option<Bg>, cost: &Cost, explain: Option<&ExplainView>) {
    if app.game.state.over {
        app.status = "game over".into();
        return;
    }
    if app.agent().is_some() {
        begin_turn(app, bg, cost, explain.map(|x| x.seat));
        return;
    }

    // With no agent configured, `n` plays whatever the current view recommends:
    // the top of a scored list, or a fresh draw from the rollout policy.
    let p = app.game.state.current;
    let played = match app.source {
        MoveSource::Full | MoveSource::Agent => app.ranking.moves.first().map(|(m, _)| m.clone()),
        MoveSource::Sampled => sample_legal_move(&app.game.state, p, &mut app.game.rng),
    };
    if let Some(m) = &played {
        app.game.play(p, m);
    }
    advance(app);
    begin_rank(app, bg, cost, Vec::new(), None);
}

/// Hand the agent's turn to a worker thread.
///
/// The state is `Copy` and the agent is behind an `Arc`, so the whole job is a
/// move into the closure and nothing is borrowed across the search — which is
/// what lets the draw loop keep running while it happens.
/// `follow` is the seat `--explain` is following, if any: that seat's turns
/// are played through `explain_play`, which is the same search keeping its
/// first tree.
fn begin_turn(app: &mut App, bg: &mut Option<Bg>, cost: &Cost, follow: Option<PlayerId>) {
    use rand::SeedableRng;
    // The seat to move, so a mixed table plays each seat with its own agent.
    let Some(agent) = app.agent().cloned() else { return };
    let p = app.game.state.current;
    let state = app.game.state;
    let seed = state.day as u64 * 977 + p.0 as u64;
    let colour = state.players[p.idx()].color;
    let explaining = follow == Some(p);

    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
        let job = if explaining {
            let (out, why) = agent.explain_play(&state, p, &mut rng);
            Job::Explained(p, Box::new(out), why.map(Box::new))
        } else {
            Job::Turn(p, Box::new(agent.play_turn(&state, p, 0.0, &mut rng)))
        };
        let _ = tx.send(job);
    });

    let name = ui::short_agent(app.agent_name());
    app.thinking = Some(Thinking {
        what: format!("searching {colour}'s turn"),
        detail: match (explaining, follow.is_some()) {
            (true, _) => format!(
                "{name} · one search per sub-decision; the first one's tree is kept as the explanation"
            ),
            (false, true) => format!("{name} · one search per sub-decision"),
            _ => format!(
                "{name} · one search per sub-decision, then one more to rank the alternatives"
            ),
        },
        elapsed: Duration::ZERO,
        // Under --explain nothing is ranked afterwards, so a turn is one stage.
        stage: if follow.is_some() { None } else { Some((1, 2)) },
        known: Vec::new(),
        prior: cost.of(Kind::Turn),
    });
    app.status = "searching".into();
    *bg = Some(Bg { rx, started: Instant::now() });
}

/// Rebuild the candidate list for whoever is to move.
///
/// `stage` is `Some(2)` when this is the second half of a turn the agent just
/// played, so the pane can say which of the two searches is running.
fn begin_rank(
    app: &mut App,
    bg: &mut Option<Bg>,
    cost: &Cost,
    known: Vec<String>,
    stage: Option<u32>,
) {
    app.selected = 0;
    app.ranking = Ranking::default();
    app.thinking = None;

    if app.game.state.over {
        let scores = app.game.scores();
        let w: Vec<String> = app
            .game
            .winners()
            .iter()
            .map(|p| app.game.state.players[p.idx()].color.to_string())
            .collect();
        app.status = format!("game over — {scores:?} — winner {}", w.join("/"));
        return;
    }

    let p = app.game.state.current;
    // The one view that cannot go to a thread — it draws from `game.rng`, and
    // it is instant by construction, which is the reason it exists.
    if app.source == MoveSource::Sampled {
        app.ranking = sampled(app, p);
        app.status = app.ranking.note.clone();
        return;
    }

    let state = app.game.state;
    let agent = app.agent().cloned();
    let source = app.source;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(Job::Rank(Box::new(rank(&state, p, source, agent))));
    });

    let colour = app.game.state.players[p.idx()].color;
    app.thinking = Some(Thinking {
        what: match stage {
            Some(_) => format!("ranking what {colour} passed over"),
            None => format!("scoring {colour}'s options"),
        },
        detail: match source {
            MoveSource::Agent if app.agent().is_some() => format!(
                "{} · one search over whole turns, for the shortlist only",
                ui::short_agent(app.agent_name())
            ),
            _ => format!("eval::margin over every legal move, capped at {FULL_VIEW_BUDGET:?}"),
        },
        elapsed: Duration::ZERO,
        stage: stage.map(|k| (k, 2)),
        known,
        prior: cost.of(Kind::Rank),
    });
    app.status = "scoring".into();
    *bg = Some(Bg { rx, started: Instant::now() });
}

/// The shortlist, computed off the draw loop.
///
/// Split out of `begin_rank` because it must not touch `App`: everything it
/// reads is a `Copy` of the state or an `Arc`, which is what makes it safe to
/// run on the worker while the main thread keeps drawing that same position.
fn rank(
    state: &tzolkin::state::GameState,
    p: PlayerId,
    source: MoveSource,
    agent: Option<Arc<dyn Agent>>,
) -> Ranking {
    match source {
        // A longer leash than an agent gets: nothing is waiting on this but a
        // person looking at one position, and seeing the whole list is the
        // point of the view. It still has a leash, because the widest turns run
        // to millions of moves.
        MoveSource::Full | MoveSource::Sampled => {
            eval::rank_all_capped(state, p, SHOWN, FULL_VIEW_BUDGET)
        }
        MoveSource::Agent => match agent {
            // The agent scores the whole move list itself, so `minimax` reports
            // backed-up search values here rather than a one-ply guess.
            Some(a) => a
                .ranked_moves(state, p, SHOWN)
                .unwrap_or_else(|| eval::rank_all(state, p, SHOWN)),
            None => {
                let mut r = eval::rank_all_capped(state, p, SHOWN, FULL_VIEW_BUDGET);
                r.note = format!("{} — no --agent, so this is the built-in scoring", r.note);
                r
            }
        },
    }
}

/// Move to the next player, closing out the round when it wraps.
fn advance(app: &mut App) {
    let g = &mut app.game;
    g.state.current = g.state.current.next(1);

    if g.state.current == g.state.first_player {
        g.end_round_public();
        g.state.current = g.state.first_player;
    }
}

/// Distinct draws from the rollout policy, so the list is varied.
///
/// The one view that stays instant no matter how wide the position is, which is
/// why it is kept: `Full` and `Agent` both walk the whole move list.
fn sampled(app: &mut App, p: PlayerId) -> Ranking {
    let mut moves: Vec<(tzolkin::moves::Move, f32)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..SHOWN * 20 {
        if moves.len() >= SHOWN {
            break;
        }
        if let Some(m) = sample_legal_move(&app.game.state, p, &mut app.game.rng) {
            if seen.insert(m.clone()) {
                let succ = eval::successor(&app.game.state, p, &m);
                moves.push((m, margin(&succ, p)));
            }
        }
    }
    moves.sort_by(|a, b| b.1.total_cmp(&a.1));
    let n = moves.len();
    Ranking {
        moves,
        total: n,
        distinct: n,
        // These are draws, not the move list: nothing here says how many moves
        // the position actually has, and the panel must not imply that it does.
        exhaustive: false,
        note: format!("{n} draws from the rollout policy"),
    }
}

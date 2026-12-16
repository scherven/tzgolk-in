//! Play a game against the agents.
//!
//!     cargo run --release --bin play -- --agent data/net/ckpt/sfull.safetensors
//!
//! You take one of the four seats and type your turns; agents take the rest and
//! the screen is `bin/tui`'s, so the board, the temples and the card rows are
//! drawn exactly as the viewer draws them. What is different is the bottom of
//! the screen: instead of a shortlist somebody else chose from, it is the move
//! you are assembling, and a prompt.

use std::io;
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use rand::SeedableRng;
use ratatui::prelude::*;
use tzolkin::eval::{self, Ranking};
use tzolkin::game::Game;
use tzolkin::ids::*;
use tzolkin::play::{
    self, advance_seat, recall, scroll, submit, Console, Flow, Mode, Tone,
};
use tzolkin::record::{Agent, TurnOutcome};
use tzolkin::ui::{self, App, MoveSource, Thinking};

const SHOWN: usize = 10;

/// The strongest agent measured, per `docs/FINDINGS-net.md`: the trained net,
/// searched. A relative path, so it only resolves from the crate root — which
/// is where `cargo run` puts you and where the `--agent` fallback checks.
const DEFAULT_NET: &str = "data/net/ckpt/p2000.safetensors";

/// What to play when the net is not on disk. `deeper` is `cp=0.02,pmin=2`; the
/// budget is a quarter of the champion's, because a person waiting for three
/// seats to move wants a turn in a second, not four.
const DEFAULT_CHAMPION: &str = "mcts:2048:heuristic:deeper";
const HINT_BUDGET: Duration = Duration::from_secs(5);

const HELP: &str = "\
play -- play a game against the agents

USAGE
  cargo run --release --bin play -- [SEED] [--seat N] [--agent SPEC] [--vs N SPEC]...

OPTIONS
  --seat N       which seat you take: 0=Red 1=Green 2=Blue 3=Yellow. Default 0,
                 which is also the starting player.
  --agent SPEC   who plays every other seat. Defaults to the trained net --
                 mcts:2048:data/net/ckpt/p2000.safetensors@0.5:deeper,pri=eval,
                 the strongest agent measured -- falling back to the champion
                 search, mcts:2048:heuristic:deeper, if that file is not there.
                 The opening line says which one you got.
  --vs N SPEC    put SPEC in seat N specifically, overriding --agent. Repeatable.
  --advisor SPEC who answers `hint`. Defaults to the built-in evaluator, which
                 is fast and shallow; name a real agent to be told what a real
                 agent would play.

AGENT SPECS  (the same ones arena, selfplay and tui take)
  random                              the rollout policy
  heuristic[:K]                       one ply over K sampled turns
  minimax[:DEPTH[:MS[:WIDTH]]]        paranoid alpha-beta
  mcts:SIMS[:EVAL][:FLAGS]            tree search
  PATH.safetensors                    shorthand for mcts on a trained net

TYPING A TURN
  A turn is either placements or retrievals, never both.

    place tikal yaxchilan       put workers on the lowest free space of each
    place tikal:1 t:2           the same, with the space spelled out
    p t y                       gears take any prefix: p y t u c
    place first                 claim the first player space

    take tikal                  pick a worker up; its options are listed
    3                           ...and take option 3
    take tikal:5/3              both at once
    take uxmal:2/0 t:4/7        a whole retrieval on one line

    beg green                   before anything else: one step down the green
                                temple, corn set to 3
    undo / clear                back out one step, or all of them
    go                          play the move (an empty line does the same)

  Every option a worker has is listed, step-downs included: a worker on a high
  space may take any lower action on the same gear for one corn a space.

READING THE CARDS
  cards           the twelve face-up buildings and monuments, and what they do
  cards b14       one building; `cards m7` one monument; `cards 7` shows both
                  cards numbered 7, since the two decks number from 1 separately
  cards mine      what you have built
  A building's payoff is chained into the very choice that buys it, so the
  option list already says what it does. A monument hands you nothing when you
  take it and scores once at the end, so its line carries what it will score.

OTHER COMMANDS
  tab             step the Board panel through the five wheels, and back to
                  following the move you are assembling. Shift-Tab steps back,
                  `board tikal` pins one outright and `board off` unpins it.
                  The panel names every space of the gear it is showing: what it
                  pays this player, what it costs, and whether it is usable now.
  hint            rank the position -- the shortlist appears in the Moves panel
  play 2          play the second row of that shortlist outright
  find <text>     narrow a long option list; `find` alone clears it
  more / back     scroll a long option list  (PgDn / PgUp do the same)
  help            this text          quit    leave
";

// ---- background work ---------------------------------------------------

/// A search running off the draw loop, exactly as `bin/tui` runs one: the state
/// is `Copy` and the agent is behind an `Arc`, so nothing is borrowed across it
/// and the screen keeps redrawing while it thinks.
struct Bg {
    rx: mpsc::Receiver<Job>,
    started: Instant,
}

enum Job {
    Turn(PlayerId, Box<Option<TurnOutcome>>),
    /// A ranking, and the position it was asked about — so a hint that lands
    /// after the position moved on is dropped rather than shown against a board
    /// it does not describe.
    Hint(Box<Ranking>, Box<tzolkin::GameState>),
}

// ---- main --------------------------------------------------------------

fn main() -> io::Result<()> {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return Ok(());
    }
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut seed: u64 = rand::random();
    let mut you = 0usize;
    let mut agent_spec: Option<String> = None;
    let mut vs: [Option<String>; N_PLAYERS] = [const { None }; N_PLAYERS];
    let mut advisor: Option<String> = None;

    let mut i = 0;
    let next = |i: &mut usize, what: &str| -> String {
        *i += 1;
        match argv.get(*i) {
            Some(v) => v.clone(),
            None => {
                eprintln!("play: {what} needs a value");
                std::process::exit(2);
            }
        }
    };
    while i < argv.len() {
        match argv[i].as_str() {
            "--agent" => agent_spec = Some(next(&mut i, "--agent")),
            "--advisor" => advisor = Some(next(&mut i, "--advisor")),
            "--seat" => {
                let n = next(&mut i, "--seat");
                match n.parse::<usize>() {
                    Ok(n) if n < N_PLAYERS => you = n,
                    _ => {
                        eprintln!("play: --seat takes 0..3 (0=R 1=G 2=B 3=Y), got {n:?}");
                        std::process::exit(2);
                    }
                }
            }
            "--vs" => {
                let n = next(&mut i, "--vs");
                let spec = next(&mut i, "--vs N SPEC");
                match n.parse::<usize>() {
                    Ok(n) if n < N_PLAYERS => vs[n] = Some(spec),
                    _ => {
                        eprintln!("play: --vs takes a seat 0..3 then a spec, got {n:?}");
                        std::process::exit(2);
                    }
                }
            }
            a => match a.parse::<u64>() {
                Ok(v) => seed = v,
                Err(_) => {
                    eprintln!("play: unknown option {a}; --help lists them");
                    std::process::exit(2);
                }
            },
        }
        i += 1;
    }
    let you = PlayerId(you as u8);

    // With no `--agent`, play the strongest thing that is actually on disk.
    // The trained net is a file, and a file can be missing — a checkout without
    // `data/net/ckpt/` would otherwise fail at the first search rather than at
    // the argument. So it is *probed*, and what it fell back to is announced
    // rather than assumed: "the agents are good now" is only true of one of
    // these two.
    let (agent_spec, note) = match agent_spec {
        Some(s) => (s, String::new()),
        None => {
            let net = format!("mcts:2048:{DEFAULT_NET}@0.5:deeper,pri=eval");
            match std::path::Path::new(DEFAULT_NET).exists() {
                true => (net, String::new()),
                false => (
                    DEFAULT_CHAMPION.to_string(),
                    format!(" ({DEFAULT_NET} is not here, so this is the champion search)"),
                ),
            }
        }
    };

    let build = |what: &str, spec: &str| -> Arc<dyn Agent> {
        match tzolkin::record::parse_analysis_agent(spec) {
            Ok(a) => Arc::from(a),
            Err(e) => {
                eprintln!("play: {what} {spec}: {e}");
                std::process::exit(2);
            }
        }
    };
    // Your own seat stays empty. Everything downstream reads "no agent here" as
    // "a person is playing this seat", which is exactly what is true, and it
    // means the viewer's own `n`/autoplay paths can never move your workers.
    let mut seats = ui::Seats::default();
    for p in PlayerId::ALL {
        if p == you {
            seats.name_seat(p, "you");
            continue;
        }
        let spec = vs[p.idx()].clone().unwrap_or_else(|| agent_spec.clone());
        seats.set(p, build(&format!("seat {}", p.idx()), &spec));
    }
    let advisor: Option<Arc<dyn Agent>> = advisor.as_deref().map(|s| build("--advisor", s));


    // Setup, seat by seat in order, pausing at yours. The order is
    // `record::new_drafted_game`'s: a later seat drafts having seen where the
    // earlier ones stepped on the temples.
    let (mut game, deal) = Game::new_undrafted(seed);
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed ^ 0xD8AF7);
    for p in PlayerId::ALL {
        if p == you {
            break;
        }
        let kept = match seats.of(p) {
            Some(a) => a.draft(&game.state, p, deal[p.idx()], &mut rng),
            None => [deal[p.idx()][0], deal[p.idx()][1]],
        };
        game.keep_tiles(p, kept);
    }

    let colour = game.state.players[you.idx()].color;
    let mut app = App {
        game,
        seats,
        thinking: None,
        last_decisions: Vec::new(),
        last_played: None,
        ranking: play::no_hint(),
        selected: 0,
        source: MoveSource::Full,
        focus: None,
        autoplay: false,
        status: format!("seed {seed}"),
    };
    let mut con = Console::new(
        you,
        deal[you.idx()],
        format!(
            "You are {colour}, seat {}, against {}{note}. `help` for the commands.",
            you.idx(),
            ui::short_agent(&agent_spec),
        ),
    );
    con.note(format!("seed {seed}"));

    enable_raw_mode()?;
    io::stdout().execute(EnterAlternateScreen)?;
    let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let res = run(&mut term, &mut app, &mut con, deal, seed, advisor, rng);
    disable_raw_mode()?;
    io::stdout().execute(LeaveAlternateScreen)?;
    term.show_cursor()?;

    // Printed after the alternate screen is gone, so the result is still on the
    // terminal when the game is over.
    if app.game.state.over {
        let scores = app.game.state.scores();
        let w: Vec<String> = app
            .game
            .winners()
            .iter()
            .map(|p| app.game.state.players[p.idx()].color.to_string())
            .collect();
        println!("seed {seed} — {scores:?} — winner {}", w.join("/"));
    }
    res
}

#[allow(clippy::too_many_arguments)]
fn run<B: Backend>(
    term: &mut Terminal<B>,
    app: &mut App,
    con: &mut Console,
    deal: tzolkin::game::Deal,
    seed: u64,
    advisor: Option<Arc<dyn Agent>>,
    mut rng: rand::rngs::StdRng,
) -> io::Result<()> {
    let mut bg: Option<Bg> = None;
    let mut turn_cost: Option<Duration> = None;

    loop {
        if let (Some(t), Some(b)) = (app.thinking.as_mut(), bg.as_ref()) {
            t.elapsed = b.started.elapsed();
        }
        term.draw(|f| ui::draw_with(f, app, Some(con as &dyn ui::BottomPane)))?;

        if let Some(b) = &bg {
            match b.rx.try_recv() {
                Ok(job) => {
                    let took = b.started.elapsed();
                    bg = None;
                    app.thinking = None;
                    match job {
                        Job::Turn(p, outcome) => {
                            turn_cost = Some(took);
                            let colour = app.game.state.players[p.idx()].color;
                            match *outcome {
                                Some(o) => {
                                    con.note(format!("{colour}  {}", ui::row_text(&o.mv)));
                                    app.game.play(p, &o.mv);
                                }
                                None => con.note(format!("{colour}  no legal move")),
                            }
                            advance_seat(con, app, &mut rng);
                        }
                        Job::Hint(r, asked) => {
                            if *asked == app.game.state {
                                app.ranking = *r;
                                app.selected = 0;
                                con.hinted = true;
                                con.say(
                                    format!("{} · `play 1` takes the top row", app.ranking.note),
                                    Tone::Plain,
                                );
                            } else {
                                con.say("the position moved on, so that hint was dropped", Tone::Plain);
                            }
                        }
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    bg = None;
                    app.thinking = None;
                    con.say("the search thread stopped without an answer", Tone::Bad);
                }
            }
        }

        if event::poll(Duration::from_millis(if bg.is_some() { 40 } else { 80 }))? {
            if let Event::Key(k) = event::read()? {
                if k.kind != KeyEventKind::Press {
                    continue;
                }
                let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
                match k.code {
                    KeyCode::Char('c') if ctrl => return Ok(()),
                    KeyCode::Char('u') if ctrl => con.input.clear(),
                    KeyCode::Char(ch) => {
                        con.input.push(ch);
                        con.hpos = None;
                    }
                    KeyCode::Backspace => {
                        con.input.pop();
                    }
                    KeyCode::Esc => con.input.clear(),
                    KeyCode::Up => recall(con, -1),
                    KeyCode::Down => recall(con, 1),
                    KeyCode::PageDown => scroll(con, 1),
                    KeyCode::PageUp => scroll(con, -1),
                    // Not a letter, because every letter is something you are
                    // typing. Tab steps the Board panel through the five wheels
                    // and back to "follow my move"; Shift-Tab steps back.
                    KeyCode::Tab => {
                        app.step_focus_by(1);
                        con.say(play::focus_note(app), Tone::Plain);
                    }
                    KeyCode::BackTab => {
                        app.step_focus_by(-1);
                        con.say(play::focus_note(app), Tone::Plain);
                    }
                    KeyCode::Enter => {
                        let line = std::mem::take(&mut con.input);
                        if !line.trim().is_empty() {
                            con.history.push(line.clone());
                        }
                        con.hpos = None;
                        match submit(con, app, &line, deal, seed, &mut rng) {
                            Flow::Go => {}
                            Flow::Quit => return Ok(()),
                            // The console decided the position wants ranking;
                            // paying for it is this loop's business, and it is
                            // the loop that knows a search is already running.
                            Flow::Hint if bg.is_some() => {
                                con.say("already thinking about it", Tone::Plain)
                            }
                            Flow::Hint => begin_hint(con, app, &advisor, &mut bg),
                        }
                    }
                    _ => {}
                }
            }
        }

        // Whoever is next, gets to move. Never while a search is in flight and
        // never while the console is waiting on you — both of which are the same
        // rule: exactly one decision is outstanding at a time.
        if bg.is_none() && !con.mode.yours() {
            pump(con, app, &mut bg, turn_cost);
        }
    }
}

/// Whoever is next to act, gets to. Called only with nothing else outstanding.
fn pump(con: &mut Console, app: &mut App, bg: &mut Option<Bg>, prior: Option<Duration>) {
    if let Some(p) = play::open_turn(con, app) {
        begin_turn(con, app, p, bg, prior);
    }
}

fn begin_turn(
    con: &mut Console,
    app: &mut App,
    p: PlayerId,
    bg: &mut Option<Bg>,
    prior: Option<Duration>,
) {
    let Some(agent) = app.seats.of(p).cloned() else {
        // Only reachable if a seat lost its agent, which cannot happen — but a
        // silent skipped turn would be a rules break, so it is said out loud.
        con.say(format!("seat {} has no agent and cannot move", p.idx()), Tone::Bad);
        return;
    };
    let state = app.game.state;
    let seed = state.day as u64 * 977 + p.0 as u64;
    let colour = state.players[p.idx()].color;

    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
        let out = agent.play_turn(&state, p, 0.0, &mut rng);
        let _ = tx.send(Job::Turn(p, Box::new(out)));
    });

    con.mode = Mode::Waiting;
    app.thinking = Some(Thinking {
        what: format!("{colour} is thinking"),
        detail: ui::short_agent(app.seats.name(p)),
        elapsed: Duration::ZERO,
        stage: None,
        known: Vec::new(),
        prior,
    });
    *bg = Some(Bg { rx, started: Instant::now() });
}

fn begin_hint(con: &mut Console, app: &mut App, advisor: &Option<Arc<dyn Agent>>, bg: &mut Option<Bg>) {
    let state = app.game.state;
    let p = con.you;
    let a = advisor.clone();
    app.source = if a.is_some() { MoveSource::Agent } else { MoveSource::Full };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let r = match &a {
            Some(a) => a
                .ranked_moves(&state, p, SHOWN)
                .unwrap_or_else(|| eval::rank_all_capped(&state, p, SHOWN, HINT_BUDGET)),
            None => eval::rank_all_capped(&state, p, SHOWN, HINT_BUDGET),
        };
        let _ = tx.send(Job::Hint(Box::new(r), Box::new(state)));
    });
    app.thinking = Some(Thinking {
        what: "ranking your options".into(),
        detail: match advisor {
            Some(a) => format!("{} · its own ranking", ui::short_agent(&a.name())),
            None => format!("eval::margin over every legal move, capped at {HINT_BUDGET:?}"),
        },
        elapsed: Duration::ZERO,
        stage: None,
        known: Vec::new(),
        prior: None,
    });
    *bg = Some(Bg { rx, started: Instant::now() });
}

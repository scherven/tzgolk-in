//! `bin/play`: typing a turn.
//!
//! Two things are worth proving here and one is not. The console must never
//! produce a move the engine refuses — that is what makes it a *player* rather
//! than a second, divergent implementation of the rules — and the screen must
//! never panic at any terminal size in any of the states it can be in. What is
//! not worth proving is the exact wording of a message.

use rand::{Rng, SeedableRng};
use ratatui::backend::TestBackend;
use ratatui::Terminal;

use tzolkin::game::Game;
use tzolkin::ids::*;
use tzolkin::moves::{self, MoveKind};
use tzolkin::play::{self, Cmd, Console, Draft, Flow, Mode, Spot};
use tzolkin::ui::{self, App, MoveSource};

// ---- naming spaces -----------------------------------------------------

#[test]
fn spots_parse_the_way_a_person_writes_them() {
    assert_eq!(play::parse_spot("tikal").unwrap(), Spot::Gear(Gear::Tikal, None));
    assert_eq!(play::parse_spot("tikal:3").unwrap(), Spot::Gear(Gear::Tikal, Some(3)));
    assert_eq!(play::parse_spot("t3").unwrap(), Spot::Gear(Gear::Tikal, Some(3)));
    assert_eq!(play::parse_spot("[tikal:3]").unwrap(), Spot::Gear(Gear::Tikal, Some(3)));
    assert_eq!(play::parse_spot("UXMAL").unwrap(), Spot::Gear(Gear::Uxmal, None));
    assert_eq!(play::parse_spot("chichen").unwrap(), Spot::Gear(Gear::Chichen, None));
    assert_eq!(play::parse_spot("first").unwrap(), Spot::First);

    // The five gears begin with five different letters, so one letter is a
    // complete spelling of the board. If a gear is ever renamed and two
    // collide, this is the test that says so.
    for g in Gear::ALL {
        let first = &g.name()[..1].to_ascii_lowercase();
        assert_eq!(play::gear_named(first), Some(g), "{first:?} is no longer unique");
    }
}

#[test]
fn a_space_off_the_end_of_a_gear_is_refused() {
    // Palenque has spaces 0..7; Chichen Itza has 0..10.
    assert!(play::parse_spot("palenque:8").is_err());
    assert!(play::parse_spot("chichen:10").is_ok());
    assert!(play::parse_spot("chichen:11").is_err());
    assert!(play::parse_spot("wibble").is_err());
}

#[test]
fn a_bare_number_is_an_option_pick() {
    assert!(matches!(play::parse("3"), Ok(Cmd::Pick(3))));
    assert!(matches!(play::parse(""), Ok(Cmd::Go)));
    assert!(matches!(play::parse("  "), Ok(Cmd::Go)));
    assert!(matches!(play::parse("undo"), Ok(Cmd::Undo)));
    assert!(matches!(play::parse("skip"), Ok(Cmd::Pick(0))));
    match play::parse("place p:0 tikal t3").unwrap() {
        Cmd::Place(v) => assert_eq!(v.len(), 3),
        _ => panic!("not a placement"),
    }
    match play::parse("take tikal:5/3 u:2/0").unwrap() {
        Cmd::Take(v) => {
            assert_eq!(v[0], (Spot::Gear(Gear::Tikal, Some(5)), Some(3)));
            assert_eq!(v[1], (Spot::Gear(Gear::Uxmal, Some(2)), Some(0)));
        }
        _ => panic!("not a retrieval"),
    }
    assert!(play::parse("frobnicate").is_err());
}

// ---- the draft ---------------------------------------------------------

#[test]
fn a_placement_costs_what_the_rules_say_it_costs() {
    let mut game = Game::new(11);
    let p = game.state.current;
    game.state.players[p.idx()].corn = 20;
    let mut d = Draft::new(&game.state, p);

    // Palenque's entry space is 0 and the first worker of the turn is free.
    d.place(Spot::Gear(Gear::Palenque, None)).unwrap();
    assert_eq!(d.cost, 0);
    // The second worker of the turn costs one corn on top of its space.
    d.place(Spot::Gear(Gear::Tikal, None)).unwrap();
    assert_eq!(d.cost, 1);
    // The third costs two, plus the space it lands on -- Palenque's lowest free
    // is now 1, so three.
    d.place(Spot::Gear(Gear::Palenque, None)).unwrap();
    assert_eq!(d.cost, 4);

    let m = d.finish().unwrap();
    assert_eq!(m.corn_cost, 4);
    moves::check_move(&game.state, p, &m).unwrap();
}

#[test]
fn a_space_number_that_is_not_the_lowest_free_one_is_refused() {
    let game = Game::new(11);
    let p = game.state.current;
    let mut d = Draft::new(&game.state, p);
    // Everything is empty, so 0 is the only space a worker may enter on.
    assert!(d.place(Spot::Gear(Gear::Tikal, Some(3))).is_err());
    d.place(Spot::Gear(Gear::Tikal, Some(0))).unwrap();
    // ...and now 1 is.
    assert!(d.place(Spot::Gear(Gear::Tikal, Some(0))).is_err());
    d.place(Spot::Gear(Gear::Tikal, Some(1))).unwrap();
}

#[test]
fn a_turn_is_placements_or_retrievals_and_never_both() {
    let mut game = Game::new(11);
    let p = game.state.current;
    game.state.players[p.idx()].corn = 20;

    let mut d = Draft::new(&game.state, p);
    d.place(Spot::Gear(Gear::Tikal, None)).unwrap();
    assert!(d.take(Spot::Gear(Gear::Tikal, None)).is_err());

    // A worker on the board, and the other way round.
    let w = game.state.available(p).next().unwrap();
    game.state.place_worker(w, Gear::Uxmal, Pos(0));
    let mut d = Draft::new(&game.state, p);
    d.take(Spot::Gear(Gear::Uxmal, None)).unwrap();
    assert!(d.place(Spot::Gear(Gear::Tikal, None)).is_err());
}

#[test]
fn undo_walks_the_draft_back_step_by_step() {
    let mut game = Game::new(11);
    let p = game.state.current;
    game.state.players[p.idx()].corn = 20;
    let mut d = Draft::new(&game.state, p);

    d.place(Spot::Gear(Gear::Tikal, None)).unwrap();
    d.place(Spot::Gear(Gear::Uxmal, None)).unwrap();
    assert_eq!(d.cost, 1);
    d.undo().unwrap();
    assert_eq!(d.cost, 0);
    assert_eq!(d.partial().unwrap().n_workers(), 1);
    d.undo().unwrap();
    assert!(d.is_empty());
    assert!(d.undo().is_err());
}

#[test]
fn a_worker_in_hand_blocks_everything_until_it_is_told_what_to_do() {
    let mut game = Game::new(11);
    let p = game.state.current;
    let w = game.state.available(p).next().unwrap();
    game.state.place_worker(w, Gear::Palenque, Pos(2));

    let mut d = Draft::new(&game.state, p);
    d.take(Spot::Gear(Gear::Palenque, None)).unwrap();
    assert!(d.pending.is_some());
    assert!(d.finish().is_err(), "an unresolved pickup is not a move");
    assert!(d.take(Spot::Gear(Gear::Palenque, None)).is_err());
    assert!(d.pick(99_999).is_err());

    // Option 0 is always the free "just take the worker back".
    d.pick(0).unwrap();
    assert!(d.pending.is_none());
    let m = d.finish().unwrap();
    moves::check_move(&game.state, p, &m).unwrap();
}

#[test]
fn begging_comes_first_and_only_when_it_is_legal() {
    let mut game = Game::new(11);
    let p = game.state.current;

    game.state.players[p.idx()].corn = 9;
    let mut d = Draft::new(&game.state, p);
    assert!(d.beg(Temple::Green).is_err(), "9 corn is not destitute");

    game.state.players[p.idx()].corn = 1;
    let mut d = Draft::new(&game.state, p);
    d.beg(Temple::Green).unwrap();
    assert_eq!(d.budget, 3, "begging sets corn to three");
    // Not twice, and not after a placement.
    assert!(d.beg(Temple::Brown).is_err());
    d.place(Spot::Gear(Gear::Tikal, None)).unwrap();
    assert!(d.beg(Temple::Brown).is_err());

    let m = d.finish().unwrap();
    assert_eq!(m.beg, Some(Temple::Green));
    moves::check_move(&game.state, p, &m).unwrap();
}

/// The claim the whole module rests on: anything the console will let you
/// submit, the engine accepts.
///
/// Played out over whole games rather than over hand-built positions, because
/// the interesting refusals are late — a worker high on a gear with a dozen
/// step-downs, a player who cannot afford the space they typed — and those only
/// happen once the board has filled up.
#[test]
fn every_move_the_draft_will_finish_is_one_the_engine_accepts() {
    let mut rng = rand::rngs::StdRng::seed_from_u64(20260910);
    let mut placements = 0usize;
    let mut retrievals = 0usize;
    let mut begged = 0usize;

    for seed in 0..12u64 {
        let mut game = Game::new(seed);
        let human = PlayerId((seed % 4) as u8);
        let mut guard = 0;
        while !game.state.over && guard < 400 {
            guard += 1;
            let p = game.state.current;
            let m = if p == human && moves::has_normal_move(&game.state, p) {
                // Assemble a turn the way a person would: a few decisions, each
                // one taken off the list the draft is offering right now.
                let mut d = Draft::new(&game.state, p);
                if rng.gen_bool(0.1) {
                    for t in Temple::ALL {
                        if d.beg(t).is_ok() {
                            begged += 1;
                            break;
                        }
                    }
                }
                let retrieving = game.state.on_board(p).next().is_some() && rng.gen_bool(0.6);
                for _ in 0..rng.gen_range(1..=3) {
                    if retrieving {
                        let on: Vec<Gear> = game
                            .state
                            .on_board(p)
                            .filter_map(|w| game.state.loc(w).on_board().map(|(g, _)| g))
                            .collect();
                        let Some(&g) = on.get(rng.gen_range(0..on.len().max(1))) else {
                            break;
                        };
                        // `take` names a gear; where two of your workers share
                        // one it wants the space too, and that refusal is
                        // itself part of what is under test.
                        if d.take(Spot::Gear(g, None)).is_err() {
                            continue;
                        }
                        let n = d.pending.as_ref().unwrap().choices.len();
                        d.pick(rng.gen_range(0..n)).unwrap();
                    } else {
                        let g = Gear::ALL[rng.gen_range(0..5)];
                        let _ = d.place(Spot::Gear(g, None));
                    }
                }
                match d.finish() {
                    Ok(m) => {
                        match &m.kind {
                            MoveKind::Place(_) => placements += 1,
                            MoveKind::Retrieve(_) => retrievals += 1,
                            MoveKind::Pity { .. } => {}
                        }
                        m
                    }
                    // Nothing landed this turn -- every option the sampler
                    // reached was unaffordable. Fall through to the engine's
                    // own move so the game keeps going.
                    Err(_) => match moves::sample_legal_move(&game.state, p, &mut game.rng) {
                        Some(m) => m,
                        None => break,
                    },
                }
            } else {
                match moves::sample_legal_move(&game.state, p, &mut game.rng) {
                    Some(m) => m,
                    None => break,
                }
            };
            // The point of the test. `finish` already runs this; running it
            // again here means the assertion holds even if `finish` stops.
            moves::check_move(&game.state, p, &m)
                .unwrap_or_else(|e| panic!("seed {seed} day {}: {e}", game.state.day));
            game.play(p, &m);
            tzolkin::invariants::validate(&game.state)
                .unwrap_or_else(|e| panic!("seed {seed} day {}: {e}", game.state.day));
            game.state.current = game.state.current.next(1);
            if game.state.current == game.state.first_player {
                game.end_round_public();
                game.state.current = game.state.first_player;
            }
        }
    }
    // A run that never reached one of the two halves would pass the assertion
    // above while testing half of what it claims to.
    assert!(placements > 50, "only {placements} placements assembled");
    assert!(retrievals > 50, "only {retrievals} retrievals assembled");
    assert!(begged > 0, "never reached the begging path");
}

// ---- a game played by typing -------------------------------------------

/// Build a table with a person in seat 0 and nobody else, past the draft.
fn table(seed: u64) -> (App, Console, tzolkin::game::Deal, rand::rngs::StdRng) {
    let (game, deal) = Game::new_undrafted(seed);
    let app = App {
        game,
        seats: ui::Seats::default(),
        thinking: None,
        last_decisions: Vec::new(),
        last_played: None,
        ranking: play::no_hint(),
        selected: 0,
        source: MoveSource::Full,
        focus: None,
        autoplay: false,
        status: String::new(),
    };
    let con = Console::new(PlayerId(0), deal[0], "hello".into());
    (app, con, deal, rand::rngs::StdRng::seed_from_u64(seed))
}

#[test]
fn a_typed_turn_reaches_the_board() {
    let (mut app, mut con, deal, mut rng) = table(5);

    // The opening draft.
    assert!(matches!(con.mode, Mode::Tiles(_)));
    assert!(matches!(
        play::submit(&mut con, &mut app, "keep 9 9", deal, 5, &mut rng),
        Flow::Go
    ));
    assert!(matches!(con.mode, Mode::Tiles(_)), "a bad keep leaves you in the draft");
    play::submit(&mut con, &mut app, "keep 1 3", deal, 5, &mut rng);
    assert!(matches!(con.mode, Mode::Waiting));

    // Seat 0 is to move. `pump` lives in the binary, so the turn is opened here
    // the way the loop opens it.
    con.mode = Mode::Turn(Box::new(Draft::new(&app.game.state, PlayerId(0))));
    app.game.state.players[0].corn = 20;
    con.mode = Mode::Turn(Box::new(Draft::new(&app.game.state, PlayerId(0))));

    play::submit(&mut con, &mut app, "place palenque tikal", deal, 5, &mut rng);
    play::submit(&mut con, &mut app, "go", deal, 5, &mut rng);

    // Two workers on the board, in the spaces named, and the turn has moved on.
    let g = &app.game.state;
    assert_eq!(g.gears[Gear::Palenque.idx()].at(Pos(0)).map(|w| w.owner()), Some(PlayerId(0)));
    assert_eq!(g.gears[Gear::Tikal.idx()].at(Pos(0)).map(|w| w.owner()), Some(PlayerId(0)));
    assert_eq!(g.players[0].corn, 19, "the second worker of a turn costs one corn");
    assert!(matches!(con.mode, Mode::Waiting));
}

#[test]
fn a_typed_retrieval_reaches_the_board() {
    let (mut app, mut con, deal, mut rng) = table(6);
    play::submit(&mut con, &mut app, "keep 1 2", deal, 6, &mut rng);

    let p = PlayerId(0);
    let w = app.game.state.available(p).next().unwrap();
    app.game.state.place_worker(w, Gear::Palenque, Pos(3));
    con.mode = Mode::Turn(Box::new(Draft::new(&app.game.state, p)));

    play::submit(&mut con, &mut app, "take palenque", deal, 6, &mut rng);
    match &con.mode {
        Mode::Turn(d) => assert!(d.pending.is_some(), "the worker should be in hand"),
        _ => panic!("not in a turn"),
    }
    // Option 0 is the free skip, which is legal at every space.
    play::submit(&mut con, &mut app, "0", deal, 6, &mut rng);
    play::submit(&mut con, &mut app, "", deal, 6, &mut rng);

    assert_eq!(app.game.state.loc(w), tzolkin::WorkerLoc::Available);
    assert!(matches!(con.mode, Mode::Waiting));
}

#[test]
fn a_refused_line_changes_nothing() {
    let (mut app, mut con, deal, mut rng) = table(7);
    play::submit(&mut con, &mut app, "keep 1 2", deal, 7, &mut rng);
    app.game.state.players[0].corn = 0;
    con.mode = Mode::Turn(Box::new(Draft::new(&app.game.state, PlayerId(0))));
    let before = app.game.state;

    for line in [
        "place tikal:4",        // not the lowest free space
        "place tikal tikal",    // the second worker costs corn there is none of
        "take tikal",           // no worker there
        "beg purple",           // not a temple
        "wibble",               // not a command
        "play 3",               // no shortlist
    ] {
        play::submit(&mut con, &mut app, line, deal, 7, &mut rng);
        assert_eq!(app.game.state, before, "{line:?} moved the board");
    }
    // ...and the first free placement still works afterwards.
    play::submit(&mut con, &mut app, "place tikal", deal, 7, &mut rng);
    play::submit(&mut con, &mut app, "go", deal, 7, &mut rng);
    assert_ne!(app.game.state, before);
}

#[test]
fn quit_is_the_only_thing_that_quits() {
    let (mut app, mut con, deal, mut rng) = table(8);
    assert!(matches!(play::submit(&mut con, &mut app, "q", deal, 8, &mut rng), Flow::Quit));
    assert!(matches!(play::submit(&mut con, &mut app, "help", deal, 8, &mut rng), Flow::Go));
    assert!(matches!(con.overlay, tzolkin::play::Overlay::Help));
}

/// A whole game, typed.
///
/// The round flow in `play.rs` is a *second* copy of `record::play_game`'s —
/// turns in seat order from the first player, then `resolve_first_player`, then
/// the extra-day decision, then one `advance_days`. A copy is only justified
/// because the extra day has to become a prompt when you are the one who
/// claimed the marker; everything else about it has to be identical, and this
/// is what says so. It plays to the last day, checking every move against the
/// engine and every position against the invariants.
#[test]
fn a_whole_game_can_be_played_by_typing() {
    use tzolkin::record::Agent;

    let seed = 21;
    let (mut game, deal) = Game::new_undrafted(seed);
    let bot = tzolkin::record::parse_analysis_agent("heuristic:8").unwrap();
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
    let you = PlayerId(2);
    for p in PlayerId::ALL {
        if p == you {
            continue;
        }
        if p.idx() < you.idx() {
            game.keep_tiles(p, bot.draft(&game.state, p, deal[p.idx()], &mut rng));
        }
    }
    let mut app = App {
        game,
        seats: ui::Seats::named(["bot", "bot", "you", "bot"]),
        thinking: None,
        last_decisions: Vec::new(),
        last_played: None,
        ranking: play::no_hint(),
        selected: 0,
        source: MoveSource::Full,
        focus: None,
        autoplay: false,
        status: String::new(),
    };
    let mut con = Console::new(you, deal[you.idx()], String::new());
    play::submit(&mut con, &mut app, "keep 2 4", deal, seed, &mut rng);
    // The seats after yours draft once you have, which `submit` does not do
    // here because this table has no agents in `Seats` to ask.
    for p in PlayerId::ALL {
        if p.idx() > you.idx() {
            let kept = bot.draft(&app.game.state, p, deal[p.idx()], &mut rng);
            app.game.keep_tiles(p, kept);
        }
    }

    let mut typed = 0usize;
    let mut extra_days = 0usize;
    let mut pities = 0usize;
    let mut guard = 0;
    while !app.game.state.over && guard < 500 {
        guard += 1;
        // The extra-day prompt interrupts the turn order, so it is answered
        // before anyone is asked to move.
        if let Mode::ExtraDay(_) = con.mode {
            extra_days += 1;
            play::submit(&mut con, &mut app, "yes", deal, seed, &mut rng);
            continue;
        }
        match play::open_turn(&mut con, &mut app) {
            Some(p) => {
                let before = app.game.state;
                if let Some(out) = bot.play_turn(&before, p, 0.0, &mut rng) {
                    moves::check_move(&before, p, &out.mv).unwrap();
                    app.game.play(p, &out.mv);
                }
                play::advance_seat(&mut con, &mut app, &mut rng);
            }
            None => match &con.mode {
                Mode::Over => break,
                Mode::Pity(_) => {
                    pities += 1;
                    play::submit(&mut con, &mut app, "0", deal, seed, &mut rng);
                }
                Mode::Turn(_) => {
                    typed += 1;
                    // Type a turn the way a person would, preferring to
                    // retrieve so the pickup path is exercised.
                    let on: Vec<String> = app
                        .game
                        .state
                        .on_board(you)
                        .filter_map(|w| app.game.state.loc(w).on_board())
                        .map(|(g, p)| format!("{}:{}", &g.name().to_lowercase()[..1], p.0))
                        .collect();
                    let line = match on.first() {
                        Some(spot) if rng.gen_bool(0.7) => format!("take {spot}"),
                        _ => "place palenque".to_string(),
                    };
                    play::submit(&mut con, &mut app, &line, deal, seed, &mut rng);
                    // Whatever that left behind: an option to pick, or a move
                    // to play. An empty line is `go`.
                    if let Mode::Turn(d) = &con.mode {
                        if d.pending.is_some() {
                            play::submit(&mut con, &mut app, "1", deal, seed, &mut rng);
                        }
                    }
                    play::submit(&mut con, &mut app, "", deal, seed, &mut rng);
                    // A turn that produced nothing playable must not stall the
                    // game. Walk the board — and then the temples, because a
                    // player under three corn whose every entry space costs
                    // more than they have must beg before they can place, and
                    // that is a line only the console can offer.
                    // Every worker is named by the space it stands on, because
                    // two of yours on one gear are two different actions and
                    // the console is right to refuse a bare gear name for them.
                    let standing: Vec<String> = app
                        .game
                        .state
                        .on_board(you)
                        .filter_map(|w| app.game.state.loc(w).on_board())
                        .map(|(g, p)| format!("{}:{}", &g.name().to_lowercase()[..1], p.0))
                        .collect();
                    let mut scripts: Vec<Vec<String>> = Vec::new();
                    for pre in ["", "beg brown", "beg yellow", "beg green"] {
                        let head: Vec<String> = if pre.is_empty() {
                            vec![]
                        } else {
                            vec![pre.to_string()]
                        };
                        for g in Gear::ALL {
                            let mut place = head.clone();
                            place.extend([
                                format!("place {}", &g.name().to_lowercase()[..1]),
                                String::new(),
                            ]);
                            scripts.push(place);
                        }
                        for spot in &standing {
                            let mut take = head.clone();
                            take.extend([format!("take {spot}"), "0".into(), String::new()]);
                            scripts.push(take);
                        }
                    }
                    for script in scripts {
                        if !matches!(con.mode, Mode::Turn(_)) {
                            break;
                        }
                        play::submit(&mut con, &mut app, "clear", deal, seed, &mut rng);
                        for line in script {
                            play::submit(&mut con, &mut app, &line, deal, seed, &mut rng);
                        }
                    }
                    assert!(
                        !matches!(con.mode, Mode::Turn(_)),
                        "day {}: no line ended the turn — last refusal: {:?}",
                        app.game.state.day,
                        con.msg.0
                    );
                }
                _ => {}
            },
        }
        tzolkin::invariants::validate(&app.game.state)
            .unwrap_or_else(|e| panic!("day {}: {e}", app.game.state.day));
    }

    assert!(app.game.state.over, "the game did not finish in {guard} steps");
    assert_eq!(
        app.game.state.day,
        tzolkin::state::LAST_DAY,
        "the calendar must run out, not stop early"
    );
    assert!(typed > 20, "only {typed} turns were typed");
    let _ = (extra_days, pities);
    // A finished game scores, and somebody wins it.
    assert!(!app.game.state.winners().is_empty());
}

#[test]
fn cards_can_be_looked_up_by_name() {
    use tzolkin::play::{CardRef, Overlay};
    let (mut app, mut con, deal, mut rng) = table(9);
    play::submit(&mut con, &mut app, "keep 1 2", deal, 9, &mut rng);

    let rows = |con: &Console| match &con.overlay {
        Overlay::Cards { rows, .. } => rows.clone(),
        _ => panic!("not showing cards"),
    };

    // Bare `cards` is the six buildings and six monuments on the table.
    play::submit(&mut con, &mut app, "cards", deal, 9, &mut rng);
    assert_eq!(rows(&con).len(), 12);

    play::submit(&mut con, &mut app, "cards b14", deal, 9, &mut rng);
    assert_eq!(rows(&con), vec![CardRef::Building(BuildingId(14))]);
    play::submit(&mut con, &mut app, "cards m7", deal, 9, &mut rng);
    assert_eq!(rows(&con), vec![CardRef::Monument(MonumentId(7))]);
    play::submit(&mut con, &mut app, "cards b2 m3", deal, 9, &mut rng);
    assert_eq!(rows(&con).len(), 2);

    // The id spaces overlap, so a bare number below fourteen is *both* cards
    // rather than a guess at one of them.
    play::submit(&mut con, &mut app, "cards 7", deal, 9, &mut rng);
    assert_eq!(
        rows(&con),
        vec![CardRef::Building(BuildingId(7)), CardRef::Monument(MonumentId(7))]
    );
    // ...and above thirteen there is only one card it can be.
    play::submit(&mut con, &mut app, "cards 20", deal, 9, &mut rng);
    assert_eq!(rows(&con), vec![CardRef::Building(BuildingId(20))]);

    // Nothing owned yet, and nothing invented.
    for bad in ["cards mine", "cards m20", "cards b99", "cards 99", "cards wibble"] {
        play::submit(&mut con, &mut app, "cards", deal, 9, &mut rng);
        play::submit(&mut con, &mut app, bad, deal, 9, &mut rng);
        assert!(
            matches!(con.overlay, Overlay::None),
            "{bad:?} should have been refused, not shown"
        );
    }

    // Once you own one, `cards mine` finds it.
    app.game.state.players[con.you.idx()].push_building(BuildingId(3));
    play::submit(&mut con, &mut app, "cards mine", deal, 9, &mut rng);
    assert_eq!(rows(&con), vec![CardRef::Building(BuildingId(3))]);
}

#[test]
fn an_option_says_what_the_card_it_buys_is_for() {
    use tzolkin::effect::{Choice, Effect};
    let g = Game::new(4).state;

    // A building's payoff is chained into the very choice that buys it, so the
    // line already says what it does; all the card token has to add is its
    // price and colour.
    let build = Choice::of([
        Effect::Res(Resource::Wood, -1),
        Effect::Build(BuildingId(1)),
        Effect::FreeWorker(1),
    ]);
    let text = play::describe(&build, &g);
    assert!(text.contains("build #1"), "{text:?}");
    assert!(text.contains("free worker+1"), "the payoff is on the line: {text:?}");

    // A monument hands you nothing now, so nothing else on the line can say
    // what it is for. It has to carry its own scoring.
    let take = Choice::of([Effect::Res(Resource::Gold, -4), Effect::TakeMonument(MonumentId(7))]);
    let text = play::describe(&take, &g);
    assert!(text.contains("monument #7"), "{text:?}");
    assert!(
        text.contains(&tzolkin::ui::monument_text(MonumentId(7))),
        "a monument option must say what it scores: {text:?}"
    );
}

// ---- what the board says a space is for --------------------------------

/// Palenque's jungle pays 5/7/9 corn and 2/3/4 wood, and the panel has to say
/// so. It used to say `+corn / +blk`.
///
/// The five spellings of a jungle space — wood off the top, corn from
/// underneath at the cost of a temple step, once per temple — are too many for
/// any of `summarise`'s earlier arms, so the label falls to `verbs`, which
/// drops amounts by design. It now tries the exact ones first.
#[test]
fn the_palenque_jungle_says_how_much_it_pays() {
    let mut g = Game::new(2).state;
    let p = g.current;
    // No research, so the yields are the ones printed on the board rather than
    // this player's bonuses on top of them.
    g.research[p.idx()] = [0; 4];
    g.players[p.idx()].corn = 10;

    for (pos, corn, wood) in [(3u8, 5, 2), (4, 7, 3), (5, 9, 4)] {
        let label = ui::space_info(&g, p, Gear::Palenque, Pos(pos)).label;
        assert!(
            label.contains(&format!("{corn} corn")),
            "Palenque {pos} pays {corn} corn, and the label says {label:?}"
        );
        assert!(
            label.contains(&format!("{wood}W")),
            "Palenque {pos} pays {wood} wood, and the label says {label:?}"
        );
    }

    // The bonuses ride on top, because the label comes out of the generator and
    // not out of a table of yields.
    g.research[p.idx()][Science::Agriculture.idx()] = 3;
    let label = ui::space_info(&g, p, Gear::Palenque, Pos(5)).label;
    assert!(
        !label.contains("9 corn"),
        "an agriculturalist gets more than the printed nine: {label:?}"
    );
}

/// The guard on that: `shapes` stops collecting at a cap, so a short list of
/// leading terms can stand for hundreds of spellings rather than for a simple
/// space. Uxmal 2 is the market, and every one of its first twelve spellings
/// begins `+1W` — reading that as "this space pays a wood" would summarise the
/// cap instead of the space.
#[test]
fn a_wide_space_is_not_summarised_from_a_truncated_list() {
    let mut g = Game::new(11).state;
    let p = g.current;
    // Rich enough that the market offers far more than the cap can hold.
    g.players[p.idx()].corn = 30;
    g.players[p.idx()].res = [7, 7, 7, 0];

    let label = ui::space_info(&g, p, Gear::Uxmal, Pos(2)).label;
    assert!(
        label.len() > 4 && !label.starts_with("+1W"),
        "the market summarised itself from its first twelve spellings: {label:?}"
    );
    // The mirror, likewise: it is any action from another gear, not the first
    // one the walk happened to reach.
    let label = ui::space_info(&g, p, Gear::Uxmal, Pos(5)).label;
    assert_ne!(label, "build", "the mirror is not a build space");
}

#[test]
fn the_board_panel_can_be_walked_through_the_wheels() {
    use tzolkin::play::board;
    let (mut app, mut con, _deal, _rng) = table(12);
    assert_eq!(app.focus, None, "unpinned, so it follows the move being built");

    // Tab, five times, then back to following the move.
    for g in Gear::ALL {
        board(&mut con, &mut app, None);
        assert_eq!(app.focus, Some(g));
    }
    board(&mut con, &mut app, None);
    assert_eq!(app.focus, None, "the cycle comes back round to following");

    // ...and the same in reverse, which is Shift-Tab.
    board(&mut con, &mut app, Some("back"));
    assert_eq!(app.focus, Some(Gear::Chichen), "stepping back from unpinned");

    // Named outright.
    board(&mut con, &mut app, Some("tikal"));
    assert_eq!(app.focus, Some(Gear::Tikal));
    board(&mut con, &mut app, Some("u"));
    assert_eq!(app.focus, Some(Gear::Uxmal));
    board(&mut con, &mut app, Some("off"));
    assert_eq!(app.focus, None);

    // A name that is not a gear changes nothing and says so.
    board(&mut con, &mut app, Some("tikal"));
    board(&mut con, &mut app, Some("wibble"));
    assert_eq!(app.focus, Some(Gear::Tikal), "a bad name moved the panel");
    assert!(con.msg.0.contains("not a gear"), "{:?}", con.msg.0);
}

// ---- the screen --------------------------------------------------------

/// Every state the console can be in, at every plausible terminal size.
#[test]
fn the_console_renders_at_many_sizes() {
    let (mut app, mut con, _deal, _rng) = table(3);
    for _ in 0..9 {
        app.game.play_round();
    }
    let p = app.game.state.current;
    app.ranking = tzolkin::eval::rank_all(&app.game.state, p, 10);
    app.selected = app.ranking.moves.len().saturating_sub(1);
    con.you = p;
    con.log = (0..40).map(|i| format!("line {i} {}", "x".repeat(120))).collect();
    con.msg = ("x".repeat(300), tzolkin::play::Tone::Bad);

    // A pickup with a long option list, which is the widest thing the pane
    // draws and the one with column arithmetic in it.
    let mut deep = Draft::new(&app.game.state, p);
    let w = app.game.state.available(p).next();
    let mut with_pickup = None;
    if let Some(w) = w {
        let mut g = app.game.state;
        g.players[p.idx()].corn = 20;
        g.players[p.idx()].res = [5, 5, 5, 2];
        g.retrieve_worker(w);
        g.place_worker(w, Gear::Uxmal, Pos(7));
        let mut d = Draft::new(&g, p);
        d.take(Spot::Gear(Gear::Uxmal, Some(7))).unwrap();
        with_pickup = Some(d);
    }
    let _ = deep.place(Spot::Gear(Gear::Tikal, None));

    let modes = |d: &Option<Draft>| -> Vec<Mode> {
        let mut v = vec![
            Mode::Tiles([0, 1, 2, 3]),
            Mode::Turn(Box::new(Draft::new(&app.game.state, p))),
            Mode::Pity(moves::pity_moves(&app.game.state, p)),
            Mode::ExtraDay(p),
            Mode::Waiting,
            Mode::Over,
        ];
        if d.is_some() {
            v.push(Mode::Turn(Box::new(Draft::new(&app.game.state, p))));
        }
        v
    };

    for &(w, h) in &[(80u16, 24u16), (100, 30), (132, 44), (200, 60), (60, 20), (240, 80)] {
        for mode in modes(&with_pickup) {
            con.mode = mode;
            // Every overlay too: the card list takes the whole body rather
            // than the bottom strip, so it is laid out against a rect no other
            // pane ever sees.
            let all_cards: Vec<tzolkin::play::CardRef> = (1..=32u8)
                .map(|i| tzolkin::play::CardRef::Building(BuildingId(i)))
                .chain((1..=13u8).map(|i| tzolkin::play::CardRef::Monument(MonumentId(i))))
                .collect();
            for overlay in [
                tzolkin::play::Overlay::None,
                tzolkin::play::Overlay::Help,
                tzolkin::play::Overlay::Cards {
                    title: "x".repeat(200),
                    rows: all_cards.clone(),
                },
                tzolkin::play::Overlay::Cards {
                    title: "one".into(),
                    rows: vec![tzolkin::play::CardRef::Monument(MonumentId(7))],
                },
                tzolkin::play::Overlay::Cards { title: "none".into(), rows: Vec::new() },
            ] {
                con.overlay = overlay;
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| ui::draw_with(f, &app, Some(&con as &dyn ui::BottomPane)))
                    .unwrap_or_else(|e| panic!("{w}x{h}: {e}"));
            }
        }
        // The pickup pane, separately, because it owns the whole pane.
        if let Some(d) = &with_pickup {
            con.overlay = tzolkin::play::Overlay::None;
            con.mode = Mode::Turn(Box::new(clone_draft(d)));
            for scroll in [0usize, 4, 400] {
                con.scroll = scroll;
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| ui::draw_with(f, &app, Some(&con as &dyn ui::BottomPane)))
                    .unwrap_or_else(|e| panic!("{w}x{h} pickup at scroll {scroll}: {e}"));
            }
            con.scroll = 0;
        }
    }
}

/// `Draft` is not `Clone` — it holds a whole `GameState` and a decision list,
/// and nothing in the program copies one. Rebuilt here instead.
fn clone_draft(d: &Draft) -> Draft {
    let mut out = Draft::new(d.start(), d.p);
    if let Some(pd) = &d.pending {
        out.take(Spot::Gear(pd.gear, Some(pd.pos.0))).unwrap();
    }
    out
}

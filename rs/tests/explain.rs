//! `Agent::explain_play`: the explanation is read out of the search that chose
//! the move, so it must never change the move, and what it reports must be a
//! faithful reading of that search.

use rand::SeedableRng;
use tzolkin::game::Game;
use tzolkin::record::parse_analysis_agent;

/// Move to the next player, closing the round when it wraps — what `bin/tui`
/// does between turns.
fn advance(g: &mut Game) {
    g.state.current = g.state.current.next(1);
    if g.state.current == g.state.first_player {
        g.end_round_public();
        g.state.current = g.state.first_player;
    }
}

/// Two agents from one spec search identically (`AgentSpec` seeds from a fixed
/// start), so if one only ever plays and the other only ever explains, any
/// difference in their moves is the explanation changing the search.
#[test]
fn explaining_a_turn_does_not_change_it() {
    let spec = "mcts:256:heuristic";
    let plays = parse_analysis_agent(spec).unwrap();
    let explains = parse_analysis_agent(spec).unwrap();
    let mut game = Game::new(11);

    for turn in 0..8 {
        if game.state.over {
            break;
        }
        let p = game.state.current;
        let state = game.state;
        let mut r1 = rand::rngs::StdRng::seed_from_u64(turn);
        let mut r2 = rand::rngs::StdRng::seed_from_u64(turn);
        let a = plays.play_turn(&state, p, 0.0, &mut r1);
        let (b, why) = explains.explain_play(&state, p, &mut r2);

        match (&a, &b) {
            (Some(a), Some(b)) => assert!(
                a.mv.same_effect(&b.mv),
                "turn {turn}: explaining changed the move\n  played    {:?}\n  explained {:?}",
                a.mv,
                b.mv
            ),
            (None, None) => {}
            _ => panic!("turn {turn}: one agent passed and the other did not"),
        }

        if let Some(b) = &b {
            let why = why.expect("a searching agent explains every searched turn");
            assert!(!why.lines.is_empty(), "turn {turn}: no lines");
            assert!(
                why.lines.iter().any(|l| l.mv.same_effect(&b.mv)),
                "turn {turn}: the played move is not among the lines its own search completed"
            );
            game.play(p, &b.mv);
        }
        advance(&mut game);
    }
}

/// Picking workers up in two orders that reach one position is one node of
/// the tree, so the whole-turn list holds it once, spelled by whichever path
/// the walk met first. The agent, committing a decision at a time, may play
/// the other spelling — and `same_effect` rightly keeps retrieval orders apart,
/// because in general they do not commute. So the played move went unmarked:
/// in `bin/lab` no line said "played", and the account of why it beat the
/// alternatives had no played line to start from. Seen on seed 7, day 2, with
/// genm0004: played `w0 then w3`, listed as `w3 then w0` at 99.7%.
#[test]
fn the_played_move_is_always_one_of_its_own_lines() {
    let agent = parse_analysis_agent("mcts:256:heuristic").unwrap();
    let mut checked = 0;
    for seed in 1..=6 {
        let mut game = Game::new(seed);
        for turn in 0..60 {
            if game.state.over {
                break;
            }
            let p = game.state.current;
            let state = game.state;
            let mut rng = rand::rngs::StdRng::seed_from_u64(seed * 1000 + turn);
            let (out, why) = agent.explain_play(&state, p, &mut rng);
            if let (Some(o), Some(why)) = (&out, &why) {
                assert!(
                    why.lines.iter().any(|l| l.mv.same_effect(&o.mv)),
                    "seed {seed} turn {turn}: played {} is not among its lines: {:?}",
                    o.mv,
                    why.lines.iter().take(4).map(|l| l.mv.to_string()).collect::<Vec<_>>()
                );
                checked += 1;
            }
            if let Some(o) = out {
                game.play(p, &o.mv);
            }
            advance(&mut game);
        }
    }
    assert!(checked >= 100, "only {checked} searched turns");
}

#[test]
fn shares_are_a_distribution_over_whole_turns() {
    let agent = parse_analysis_agent("mcts:256:heuristic").unwrap();
    let game = Game::new(3);
    let p = game.state.current;
    let mut rng = rand::rngs::StdRng::seed_from_u64(0);
    let (_, why) = agent.explain_play(&game.state, p, &mut rng);
    let why = why.unwrap();

    let total: f32 = why.lines.iter().map(|l| l.share).sum();
    // Lines past `EXPLAIN_LINES` are not read, so the sum can fall short of
    // 100, never exceed it.
    assert!(total <= 100.0 + 1e-3, "shares sum to {total}");
    assert!(why.lines.iter().all(|l| l.share > 0.0 && l.visits > 0));
    assert!(
        why.lines.windows(2).all(|w| w[0].share >= w[1].share),
        "lines are not best-first"
    );
    // Merged restatements: no two lines may be the same turn.
    for (i, a) in why.lines.iter().enumerate() {
        for b in &why.lines[i + 1..] {
            assert!(!a.mv.same_effect(&b.mv), "a turn appears twice: {:?}", a.mv);
        }
    }
}

/// The heuristic's outlook is `eval::heuristic` restated, and it has no notion
/// of places. The leaders carry it; it is evaluated at the position the search
/// actually reached.
#[test]
fn a_heuristic_outlook_is_the_heuristic() {
    let agent = parse_analysis_agent("mcts:256:heuristic").unwrap();
    let game = Game::new(5);
    let p = game.state.current;
    let mut rng = rand::rngs::StdRng::seed_from_u64(0);
    let (_, why) = agent.explain_play(&game.state, p, &mut rng);
    let top = &why.unwrap().lines[0];

    let at = top.leads_to.expect("the top line carries its position");
    let o = top.outlook.expect("the heuristic has an outlook");
    assert!(o.place.is_none(), "the heuristic invented place probabilities");
    let want = tzolkin::eval::heuristic(&at, p);
    assert!((o.score[p.idx()] - want).abs() < 1e-3, "{} vs {want}", o.score[p.idx()]);
}

/// An agent with no search to read plays as it always did and says nothing.
#[test]
fn an_agent_without_a_search_explains_nothing() {
    let agent = parse_analysis_agent("heuristic:8").unwrap();
    let game = Game::new(1);
    let p = game.state.current;
    let mut rng = rand::rngs::StdRng::seed_from_u64(0);
    let (played, why) = agent.explain_play(&game.state, p, &mut rng);
    assert!(played.is_some());
    assert!(why.is_none());
}

/// The `--explain` screen at every size from a cramped terminal to a huge one,
/// before and after the followed seat's first turn. The panel does its own
/// column arithmetic, so a width it was not written against must clip, never
/// panic.
#[test]
fn the_explain_view_draws_at_every_size() {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    use std::time::Duration;
    use tzolkin::explain::{ExplainView, Explained};
    use tzolkin::ui::{self, App, MoveSource};

    let agent = parse_analysis_agent("mcts:512:heuristic:deeper").unwrap();
    let name = agent.name();
    let mut game = Game::new(4);
    let p = game.state.current;
    let before = game.state;
    let mut rng = rand::rngs::StdRng::seed_from_u64(0);
    let (out, why) = agent.explain_play(&before, p, &mut rng);
    let o = out.expect("a legal move");
    let decisions = ui::decisions_from(&o.nodes);
    game.play(p, &o.mv);
    advance(&mut game);

    let waiting = ExplainView::new(p, name.clone());
    let mut shown = ExplainView::new(p, name.clone());
    shown.turns = 1;
    shown.last = Some(Explained {
        who: p,
        day: before.day,
        before,
        played: Some(o.mv.clone()),
        took: Duration::from_millis(40),
        why,
        decisions,
    });
    let app = App {
        game,
        seats: ui::Seats::named([name.as_str(); 4]),
        thinking: None,
        last_decisions: Vec::new(),
        last_played: None,
        ranking: Default::default(),
        selected: 0,
        source: MoveSource::Agent,
        focus: None,
        autoplay: true,
        status: String::new(),
    };

    let screen = |view: &ExplainView, w: u16, h: u16| -> String {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ui::draw_panes(f, &app, Some(view), Some(view)))
            .unwrap();
        let buf = term.backend().buffer();
        (0..h)
            .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>() + "\n")
            .collect()
    };
    // From 40 columns: below ~34 the Board panel's own `clamp(16, w)` panics,
    // with or without --explain (ui::board). 80x24 is the size the layout is
    // written against.
    for (w, h) in [(40, 12), (60, 20), (80, 24), (100, 30), (132, 44), (200, 60), (320, 90)] {
        screen(&waiting, w, h);
        screen(&shown, w, h);
    }

    let big = screen(&shown, 200, 56);
    for want in ["Explain", "WEIGHED", "▶", "WHY THIS", "search", "expects next", "did"] {
        assert!(big.contains(want), "the 200x56 screen lacks {want:?}:\n{big}");
    }
    assert!(screen(&waiting, 200, 56).contains("Each of its turns is explained"));
}

/// The tree is a graph — two orderings of one turn transpose to one node — so
/// a walk that reads a node once per path counts its commit edge once per
/// ordering. It did: 535 turn completions out of 512 simulations, with every
/// multi-worker turn's share inflated against the single-worker ones. Every
/// simulation completes the searched turn at most once, so neither the total
/// nor any first step's part of it may exceed the visits that produced it.
#[test]
fn a_turn_reached_by_two_orderings_is_counted_once() {
    use tzolkin::mcts::{Mcts, MctsConfig};
    use tzolkin::phase::{HeuristicEvaluator, Phase};

    let cfg = MctsConfig {
        c_puct_init: 0.02,
        prior_min_edges: 2,
        ..MctsConfig::default()
    };
    let agent = parse_analysis_agent("mcts:256:heuristic").unwrap();
    let mut game = Game::new(7);
    let mut searched = 0;
    for turn in 0..32 {
        if game.state.over {
            break;
        }
        let p = game.state.current;
        let mut m = Mcts::new(HeuristicEvaluator, cfg);
        let r = m.search_at(&game.state, Phase::Beg, p, 0, 512);
        if let Some(t) = m.turn_lines(p.idx(), usize::MAX, 0) {
            searched += 1;
            let sims: u32 = r.visits.iter().map(|(_, n)| n).sum();
            assert!(t.committed <= sims, "turn {turn}: {} completions of {sims} sims", t.committed);
            for (step, n) in &r.visits {
                let via: u32 = t.lines.iter().filter(|l| &l.steps[0] == step).map(|l| l.visits).sum();
                assert!(via <= *n, "turn {turn}: {via} completions through {step:?}, which had {n} visits");
            }
        }
        let mut rng = rand::rngs::StdRng::seed_from_u64(turn);
        if let Some(o) = agent.play_turn(&game.state, p, 0.0, &mut rng) {
            game.play(p, &o.mv);
        }
        advance(&mut game);
    }
    assert!(searched >= 5, "only {searched} unforced turns to check");
}

/// The continuation is cut into turns at commit edges, so every entry must be a
/// whole, legal turn *from the position it starts in* — the engine's own
/// `check_move` says so. Cutting on a change of seat instead welds a seat's
/// last turn of a round to its first of the next whenever it took the
/// first-player space, and that weld is not a legal move.
#[test]
fn every_expected_reply_is_a_legal_turn_from_where_it_starts() {
    use tzolkin::mcts::{Mcts, MctsConfig};
    use tzolkin::phase::{HeuristicEvaluator, Phase};
    use tzolkin::{moves, tree};

    // `deeper`, so the descents get past the searched turn at this budget.
    let cfg = MctsConfig {
        c_puct_init: 0.02,
        prior_min_edges: 2,
        ..MctsConfig::default()
    };
    let agent = parse_analysis_agent("mcts:256:heuristic").unwrap();
    let mut game = Game::new(9);
    let (mut checked, mut thin) = (0, 0);

    for turn in 0..12 {
        if game.state.over {
            break;
        }
        let p = game.state.current;
        let mut m = Mcts::new(HeuristicEvaluator, cfg);
        let r = m.search_at(&game.state, Phase::Beg, p, 0, 1024);
        if r.sims > 0 {
            let t = m.turn_lines(p.idx(), 8, 8).expect("a search just ran");
            for line in &t.lines {
                for c in &line.cont {
                    assert!(c.visits >= 3, "a continuation reported a stray descent");
                    assert!((0.0..=1.0).contains(&c.share));
                    let mut mv = tree::move_from_path(&c.steps).unwrap_or_else(|| {
                        panic!("turn {turn}: a committed turn does not reassemble: {:?}", c.steps)
                    });
                    tree::retag_workers(&c.start, c.turn, &mut mv);
                    moves::check_move(&c.start, c.turn, &mv).unwrap_or_else(|e| {
                        panic!("turn {turn}: expected reply {mv:?} by {:?} is illegal: {e}", c.turn)
                    });
                    checked += 1;
                }
                thin += usize::from(line.cont.is_empty());
            }
        }
        let mut rng = rand::rngs::StdRng::seed_from_u64(turn);
        if let Some(o) = agent.play_turn(&game.state, p, 0.0, &mut rng) {
            game.play(p, &o.mv);
        }
        advance(&mut game);
    }
    // ~70 at the time of writing; a floor well under that, so the test checks
    // real continuations without pinning the tree's exact shape.
    assert!(
        checked >= 10,
        "only {checked} expected replies to check ({thin} lines had no continuation)"
    );
}

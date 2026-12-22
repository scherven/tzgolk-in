//! W1's acceptance: the same position in both engines gives the same view.
//! One line of `positions.json` per case; add to it freely. How the two are brought
//! together is told at the top of `support.rs`.
#![recursion_limit = "1024"]

use mtg_aky::differences::agreed;
use mtg_aky::support::{diff, positions, Position};
use mtg_aky::view::View;

/// What differs, but for the deliberate differences the position names.
fn compare(p: &Position) -> Result<Vec<String>, String> {
    let (state, start) = p.to_phase()?;
    let layer = p.to_aky(Some(&start))?;
    let seat = mtg_aky::eng::seat(&layer.engine).ok_or("the game is over")?;
    let ours = mtg_aky::from_aky::view(&layer, &p.deck(seat));
    let theirs = mtg_aky::from_phase::position(&state, engine::types::player::PlayerId(seat), &p.names(seat))?;
    let faults = |v: &View, whose: &str| v.faults().into_iter().map(|f| format!("{whose}: {f}")).collect::<Vec<_>>();
    let mut wrong = [faults(&theirs, "phase's view"), faults(&ours, "our view")].concat();
    if Some(theirs.ask.waiting) != p.asks {
        wrong.push(format!("phase asks {:?}, not {:?}", theirs.ask.waiting, p.asks));
    }
    let (wanted, used) = agreed(&theirs, &ours);
    if used != p.differs {
        wrong.push(format!("differences used: {used:?}, named: {:?}", p.differs));
    }
    wrong.extend(diff(&wanted, &ours));
    Ok(wrong)
}

#[test]
#[ignore = "W1: needs the reader, both set-ups, MTG_FORMAT and the card data"]
fn both_engines_give_the_same_view() {
    let mut wrong = Vec::new();
    let list: Vec<Position> = positions().into_iter().filter(|p| p.only_here.is_none()).collect();
    for p in &list {
        match compare(p) {
            Ok(d) if d.is_empty() => {}
            Ok(d) => wrong.push(format!("{} (phase | here):\n  {}", p.name, d.join("\n  "))),
            Err(e) => wrong.push(format!("{}: {e}", p.name)),
        }
    }
    assert!(wrong.is_empty(), "{} of {} positions differ\n{}", wrong.len(), list.len(), wrong.join("\n"));
}

/// Nothing hidden is in a view: one read from a world with other hidden cards is
/// the same but for `opp_hand`. And the hidden cards do change, else this shows
/// nothing.
#[test]
#[ignore = "W1: needs the reader and `Engine::deal`"]
fn a_view_holds_nothing_hidden() {
    let mut changed = 0;
    for p in positions() {
        let layer = p.to_aky(None).unwrap_or_else(|e| panic!("{}: {e}", p.name));
        let seat = mtg_aky::eng::seat(&layer.engine).expect("a question");
        let deck = p.deck(seat);
        let seen = mtg_aky::from_aky::view(&layer, &deck);
        for seed in 0..5 {
            let world = layer.deal(seat, seed).unwrap_or_else(|e| panic!("{}: {e}", p.name));
            let mut again = mtg_aky::from_aky::view(&world, &deck);
            changed += u32::from(again.opp_hand != seen.opp_hand);
            again.opp_hand.clone_from(&seen.opp_hand);
            assert!(again == seen, "{} seed {seed}: {:?}", p.name, diff(&seen, &again));
        }
    }
    assert!(changed > 0, "no world had another hand: nothing was dealt");
}

/// Every position is reached on phase, by its moves there, at the question it names.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn phase_asks_what_the_positions_say() {
    let mut wrong = Vec::new();
    for p in positions().iter().filter(|p| p.only_here.is_none()) {
        let asked = p.to_phase().and_then(|(state, _)| {
            let players = [0, 1].map(engine::types::player::PlayerId).into_iter().collect();
            let (_, seat) = phase_ai::auto_play::eligible_ai_decision(&state, &players).ok_or("nobody is asked")?;
            let v = mtg_aky::from_phase::position(&state, seat, &p.names(seat.0))?;
            Ok((Some(v.ask.waiting), v.faults()))
        });
        match asked {
            Ok((w, faults)) if w == p.asks && faults.is_empty() => {}
            Ok((w, faults)) => wrong.push(format!("{}: phase asks {w:?}, not {:?} {faults:?}", p.name, p.asks)),
            Err(e) => wrong.push(format!("{}: {e}", p.name)),
        }
    }
    assert!(wrong.is_empty(), "{} positions:\n{}", wrong.len(), wrong.join("\n"));
}

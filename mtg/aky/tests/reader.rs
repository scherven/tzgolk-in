//! W1's acceptance: the same position in both engines gives the same view.
//! One line of `positions.json` per case; add to it freely.
#![recursion_limit = "1024"]

use mtg_aky::support::{deck_of, diff, positions};

#[test]
#[ignore = "W1: needs the reader, both set-ups, MTG_FORMAT and the card data"]
fn both_engines_give_the_same_view() {
    let mut wrong = Vec::new();
    let list = positions();
    for p in &list {
        let result = (|| -> Result<Vec<String>, String> {
            let state = p.to_phase()?;
            let layer = p.to_aky()?;
            let seat = mtg_aky::eng::seat(&layer.engine).ok_or("the game is over")?;
            let side = &p.sides[seat as usize];
            let ours = mtg_aky::from_aky::view(&layer, &layer.options(), &deck_of(side));
            let theirs = mtg_aky::from_phase::position(&state, engine::types::player::PlayerId(seat), &mtg_room::puzzle::deck(side))?;
            Ok(diff(&theirs, &ours))
        })();
        match result {
            Ok(d) if d.is_empty() => {}
            Ok(d) => wrong.push(format!("{} (phase | here):\n  {}", p.name, d.join("\n  "))),
            Err(e) => wrong.push(format!("{}: {e}", p.name)),
        }
    }
    assert!(wrong.is_empty(), "{} of {} positions differ\n{}", wrong.len(), list.len(), wrong.join("\n"));
}

/// Nothing hidden is in a view: dealing the hidden cards anew leaves it as it is.
#[test]
#[ignore = "W1: needs the reader and the patches"]
fn a_view_holds_nothing_hidden() {
    for p in positions() {
        let layer = p.to_aky().unwrap_or_else(|e| panic!("{}: {e}", p.name));
        let seat = mtg_aky::eng::seat(&layer.engine).expect("a question");
        let deck = deck_of(&p.sides[seat as usize]);
        let seen = mtg_aky::from_aky::view(&layer, &layer.options(), &deck);
        for seed in 0..5 {
            let world = layer.deal(seat, seed).unwrap_or_else(|e| panic!("{}: {e}", p.name));
            let mut again = mtg_aky::from_aky::view(&world, &world.options(), &deck);
            // The one field for the critic alone.
            again.opp_hand.clone_from(&seen.opp_hand);
            assert_eq!(diff(&seen, &again), Vec::<String>::new(), "{} seed {seed}", p.name);
        }
    }
}

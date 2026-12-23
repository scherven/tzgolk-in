//! W1's acceptance: the same position in both engines gives the same view.
//! One line of `positions.json` per case; add to it freely. How the two are brought
//! together is told at the top of `support.rs`.
#![recursion_limit = "1024"]

use mtg_aky::differences::{agreed, Difference};
use mtg_aky::layer::{Layer, Numbers};
use mtg_aky::support::{diff, pair, placed, placed_there, positions, Position};
use mtg_aky::view::View;
use mtg_aky::waiting::Waiting;
use mtg_aky::{eng, from_aky, from_phase};

mod walk;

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
#[ignore = "needs MTG_FORMAT and the card data"]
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
#[ignore = "needs MTG_FORMAT and the card data"]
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

/// Under Omniscience both ask how a card is cast that could be paid for too, and name the
/// ways in the same order: for free, then for its cost (an old net answers by the number).
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn for_free_comes_first_on_phase_too() {
    use engine::types::actions::GameAction;
    let line = positions().into_iter().find(|p| p.name == "for free under Omniscience").expect("the position");
    let p = Position { moves: vec![mtg_aky::support::Do::Cast("Shock".into())], ..line };
    let (state, _) = p.to_phase().expect("phase");
    let me = engine::types::player::PlayerId(0);
    let d = from_phase::asked(&state, me, &p.names(0)).expect("a question");
    assert_eq!(from_phase::view(&d).expect("a view").ask.waiting, Waiting::CastingVariantChoice);
    let engine::types::game_state::WaitingFor::CastingVariantChoice { options, .. } = &state.waiting_for else { panic!("{:?}", state.waiting_for) };
    let free: Vec<bool> = d
        .candidates
        .iter()
        .filter_map(|c| if let GameAction::ChooseCastingVariant { index } = c.action { Some(options[index].mana_cost.mana_value() == 0) } else { None })
        .collect();
    assert_eq!(free, [true, false]);
    let layer = p.to_aky(None).expect("ours");
    assert_eq!(layer.waiting(), Waiting::CastingVariantChoice);
    let free: Vec<bool> = (0..2)
        .map(|k| {
            let mut l = layer.clone();
            l.take(&layer.options()[k].mv).expect("a way");
            l.settle(1000);
            l.take(&l.options()[0].mv.clone()).expect("a target");
            let s = l.engine.state();
            !s.battlefield.iter().any(|o| s.name_of(*o) == "Mountain" && s.objects[*o].tapped)
        })
        .collect();
    assert_eq!(free, [true, false]);
}

/// SHOW=name prints both views of the positions with that in their name.
/// `both_engines_give_the_same_view` for the reader alone, without the layer: the
/// name of the question, its options, mulligans and `before` are taken from phase, all
/// else is read here.
fn compare_reader(p: &Position) -> Result<Vec<String>, String> {
    let (state, start) = p.to_phase()?;
    let mut engine = p.engine(&mtg_aky::cards::cards().pool)?;
    let numbers = pair(&placed(&engine), &placed_there(&start))?;
    walk::go(p, &mut engine)?;
    let mut layer = Layer::new(engine);
    layer.number(Numbers::new(numbers)?);
    let seat = eng::seat(&layer.engine).ok_or("the game is over")?;
    let theirs = from_phase::position(&state, engine::types::player::PlayerId(seat), &p.names(seat))?;
    layer.memory.mulligans[usize::from(seat)] = theirs.ask.mulligans;
    layer.memory.before = theirs.ask.before;
    let options = agreed(&theirs, &theirs).0.options;
    let deck = p.deck(seat);
    let bare = from_aky::read(&layer, theirs.ask.waiting, Vec::new(), &deck);
    let options = walk::named_here(&options, &theirs, &bare, &state, &layer)?;
    let ours = from_aky::read(&layer, theirs.ask.waiting, options, &deck);
    if std::env::var("SHOW").is_ok_and(|n| p.name.contains(&n)) {
        println!("{}\nphase {}\nhere  {}", p.name, serde_json::to_string(&theirs).expect("JSON"), serde_json::to_string(&ours).expect("JSON"));
    }
    // Only the layer knows which creature types to offer: those of phase, all.
    let (wanted, used) = agreed(&theirs, &ours);
    let mut wrong: Vec<String> = ours.faults().into_iter().map(|f| format!("our view: {f}")).collect();
    let named: Vec<_> = p.differs.iter().copied().filter(|d| !matches!(d, Difference::CreatureTypes | Difference::CardByCard)).collect();
    if used != named {
        wrong.push(format!("differences used: {used:?}, named: {named:?}"));
    }
    wrong.extend(diff(&wanted, &ours));
    Ok(wrong)
}

#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn the_reader_alone_sees_what_phase_shows() {
    // The first Elf tapped is part of the engine's option to activate: without the layer,
    // which asks for it, the engine stands a question further on, with Lathril tapped.
    let layers = "ten Elves of twelve to tap";
    let list: Vec<Position> = positions().into_iter().filter(|p| p.only_here.is_none() && p.name != layers).collect();
    let mut wrong = Vec::new();
    for p in &list {
        match compare_reader(p) {
            Ok(d) if d.is_empty() => {}
            Ok(d) => wrong.push(format!("{} (phase | here):\n  {}", p.name, d.join("\n  "))),
            Err(e) => wrong.push(format!("{}: {e}", p.name)),
        }
    }
    println!("{} of {} positions equal", list.len() - wrong.len(), list.len());
    assert!(wrong.is_empty(), "{} of {} positions differ\n{}", wrong.len(), list.len(), wrong.join("\n"));
}

/// `a_view_holds_nothing_hidden` without the layer: the engine deals other hidden cards at
/// the question of each position, and the reader sees nothing of it.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn the_reader_alone_sees_nothing_hidden() {
    let (mut changed, mut dealt) = (0, 0);
    for p in positions() {
        let fail = |e: String| -> ! { panic!("{}: {e}", p.name) };
        let mut engine = p.engine(&mtg_aky::cards::cards().pool).unwrap_or_else(|e| fail(e));
        walk::go(&p, &mut engine).unwrap_or_else(|e| fail(e));
        let seat = eng::seat(&engine).expect("a question");
        let deck = p.deck(seat);
        // The question's name is the layer's: what the rest shows doesn't hang on it.
        let see = |engine| from_aky::read(&Layer::new(engine), Waiting::Priority, Vec::new(), &deck);
        let seen = see(engine.clone());
        for seed in 0..5 {
            let world = engine.deal(antikythera_core::ids::PlayerId(seat), seed).unwrap_or_else(|e| fail(format!("{e:?}")));
            let mut again = see(world);
            dealt += 1;
            changed += u32::from(again.opp_hand != seen.opp_hand);
            again.opp_hand.clone_from(&seen.opp_hand);
            assert!(again == seen, "{} seed {seed}: {:?}", p.name, diff(&seen, &again));
        }
    }
    println!("{dealt} worlds, another hand in {changed}");
    assert!(changed > 0, "no world had another hand: nothing was dealt");
}

/// Flashback that an effect gave (Sphinx of Forgotten Lore) counts while the card lies in the
/// graveyard, and while it is being cast from there, as flashback printed on it does; phase's
/// view says so only of what is printed, which is why this is no position.
#[test]
#[ignore = "needs the card data"]
fn flashback_given_counts_until_the_card_is_cast() {
    use mtg_aky::support::Do;
    use mtg_aky::view::Zone;
    let side = |v: serde_json::Value| serde_json::from_value(v).expect("a side");
    let me = side(serde_json::json!({"battlefield": ["Mountain", "Mountain", "Sphinx of Forgotten Lore"], "hand": [], "graveyard": ["Shock", "Giant Growth"]}));
    let opp = side(serde_json::json!({"battlefield": ["Forest", "Runeclaw Bear"], "hand": []}));
    let word = |s: &str| s.to_string();
    let mut p = Position::new(me, opp, vec![Do::PassTo(word("DeclareAttackers")), Do::Attack(vec![word("Sphinx of Forgotten Lore")]), Do::Target(word("Shock")), Do::Resolve]);
    let mut seen = |more: Option<Do>| {
        p.moves.extend(more);
        let mut engine = p.engine(&mtg_aky::cards::cards().pool).expect("a position");
        walk::go(&p, &mut engine).expect("its moves");
        let v = from_aky::read(&Layer::new(engine), Waiting::Priority, Vec::new(), &p.deck(0));
        let of = |n: &str| v.objs.iter().find(|o| o.name.text == n).map(|o| (o.zone, o.usable_there)).expect("in the view");
        (of("Shock"), of("Giant Growth"))
    };
    let not = (Zone::Graveyard, false);
    assert_eq!(seen(None), ((Zone::Graveyard, true), not), "given");
    assert_eq!(seen(Some(Do::Cast(word("Shock")))), ((Zone::Graveyard, true), not), "its target asked for");
    assert_eq!(seen(Some(Do::Target(word("Runeclaw Bear")))).0, (Zone::Exile, false), "cast, and exiled");
}

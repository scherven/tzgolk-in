//! W6's acceptance for `floor/doom.rs`: positions with the options that are a sure
//! loss. Each is judged by phase's `mtg_ai::doom` too, so that what is wanted here is
//! what phase says, but where the case names a difference.
#![recursion_limit = "1024"]

use engine::types::player::PlayerId;
use mtg_ai::doom as phases;
use mtg_aky::floor::{doom, Trouble};
use mtg_aky::support::Position;
use mtg_aky::{from_aky, from_phase, steps, words};

struct Case {
    about: &'static str,
    /// Seat 1 is active and attacks or casts; seat 0 answers.
    position: serde_json::Value,
    /// Beginnings of the options that lose; in a step "stay" or "block".
    dead: &'static [&'static str],
    /// Why phase says otherwise (it then calls nothing dead).
    not_on_phase: Option<&'static str>,
}

fn cases() -> Vec<Case> {
    use serde_json::json;
    let attack = |life: i32, hand: &[&str], mine: &[&str], theirs: &[&str], block: bool| {
        let mut moves = vec![json!({"pass_to": "DeclareAttackers"}), json!({"attack": theirs})];
        if block {
            moves.push(json!({"pass_to": "DeclareBlockers"}));
        }
        json!({"name": "x", "theirs": true, "sides": [{"life": life, "hand": hand, "battlefield": mine}, {"battlefield": theirs}], "moves": moves})
    };
    let shock = |life: i32, hand: &[&str]| {
        json!({"name": "x", "theirs": true, "sides": [{"life": life, "hand": hand, "battlefield": ["Island", "Island", "Mountain"]}, {"hand": ["Shock"], "battlefield": ["Mountain"]}],
            "moves": [{"cast": "Shock"}, {"target": "me"}]})
    };
    let mut second_hit = attack(2, &["Shock"], &["Mountain"], &["Swiftblade Vindicator"], true);
    second_hit["moves"].as_array_mut().expect("moves").push(json!({"pass_to": "CombatDamage"}));
    let forests = ["Forest"; 4];
    let case = |about, position, dead| Case { about, position, dead, not_on_phase: None };
    vec![
        case("only the flash blocker saves me", attack(3, &["Yeva, Nature's Herald"], &forests, &["Centaur Courser"], false), &["PassPriority"]),
        case("one more life and nothing is lost", attack(4, &["Yeva, Nature's Herald"], &forests, &["Centaur Courser"], false), &[]),
        case("nothing saves me: then none is called dead", attack(3, &["Yeva, Nature's Herald"], &forests, &["Centaur Courser", "Craw Wurm"], false), &[]),
        case("the only blocker has to block", attack(3, &[], &["Forest", "Llanowar Elves"], &["Centaur Courser"], true), &["stay"]),
        case("a block isn't needed", attack(4, &[], &["Forest", "Llanowar Elves"], &["Centaur Courser"], true), &[]),
        case("trample goes through the blocker: lost either way", attack(1, &[], &["Forest", "Llanowar Elves"], &["Aggressive Mammoth"], true), &[]),
        case("a counterspell or death", shock(2, &["Negate"]), &["PassPriority"]),
        case("another spell doesn't help", shock(2, &["Negate", "Shock"]), &["PassPriority"]),
        case("the burn doesn't kill", shock(3, &["Negate"]), &[]),
        case("removal can wait for the blocks", attack(3, &["Shock"], &["Mountain"], &["Runeclaw Bear", "Llanowar Elves"], false), &[]),
        case("after the blocks it can't", attack(3, &["Shock"], &["Mountain"], &["Runeclaw Bear", "Llanowar Elves"], true), &["PassPriority"]),
        case("removal that isn't enough", attack(3, &["Shock"], &["Mountain"], &["Centaur Courser"], true), &[]),
        case("double strike: there is time between the two hits", attack(2, &["Shock"], &["Mountain"], &["Swiftblade Vindicator"], true), &[]),
        case("double strike: the second hit is still to come", second_hit, &["PassPriority"]),
    ]
}

fn position(c: &Case) -> Position {
    serde_json::from_value(c.position.clone()).unwrap_or_else(|e| panic!("{}: {e}", c.about))
}

/// Whether exactly the options wanted are dead; else what is.
fn check(about: &str, dead: &[bool], options: &[String], wanted: &[&str]) -> Option<String> {
    let want: Vec<bool> = options.iter().map(|o| wanted.iter().any(|w| o.starts_with(w))).collect();
    let missing: Vec<_> = wanted.iter().filter(|w| !options.iter().any(|o| o.starts_with(**w))).collect();
    (dead != want || !missing.is_empty()).then(|| format!("{about}: {:?}, wanted {wanted:?}", options.iter().zip(dead).collect::<Vec<_>>()))
}

fn step_words(d: &mtg_ai::combat::Declaration) -> Vec<String> {
    d.options().iter().map(|o| if *o == mtg_ai::combat::To::Stay { "stay".into() } else { "block".into() }).collect()
}

/// Needs MTG_FORMAT=set:FDN and the card data.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn phase_calls_the_same_options_a_sure_loss() {
    let me = PlayerId(0);
    let mut wrong = Vec::new();
    for c in cases() {
        let p = position(&c);
        let (state, _) = p.to_phase().unwrap_or_else(|e| panic!("{}: {e}", c.about));
        let d = from_phase::asked(&state, me, &p.names(0)).unwrap_or_else(|e| panic!("{}: {e}", c.about));
        let view = from_phase::view(&d).expect("a view");
        let actions: Vec<_> = d.candidates.iter().map(|c| &c.action).collect();
        let options = d.step.as_ref().map_or(phases::Options::Actions(&actions), phases::Options::Step);
        let dead = phases::doomed(&mtg_room::obs::sample_world(&state, me), me, options);
        let names = d.step.as_ref().map_or_else(|| view.options.iter().map(|o| words::describe(&view, o)).collect(), step_words);
        let wanted = if c.not_on_phase.is_some() { &[] } else { c.dead };
        wrong.extend(check(c.about, &dead, &names, wanted));
        // Where something dies the view must have shown the danger, or nobody would look.
        if dead.contains(&true) && !doom::threatened(&view) {
            wrong.push(format!("{}: no danger in the view", c.about));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The same here, without trouble. Needs what the other needs, and the layer.
#[test]
#[ignore = "W3: needs the layer"]
fn sure_losses_are_seen() {
    let mut wrong = Vec::new();
    for c in cases() {
        let p = position(&c);
        let layer = p.to_aky(None).unwrap_or_else(|e| panic!("{}: {e}", c.about));
        let view = from_aky::view(&layer, &p.deck(0));
        let step = steps::start(&view);
        let world = layer.deal(0, 1).unwrap_or_else(|e| panic!("{}: {e}", c.about));
        let mut trouble = Trouble::default();
        let mut more = |k: u64, t: &mut Trouble| layer.deal(0, 100 + k).map_err(|e| t.add(e.to_string())).ok();
        let dead = doom::doomed(&world, &mut more, &view, step.as_ref(), &mut trouble);
        let names = step.as_ref().map_or_else(|| view.options.iter().map(|o| words::describe(&view, o)).collect(), step_words);
        wrong.extend(check(c.about, &dead, &names, c.dead));
        if trouble != Trouble::default() {
            wrong.push(format!("{}: {trouble:?}", c.about));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

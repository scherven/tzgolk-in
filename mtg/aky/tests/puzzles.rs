//! W6's acceptance: what the floor solves on phase it solves here, puzzle by puzzle,
//! in every one of three runs. The same through the program:
//! `aky-play puzzles --file mtg/puzzles/floor.json --agents floor --out-dir DIR`.
#![recursion_limit = "1024"]

use std::collections::BTreeMap;

use mtg_aky::view::{Id, Obj, View};
use mtg_aky::waiting::Waiting;
use mtg_aky::{eng, from_aky, from_phase};

/// Puzzles that can't be solved here, and why. One that is solved after all, or
/// that phase doesn't solve either, has to leave the list.
const NOT_HERE: [(&str, &str); 0] = [];

/// Puzzles that may stop at a question later than their last turn, with goals that what
/// happens until then can't change.
const STOPS_LATE: [&str; 0] = [];

type Results = BTreeMap<String, u64>;

fn on_phase() -> BTreeMap<String, Results> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_str(include_str!("puzzles-phase.json")).expect("JSON");
    all.into_iter().filter(|(k, _)| k != "about").map(|(k, v)| (k, serde_json::from_value(v).expect("runs passed by puzzle"))).collect()
}

/// Every puzzle starts from the same board as on phase: both views without the numbers
/// of the cards and the order of the options. So no rule of the set-up differs: nobody
/// is summoning sick, the tapped lands are, life, turn, whose turn.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn puzzles_start_from_phases_board() {
    let pool = &mtg_ai::ctx::ctx().cards;
    let mut wrong = Vec::new();
    let mut n = 0;
    for file in on_phase().keys() {
        for p in mtg_room::puzzle::load_puzzles(&format!("{}/../puzzles/{file}.json", env!("CARGO_MANIFEST_DIR"))).expect("puzzles") {
            if !mtg_aky::puzzle::missing(&p, &mtg_aky::cards::cards().pool).is_empty() {
                continue;
            }
            n += 1;
            let (state, decks) = mtg_room::puzzle::build(pool, &p, 1).expect("phase's board");
            let layer = mtg_aky::puzzle::build(&p, 1).expect("our board");
            let me = eng::seat(&layer.engine).expect("a question");
            let deck = &decks[usize::from(me)];
            let ours = from_aky::read(&layer, Waiting::Priority, Vec::new(), &from_aky::deck(deck));
            let theirs = match from_phase::position(&state, engine::types::player::PlayerId(me), deck) {
                Ok(v) => v,
                Err(e) => {
                    wrong.push(format!("{}: {e}", p.name));
                    continue;
                }
            };
            let board = |v: &View| {
                // Ranger Class has its attack trigger from level 2 on; phase counts it from the
                // start. Only creatures are asked for it.
                let trigger = |o: &Obj| o.fight_trigger && o.is_creature();
                let mut objs: Vec<String> = v.objs.iter().map(|o| format!("{:?}", Obj { id: Id(0), fight_trigger: trigger(o), ..o.clone() })).collect();
                objs.sort();
                (objs, format!("{:?}", (v.me, v.turn, v.active, v.step, v.players, v.ask.waiting, v.stack.len(), v.combat.is_some())))
            };
            let (a, b) = (board(&theirs), board(&ours));
            if a.1 != b.1 {
                wrong.push(format!("{}: {} on phase, {} here", p.name, a.1, b.1));
            }
            wrong.extend(a.0.iter().filter(|x| !b.0.contains(x)).map(|x| format!("{} on phase: {x}", p.name)));
            wrong.extend(b.0.iter().filter(|x| !a.0.contains(x)).map(|x| format!("{} here: {x}", p.name)));
            if a.0.len() != b.0.len() {
                wrong.push(format!("{}: {} cards on phase, {} here", p.name, a.0.len(), b.0.len()));
            }
        }
    }
    assert_eq!(n, 100);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Needs MTG_FORMAT=set:FDN and the card data.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn the_floor_solves_what_it_solves_on_phase() {
    let dir = std::env::temp_dir().join(format!("aky-puzzles-{}", std::process::id()));
    let mut wrong = Vec::new();
    for (file, theirs) in on_phase() {
        let path = format!("{}/../puzzles/{file}.json", env!("CARGO_MANIFEST_DIR"));
        let out = dir.join(&file);
        mtg_aky::puzzle::main(&["--file", &path, "--agents", "floor", "--runs", "3", "--out-dir", out.to_str().expect("a path")].map(String::from));
        let summary: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out.join("puzzles-summary.json")).expect("a summary")).expect("JSON");
        let rows = summary["floor"]["puzzles"].as_array().expect("rows");
        // Graded at the first question after the last turn: with a turn in between that nobody
        // is asked in, the board has gone on by then, and a goal about it says nothing sure.
        for line in std::fs::read_to_string(out.join("puzzles-floor.jsonl")).expect("the runs").lines() {
            let run: serde_json::Value = serde_json::from_str(line).expect("JSON");
            let name = run["puzzle"].as_str().expect("a name");
            if run["stopped_late"] == true && !STOPS_LATE.contains(&name) {
                wrong.push(format!("{name}, run {}: it stopped late, give its puzzle a question where it is to end", run["run"]));
            }
        }
        let ours: Results = rows.iter().map(|p| (p["puzzle"].as_str().expect("a name").into(), p["passed"].as_u64().expect("a number"))).collect();
        assert!(ours.keys().eq(theirs.keys()), "{file}: other puzzles");
        for (name, passed) in &ours {
            let excused = NOT_HERE.iter().find(|x| x.0 == name);
            match (theirs[name] == 3, *passed == 3, excused) {
                (true, false, None) => wrong.push(format!("{name}: {passed} of 3, on phase 3")),
                (_, true, Some(_)) => wrong.push(format!("{name} is solved: take it from NOT_HERE")),
                (false, true, None) => println!("{name}: solved here, {} of 3 on phase", theirs[name]),
                _ => {}
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// F13 and F21 want an attack left open, and so they must not be open for another reason
/// than the one they are about: without Pacifism the attack is advised against, and with
/// creatures that deal plain damage it is played by force.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn an_open_attack_is_open_for_its_reason() {
    let path = format!("{}/../puzzles/floor.json", env!("CARGO_MANIFEST_DIR"));
    let all: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(path).expect("the puzzles")).expect("JSON");
    let other = |name: &str, from: &str, to: &str| {
        let mut p = all.iter().find(|p| p["name"] == name).expect("the puzzle").clone();
        let me = p["me"].to_string();
        assert!(me.contains(from), "{name}: {me}");
        p["me"] = serde_json::from_str(&me.replace(from, to)).expect("JSON");
        p["goals"] = serde_json::json!(["open-at:DeclareAttackers"]);
        p
    };
    let dir = std::env::temp_dir().join(format!("aky-open-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let file = dir.join("other.json");
    let list = [other("F13-pacified-cant-swing-back", "\"Pacifism\"", ""), other("F21-infect", "Glistener Elf", "Llanowar Elves")];
    std::fs::write(&file, serde_json::json!(list).to_string()).expect("written");
    let at = |p: &std::path::Path| p.to_str().expect("a path").to_string();
    mtg_aky::puzzle::main(&["--file", &at(&file), "--agents", "floor", "--runs", "3", "--out-dir", &at(&dir)].map(String::from));
    let summary: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("puzzles-summary.json")).expect("a summary")).expect("JSON");
    let passed: Vec<_> = summary["floor"]["puzzles"].as_array().expect("rows").iter().map(|p| p["passed"].as_u64()).collect();
    assert_eq!(passed, [Some(0), Some(0)]);
}

/// The comparison is about these puzzles: every file's, and the exceptions are
/// puzzles phase solves.
#[test]
fn the_list_of_phases_results_is_whole() {
    let all = on_phase();
    for (file, theirs) in &all {
        let path = format!("{}/../puzzles/{file}.json", env!("CARGO_MANIFEST_DIR"));
        let list = std::fs::read_to_string(&path).expect("the puzzles");
        for name in theirs.keys() {
            assert!(list.contains(&format!("\"{name}\"")), "{file} has no {name}");
        }
        assert_eq!(list.matches("\"goal").count(), theirs.len(), "{file}");
    }
    assert_eq!(all.values().map(BTreeMap::len).sum::<usize>(), 100);
    for (name, _) in NOT_HERE {
        assert!(all.values().any(|f| f.get(name) == Some(&3)), "{name}");
    }
}

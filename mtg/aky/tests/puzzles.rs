//! W6's acceptance: what the floor solves on phase it solves here, puzzle by puzzle,
//! in every one of three runs. The same through the program:
//! `aky-play puzzles --file mtg/puzzles/floor.json --agents floor --out-dir DIR`.
#![recursion_limit = "1024"]

use std::collections::BTreeMap;

/// Puzzles that can't be solved here, and why. One that is solved after all, or
/// that phase doesn't solve either, has to leave the list.
const NOT_HERE: [(&str, &str); 3] = [
    ("F15-cancel-no-target", "asks to take back a cast"),
    ("F20-tutor-to-top", "Cruel Tutor isn't in the engine"),
    ("F23-skip-combat", "Empty City Ruse isn't in the engine"),
];

type Results = BTreeMap<String, u64>;

fn on_phase() -> BTreeMap<String, Results> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_str(include_str!("puzzles-phase.json")).expect("JSON");
    all.into_iter().filter(|(k, _)| k != "about").map(|(k, v)| (k, serde_json::from_value(v).expect("runs passed by puzzle"))).collect()
}

/// Needs MTG_FORMAT=set:FDN and the card data.
#[test]
#[ignore = "W6: needs everything"]
fn the_floor_solves_what_it_solves_on_phase() {
    let dir = std::env::temp_dir().join(format!("aky-puzzles-{}", std::process::id()));
    let mut wrong = Vec::new();
    for (file, theirs) in on_phase() {
        let path = format!("{}/../puzzles/{file}.json", env!("CARGO_MANIFEST_DIR"));
        let out = dir.join(&file);
        mtg_aky::puzzle::main(&["--file", &path, "--agents", "floor", "--runs", "3", "--out-dir", out.to_str().expect("a path")].map(String::from));
        let summary: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out.join("puzzles-summary.json")).expect("a summary")).expect("JSON");
        let rows = summary["floor"]["puzzles"].as_array().expect("rows");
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
    assert_eq!(all.values().map(BTreeMap::len).sum::<usize>(), 101);
    for (name, _) in NOT_HERE {
        assert!(all.values().any(|f| f.get(name) == Some(&3)), "{name}");
    }
}

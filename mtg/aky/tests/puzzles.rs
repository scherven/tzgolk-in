//! W6's acceptance: puzzles solved in every one of three runs. The same through
//! the program: `aky-play puzzles --file mtg/puzzles/floor.json --agents floor --out-dir DIR`.
#![recursion_limit = "1024"]

/// Needs MTG_FORMAT=set:FDN and the card data.
#[test]
#[ignore = "W6: needs everything"]
fn the_floor_solves_what_it_solves_on_phase() {
    let dir = std::env::temp_dir().join(format!("aky-puzzles-{}", std::process::id()));
    // Of floor's 31: F15 can't pass here, it asks to take back a cast (README,
    // "Differences"); F20 and F23 need cards the engine lacks (`cards.rs`): 30 once it has them.
    for (file, least) in [("floor", 28), ("flash", 4), ("easy", 20), ("medium", 16), ("hard", 16), ("open", 6)] {
        let path = format!("{}/../puzzles/{file}.json", env!("CARGO_MANIFEST_DIR"));
        let out = dir.join(file);
        mtg_aky::puzzle::main(&["--file", &path, "--agents", "floor", "--out-dir", out.to_str().expect("a path")].map(String::from));
        let summary: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out.join("puzzles-summary.json")).expect("a summary")).expect("JSON");
        let solved = summary["floor"]["solved"].as_u64().expect("a number");
        assert!(solved >= least, "{file}: {solved} solved, {least} wanted: {summary:#}");
    }
}

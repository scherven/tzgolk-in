//! What this program was built from: the commits of the engine and of this
//! repository, and what was edited (`mtg/built_from.rs`; compiled in by the
//! build scripts). `PROGRAM built` prints it, `PROGRAM spec` has it under
//! "sources", and `selfplay/tools/trainctl.py` compares it with the checkouts.

/// The line this crate's build script compiled in; phase's programs answer with it.
pub const LINE: &str = env!("MTG_BUILT_FROM");

pub fn json(line: &str) -> serde_json::Value {
    serde_json::from_str(line).expect("mtg/built_from.rs writes JSON")
}

/// `PROGRAM built`: true if that was the command. Needs no MTG_* variables.
pub fn answered(line: &str) -> bool {
    let asked = std::env::args().nth(1).as_deref() == Some("built");
    if asked {
        println!("{line}");
    }
    asked
}

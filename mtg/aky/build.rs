//! Compiles in what the program is built from: see `mtg/built_from.rs`.
include!("../built_from.rs");

fn main() {
    stamp(
        &[("antikythera", "antikythera-core"), ("phase", "engine")],
        vec![
            "mtg/room/Cargo.toml", "mtg/room/src", "mtg/room/rules-tokens.txt", "mtg/ai/Cargo.toml", "mtg/ai/build.rs", "mtg/ai/src",
            "mtg/aky/Cargo.toml", "mtg/aky/build.rs", "mtg/aky/src",
        ],
    );
}

//! Compiles in what the programs are built from: see `mtg/built_from.rs`. (`src/build.rs` is something else: deck building.)
include!("../built_from.rs");

fn main() {
    stamp(&[("phase", "engine")], vec!["mtg/room/Cargo.toml", "mtg/room/src", "mtg/room/rules-tokens.txt", "mtg/ai/Cargo.toml", "mtg/ai/build.rs", "mtg/ai/src"]);
}

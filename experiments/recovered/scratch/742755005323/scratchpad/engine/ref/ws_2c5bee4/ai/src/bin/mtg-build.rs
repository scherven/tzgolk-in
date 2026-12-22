//! selfplay commands (spec | collect | arena | replay-check | stats) for the build layer.
//! The format and data come from MTG_* environment variables (see `mtg_ai::ctx`).

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let _ = mtg_ai::ctx::ctx();
    selfplay::cli::main::<mtg_ai::build::BuildGame>();
}

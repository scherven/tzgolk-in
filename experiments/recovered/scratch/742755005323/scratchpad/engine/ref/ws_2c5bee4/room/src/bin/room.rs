//! `room`: see `mtg_room::cli`.

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    mtg_room::cli::main();
}

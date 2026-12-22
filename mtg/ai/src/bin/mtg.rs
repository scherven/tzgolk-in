//! `mtg`: the `room` command line plus `net:...` agents.
//! `--format` also sets MTG_FORMAT, so the nets' vocabulary matches the room's.

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--format") {
        if let Some(f) = args.get(i + 1) {
            if std::env::var("MTG_FORMAT").map_or(true, |v| v.is_empty()) {
                std::env::set_var("MTG_FORMAT", f);
            }
        }
    }
    mtg_room::agent::register_agent_factory(mtg_ai::net_agent::factory);
    mtg_room::game::set_auditor(mtg_ai::floor::audit);
    mtg_room::cli::main();
}

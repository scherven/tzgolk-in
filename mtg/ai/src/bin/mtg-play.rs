//! selfplay commands (spec | collect | arena | replay-check | stats) for the play layer.
//! The format and data come from MTG_* environment variables (see `mtg_ai::ctx`).

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    // `stats` replays logged games: a game the wall-clock cap stopped is
    // replayed to its last logged action, so the cap must not fire earlier
    // on a busier machine (it then shows as "unfinished").
    if std::env::args().nth(1).as_deref() == Some("stats") && std::env::var_os("MTG_MAX_GAME_SECS").is_none() {
        std::env::set_var("MTG_MAX_GAME_SECS", "1e9");
    }
    let _ = mtg_ai::ctx::ctx();
    selfplay::cli::main::<mtg_ai::play::PlayGame>();
}

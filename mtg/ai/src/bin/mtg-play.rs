//! selfplay commands (spec | collect | arena | replay-check | stats) for the play layer,
//! plus `extras` (arrays for logged games, see `mtg_ai::extras`).
//! The format and data come from MTG_* environment variables (see `mtg_ai::ctx`).

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    if mtg_ai::built::answered(mtg_ai::built::LINE) {
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("sweep") {
        return mtg_ai::sweep::main(&args[1..]); // any card: needs no format
    }
    // `stats` replays logged games: a game the wall-clock cap stopped is
    // replayed to its last logged action, so the cap must not fire earlier
    // on a busier machine (it then shows as "unfinished").
    if matches!(std::env::args().nth(1).as_deref(), Some("stats" | "extras")) && std::env::var_os("MTG_MAX_GAME_SECS").is_none() {
        std::env::set_var("MTG_MAX_GAME_SECS", "1e9");
    }
    let _ = mtg_ai::ctx::ctx();
    if args.first().map(String::as_str) == Some("extras") {
        return mtg_ai::extras::main(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("choices") {
        return mtg_ai::choices::main(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("overrule") {
        return mtg_ai::overrule::main(&args[1..]);
    }
    selfplay::cli::main::<mtg_ai::play::PlayGame>();
}

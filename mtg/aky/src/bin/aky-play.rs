//! Magic on the Antikythera engine for training: `mtg-play`'s command line
//! (spec | entities | collect | arena | stats | replay-check | bank), so the
//! training scripts work with either program, and:
//!
//! - `puzzles`: see `mtg_aky::puzzle`;
//! - `check`: see `mtg_aky::check`;
//! - `decks IN OUT`: copies a deck file without the decks this engine can't play,
//!   and says which cards were missing;
//! - `built`: the commits and sources this program was built from (needs no
//!   MTG_* variables; `spec` has it under "sources");
//! - `speed DECKS GAMES THREADS SEED`: random games on the bare engine (needs no
//!   MTG_* variables).
//!
//! Format and data come from the same MTG_* variables (`mtg_ai::ctx`).

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    if mtg_ai::built::answered(env!("MTG_BUILT_FROM")) {
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str);
    if command == Some("speed") {
        let number = |i: usize| args.get(i).and_then(|n| n.parse().ok()).unwrap_or_else(|| die("usage: aky-play speed DECKS.jsonl GAMES THREADS SEED"));
        return mtg_aky::speed::run(&args[1], number(2), number(3), number(4));
    }
    // These would change what this program does without a word.
    for (variable, why) in [
        ("MTG_CARDS_DIR", "it makes the engine load other cards than the ones built in"),
        ("MTG_GUESS_DECKS", "this program deals the opponent's hidden cards from their real deck list only"),
    ] {
        if std::env::var_os(variable).is_some_and(|v| !v.is_empty() && v != "0") {
            die(&format!("unset {variable}: {why}"));
        }
    }
    // These would change `mtg-play` and do nothing here.
    for (variable, why) in [
        ("MTG_FLOOR_QUICK", "the floor always looks ahead in full here"),
        ("MTG_FLOOR_RESPONSES", "how far the floor looks ahead is fixed here"),
        ("MTG_CHECK_TARGETS", "only targets that can be chosen are listed here"),
        ("MTG_MAX_GAME_SECS", "the limits are counts here, not seconds"),
        ("MTG_MAX_THINKING_SECS", "the limits are counts here, not seconds"),
    ] {
        if std::env::var_os(variable).is_some_and(|v| !v.is_empty() && v != "0") {
            eprintln!("aky-play: {variable} is ignored: {why}");
        }
    }
    let _ = mtg_ai::ctx::ctx();
    match command {
        Some("puzzles") => mtg_aky::puzzle::main(&args[1..]),
        Some("check") => mtg_aky::check::main(&args[1..]),
        Some("decks") => match &args[1..] {
            [from, to] => println!("{}", mtg_aky::game::copy_decks(from, to).unwrap_or_else(|e| die(&e))),
            _ => die("usage: aky-play decks IN.jsonl OUT.jsonl"),
        },
        _ => selfplay::cli::main::<mtg_aky::game::AkyGame>(),
    }
}

fn die(why: &str) -> ! {
    eprintln!("aky-play: {why}");
    std::process::exit(2)
}

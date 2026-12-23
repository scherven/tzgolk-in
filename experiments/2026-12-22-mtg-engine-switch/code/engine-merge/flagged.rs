//! The cards whose casts are tried out before they are offered; of a list of names, those.
use antikythera_core::card::CardRef;
fn main() {
    let pool = antikythera_dsl::builtin_pool();
    let want: Option<Vec<String>> = std::env::args().nth(1).map(|f| std::fs::read_to_string(f).unwrap().lines().map(|l| l.trim().to_string()).collect());
    let mut n = 0;
    for i in 0..pool.len() {
        let d = pool.get(CardRef(i as u32));
        if d.flags().has_dead_ends() && want.as_ref().is_none_or(|w| w.iter().any(|x| *x == d.name)) { n += 1; println!("{}", d.name); }
    }
    eprintln!("{n} cards");
}

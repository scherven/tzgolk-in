//! Replays recorded games and tells where a cast or activation that was offered had to
//! be taken back (`Unforeseen::undone_casts`), or a hidden card was dealt where it
//! can't be: `undone LOG.bin.zst [SEED]`, SEED: that of one game's note.

use mtg_aky::{eng, game::AkyGame};
use selfplay::Game;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let only: Option<u64> = args.get(1).map(|s| s.parse().expect("a seed"));
    let spec = AkyGame::spec();
    let games = selfplay::records::read_game_log(args[0].as_ref(), spec.aux_names.len()).expect("a log");
    for (i, lg) in games.iter().enumerate().filter(|(_, g)| only.is_none_or(|s| s == g.deal)) {
        let mut g: AkyGame = lg.start();
        let mut before = eng::Unforeseen::default();
        let mut last: Vec<String> = Vec::new();
        for (k, &a) in lg.actions.iter().enumerate() {
            last.push(format!("{k}: seat {:?} {}", g.to_move(), g.action_name(a)));
            g.apply(a);
            let now = g.with_layer(|l| eng::unforeseen(&l.engine).clone());
            if now != before {
                let card = now.last_undone.map(|c| g.with_layer(|l| l.engine.state().pool.get(c).name.clone()));
                println!("game {i} deal {}: {now:?} {card:?}", lg.deal);
                last.iter().rev().take(8).rev().for_each(|l| println!("    {l}"));
                before = now;
            }
        }
    }
}

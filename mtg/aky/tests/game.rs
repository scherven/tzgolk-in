//! W4's acceptance: whole games. The large runs are `aky-play check leaks`,
//! `replay` and `sound`.
#![recursion_limit = "1024"]

use mtg_aky::game::AkyGame;
use rand08::rngs::SmallRng;
use rand08::{Rng, SeedableRng};
use selfplay::game::Game;

/// Everything a net sees at the open decision.
fn seen(g: &AkyGame) -> (Vec<u16>, Vec<u8>, Vec<u32>, Vec<u8>) {
    let spec = AkyGame::spec();
    let (mut legal, mut obs, mut sparse) = (Vec::new(), vec![0; spec.d_obs], Vec::new());
    g.legal(&mut legal);
    g.encode(&mut obs);
    g.encode_sparse(&mut sparse);
    sparse.sort();
    let mut rows = vec![0; legal.len() * spec.d_action];
    g.action_features(&legal, &mut rows);
    (legal, obs, sparse, rows)
}

fn game(deal: u64, bot: &str) -> AkyGame {
    let mut g = AkyGame::new(2, deal);
    (0..2).for_each(|s| g.set_mode(s, AkyGame::bot_mode(bot)));
    g
}

/// The same deal and actions give the same inputs and the same end, also from a
/// copy; an imagined world shows the seat that decides exactly the same.
#[test]
#[ignore = "W4: needs everything, MTG_FORMAT and MTG_HUMAN_DECKS"]
fn games_replay_exactly_and_leak_nothing() {
    for bot in ["random", "floor_random"] {
        for deal in 0..20 {
            let mut rng = SmallRng::seed_from_u64(deal);
            let (mut g, mut again) = (game(deal, bot), game(deal, bot));
            while let Some(seat) = g.to_move() {
                assert_eq!(again.to_move(), Some(seat));
                let now = seen(&g);
                assert_eq!(now, seen(&again), "{bot} deal {deal}: replay");
                assert!(now.0.len() >= 2);
                if rng.gen_bool(0.1) {
                    let world = g.determinize(seat, &mut rng);
                    assert_eq!(now, seen(&world), "{bot} deal {deal}: something hidden shows");
                    again = again.clone();
                }
                let a = now.0[rng.gen_range(0..now.0.len())];
                g.apply(a);
                again.apply(a);
            }
            assert_eq!(again.to_move(), None);
            assert_eq!(g.stats(), again.stats());
            assert_eq!(g.take_notes(), Vec::<String>::new(), "{bot} deal {deal}");
        }
    }
}

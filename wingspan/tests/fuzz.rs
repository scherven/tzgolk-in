//! A short random-playout fuzz on every `cargo test`: every step must keep the
//! state invariants (card conservation, egg limits, cube counts, ...).
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::engine::{self, Node};
use wingspan::{invariants, Config};

#[test]
fn random_playouts_keep_invariants() {
    for seed in 0..120u64 {
        let n = 2 + (seed % 4) as u8;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::core(n));
        loop {
            invariants::validate(&s).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
}

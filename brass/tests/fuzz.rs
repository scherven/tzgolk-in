//! Random playouts: every state keeps the invariants, every game ends, and
//! each era lasts exactly 10 / 9 / 8 rounds at 2 / 3 / 4 players (p.6).
use brass::engine::{self, Node};
use brass::state::Frame;
use brass::{busy_random, invariants, Config};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};

fn run(seed: u64, n: u8, busy: bool) -> ([u8; 2], [u32; 2]) {
    let mut rng = SmallRng::seed_from_u64(seed);
    let mut s = engine::new_game(Config::new(n));
    let mut rounds = [0u8; 2];
    let mut scouts = [0u32; 2];
    let mut steps = 0;
    loop {
        invariants::validate(&s).unwrap_or_else(|e| panic!("seed {seed} n {n} step {steps}: {e}\n{}", brass::describe::render(&s)));
        if let Some(Frame::Act) = s.stack.top() {
            rounds[s.era as usize] = rounds[s.era as usize].max(s.round);
        }
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, o);
            }
            Node::Decision(_) => {
                let ls = engine::legal_steps(&s);
                let i = if busy { busy_random(&s, &ls, &mut rng) } else { rng.gen_range(0..ls.len()) };
                if ls[i] == brass::Step::Scout {
                    scouts[s.era as usize] += 1;
                }
                engine::apply_step(&mut s, ls[i]);
                steps += 1;
            }
        }
    }
    (rounds, scouts)
}

#[test]
fn random_playouts_keep_invariants_and_round_counts() {
    for seed in 0..60u64 {
        let n = 2 + (seed % 3) as u8;
        for busy in [false, true] {
            let (r, scouts) = run(seed, n, busy);
            let want = [10, 9, 8][n as usize - 2];
            // Scout nets -1 card, so heavy scouting can end an era early;
            // without it the era lasts exactly the rulebook's round count.
            for era in 0..2 {
                if scouts[era] == 0 {
                    assert_eq!(r[era], want, "seed {seed} n {n} busy {busy} era {era}");
                } else {
                    assert!(r[era] <= want, "seed {seed} n {n} era {era}: {} rounds", r[era]);
                }
            }
        }
    }
}

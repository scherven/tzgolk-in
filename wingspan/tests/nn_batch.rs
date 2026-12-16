//! `Net::evaluate_batch` computes what `Net::evaluate` computes, per item
//! (IMPROVEMENT-PLAN I7: batching is output-identical, so a parity check is
//! its whole acceptance test).
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::engine::{self, Node};
use wingspan::frame::Step;
use wingspan::ids::Seat;
use wingspan::nn::{BatchScratch, Net, Scratch};
use wingspan::{Config, GameState};

/// Decision states from random playouts over set mixes and player counts.
fn states(k: usize, seed: u64) -> Vec<(GameState, Seat, Vec<Step>)> {
    let set_mixes: Vec<Vec<wingspan::data::Set>> = vec![
        vec![],
        wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).filter(|&s| s != wingspan::data::Set::Core).collect(),
        wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).filter(|&s| s != wingspan::data::Set::Core).take(1).collect(),
    ];
    let mut rng = SmallRng::seed_from_u64(seed);
    let mut out = Vec::new();
    let mut g = 0u64;
    while out.len() < k {
        let n = 2 + (g % 4) as u8;
        let sets = &set_mixes[(g as usize) % set_mixes.len()];
        g += 1;
        let mut s = engine::new_game(Config::with_sets(n, sets));
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                Node::Decision(m) => {
                    let ls = engine::legal_steps(&s);
                    if rng.gen_bool(0.08) && out.len() < k {
                        out.push((s.clone(), m, ls.to_vec()));
                    }
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
    out
}

fn max_err(net: &Net, pos: &[(GameState, Seat, Vec<Step>)], batch: usize) -> f32 {
    let mut sc = Scratch::default();
    let mut bs = BatchScratch::default();
    let mut worst = 0.0f32;
    for chunk in pos.chunks(batch) {
        let items: Vec<(&GameState, Seat, &[Step])> = chunk.iter().map(|(s, m, l)| (s, *m, l.as_slice())).collect();
        let got = net.evaluate_batch(&items, &mut bs);
        assert_eq!(got.len(), chunk.len());
        for ((s, m, l), b) in chunk.iter().zip(&got) {
            let a = net.evaluate(s, *m, l, &mut sc);
            assert_eq!(a.priors.len(), b.priors.len());
            for (x, y) in a.priors.iter().zip(&b.priors) {
                worst = worst.max((x - y).abs());
            }
            for i in 0..a.value.len() {
                worst = worst.max((a.value[i] - b.value[i]).abs());
                // Score is the raw head output ×100; compare on the head's scale.
                worst = worst.max((a.score[i] - b.score[i]).abs() / 100.0);
            }
        }
    }
    worst
}

#[test]
fn batch_matches_scalar() {
    let pos = states(130, 7);
    for &(w, blocks, seed) in &[(64usize, 2usize, 1u64), (128, 3, 2)] {
        let net = Net::random(w, blocks, 32, seed);
        for &b in &[1usize, 7, 64] {
            let e = max_err(&net, &pos, b);
            eprintln!("width {w} blocks {blocks} batch {b}: max |diff| {e:.2e}");
            assert!(e < 1e-5, "width {w} batch {b}: max error {e}");
        }
    }
}

#[test]
fn empty_batch_is_empty() {
    let net = Net::random(32, 1, 16, 0);
    assert!(net.evaluate_batch(&[], &mut BatchScratch::default()).is_empty());
}

//! Ground truth for what the value head guesses: play positions out to the
//! end and look at the scores.
//!
//! A play-out re-deals the hidden cards from the mover's view, then every
//! seat samples the net's policy (temperature 1) until the game ends. So a
//! result means "how this net actually does from here", not perfect play.
//! Comparisons between moves are paired: every move is played out in the
//! same re-dealt worlds with the same random seeds, which removes most of
//! the luck from the difference.

use crate::BrassGame;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use selfplay::nn::{softmax, Net, Scratch};
use selfplay::Game;

/// Margin of seat `p`: its score minus the others' average.
pub fn margin(v: &[f32], p: usize) -> f32 {
    let others: f32 = v.iter().enumerate().filter(|&(i, _)| i != p).map(|(_, x)| x).sum();
    v[p] - others / (v.len() - 1) as f32
}

/// Play `g` to the end, every seat sampling `net`'s policy; final scores.
pub fn rollout(net: &Net, mut g: BrassGame, rng: &mut SmallRng, sc: &mut Scratch) -> Vec<f32> {
    let (mut legal, mut lg, mut v, mut pr) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    while g.to_move().is_some() {
        g.legal(&mut legal);
        let a = if legal.len() == 1 {
            legal[0]
        } else {
            net.evaluate(&[&g], &[legal.as_slice()], sc, &mut lg, &mut v);
            softmax(&lg, 1.0, &mut pr);
            let x: f32 = rng.gen();
            let mut acc = 0.0;
            let mut j = pr.len() - 1;
            for (i, &q) in pr.iter().enumerate() {
                acc += q;
                if acc >= x {
                    j = i;
                    break;
                }
            }
            legal[j]
        };
        g.apply(a);
    }
    g.scores()
}

/// Final scores of `n` play-outs: `out[k][m]` is world k after first move
/// `firsts[m]` (`None` = no move forced, the net plays from here). Worlds
/// and seeds are shared across the moves (paired), and spread over threads.
pub fn playouts(net: &Net, g: &BrassGame, firsts: &[Option<u16>], n: usize, rng: &mut SmallRng) -> Vec<Vec<Vec<f32>>> {
    let mut gm = *g;
    let p = gm.to_move().expect("needs a decision");
    let jobs: Vec<(BrassGame, u64)> = (0..n)
        .map(|_| {
            let mut w = gm.determinize(p, rng);
            w.to_move();
            (w, rng.gen())
        })
        .collect();
    let threads = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(4).min(8).max(1);
    let chunk = n.div_ceil(threads).max(1);
    let mut out = Vec::with_capacity(n);
    std::thread::scope(|s| {
        let hs: Vec<_> = jobs
            .chunks(chunk)
            .map(|part| {
                s.spawn(move || {
                    let mut sc = Scratch::default();
                    part.iter()
                        .map(|&(w, seed)| {
                            firsts
                                .iter()
                                .map(|f| {
                                    let mut wf = w;
                                    if let Some(a) = f {
                                        wf.apply(*a);
                                    }
                                    rollout(net, wf, &mut SmallRng::seed_from_u64(seed), &mut sc)
                                })
                                .collect::<Vec<_>>()
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for h in hs {
            out.extend(h.join().expect("play-out thread"));
        }
    });
    out
}

/// Mean and 95% half-width of a sample.
pub fn mean_ci(x: &[f32]) -> (f32, f32) {
    let n = x.len().max(1) as f32;
    let m = x.iter().sum::<f32>() / n;
    if x.len() < 2 {
        return (m, f32::NAN);
    }
    let var = x.iter().map(|v| (v - m).powi(2)).sum::<f32>() / (n - 1.0);
    (m, 1.96 * (var / n).sqrt())
}

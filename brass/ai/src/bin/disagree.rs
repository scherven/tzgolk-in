//! When the policy and the value head disagree, who is right?
//!
//!     disagree NET [--games 4] [--players 4] [--rollouts 64] [--min 3] [--top 12] [--seed 1]
//!
//! Plays self-play games with NET's policy. At each main-action decision it
//! compares the policy's top move (P) with the move whose aftermath the value
//! head rates best (V; the GUI's "outlook", averaged over re-dealt hidden
//! cards). Where V beats P by at least --min VP of predicted margin, both moves
//! are played out --rollouts times to the end, every seat sampling NET's
//! policy, from the same re-dealt worlds for both moves (paired). The
//! realised margin difference says whether the value head was right.

use brass_ai::gui::check::{margin, rollout};
use brass_ai::gui::think;
use brass_ai::BrassGame;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use selfplay::nn::{softmax, Net, Scratch};
use selfplay::Game;

fn arg(a: &[String], k: &str, d: f64) -> f64 {
    a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let path = a.first().expect("usage: disagree NET [options]");
    let net = Net::load(path, &BrassGame::spec()).expect("load net");
    let games = arg(&a, "--games", 4.0) as u64;
    let n = arg(&a, "--players", 4.0) as u8;
    let rolls = arg(&a, "--rollouts", 64.0) as usize;
    let min = arg(&a, "--min", 3.0) as f32;
    let top = arg(&a, "--top", 12.0) as usize;
    let mut rng = SmallRng::seed_from_u64(arg(&a, "--seed", 1.0) as u64);
    let mut sc = Scratch::default();

    // 1. Collect disagreements from self-play games.
    let mut cases = Vec::new();
    let mut decisions = 0;
    for d in 0..games {
        let mut g = BrassGame::new(n, 9000 + d);
        let mut legal = Vec::new();
        while let Some(p) = g.to_move() {
            g.legal(&mut legal);
            if g.decision_kind() == 0 && legal.len() > 1 {
                decisions += 1;
                let th = think::analyse("", &net, &g, None, &mut rng, &mut sc);
                let pi = th.net_choice();
                let root = margin(&th.value, p as usize);
                let outlook = |i: usize| th.after[i].as_ref().map(|v| margin(v, p as usize) - root);
                let vi = (0..legal.len()).filter(|&i| outlook(i).is_some()).max_by(|&x, &y| outlook(x).partial_cmp(&outlook(y)).unwrap()).unwrap();
                if vi != pi {
                    let gap = outlook(vi).unwrap() - outlook(pi).unwrap();
                    if gap >= min {
                        cases.push((gap, g, p, legal[pi], th.prior[pi], legal[vi], th.prior[vi], outlook(pi).unwrap(), outlook(vi).unwrap()));
                    }
                }
            }
            // Continue the game with the policy (sampled).
            let mut pr = Vec::new();
            let mut lg = Vec::new();
            let mut v = Vec::new();
            net.evaluate(&[&g], &[legal.as_slice()], &mut sc, &mut lg, &mut v);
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
            g.apply(legal[j]);
        }
    }
    cases.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    println!("{decisions} main-action decisions; value head prefers another move by >= {min} VP in {} ({:.0}%)",
             cases.len(), 100.0 * cases.len() as f64 / decisions.max(1) as f64);

    // 2. Settle the biggest disagreements by paired rollouts.
    let mut wins = 0;
    let mut sum_pred = 0.0;
    let mut sum_real = 0.0;
    let k = cases.len().min(top);
    for (gap, g, p, ap, pp, av, pv, op, ov) in cases.into_iter().take(k) {
        let mut diffs = Vec::with_capacity(rolls);
        for _ in 0..rolls {
            let w = g.determinize(p, &mut rng);
            let seed: u64 = rng.gen();
            let mut wp = w;
            wp.apply(ap);
            let mut wv = w;
            wv.apply(av);
            let sp = rollout(&net, wp, &mut SmallRng::seed_from_u64(seed), &mut sc);
            let sv = rollout(&net, wv, &mut SmallRng::seed_from_u64(seed), &mut sc);
            diffs.push(margin(&sv, p as usize) - margin(&sp, p as usize));
        }
        let m = diffs.iter().sum::<f32>() / rolls as f32;
        let sd = (diffs.iter().map(|d| (d - m).powi(2)).sum::<f32>() / (rolls - 1) as f32).sqrt();
        let se = sd / (rolls as f32).sqrt();
        if m > 0.0 {
            wins += 1;
        }
        sum_pred += gap;
        sum_real += m;
        println!("\n[{} {} round {}, {} to move] predicted V-P gap {:+.1}, realised {:+.1} ± {:.1} VP -> {}",
                 if g.s.era == 0 { "canal" } else { "rail" }, "era", g.s.round, brass::describe::SEAT_NAME[p as usize], gap, m, 1.96 * se,
                 if m - 1.96 * se > 0.0 { "value head right" } else if m + 1.96 * se < 0.0 { "policy right" } else { "can't tell" });
        println!("   P (policy {:>4.1}%, outlook {:+.1}): {}", 100.0 * pp, op, g.action_name(ap));
        println!("   V (policy {:>4.1}%, outlook {:+.1}): {}", 100.0 * pv, ov, g.action_name(av));
    }
    if k > 0 {
        println!("\nvalue head's move better in {wins}/{k}; mean predicted gap {:+.1} VP, mean realised {:+.1} VP",
                 sum_pred / k as f32, sum_real / k as f32);
    }
}

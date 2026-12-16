//! Why a search variant plays better or worse, without an arena.
//!
//!     cargo run --release --example searchdiag -- BASE_SPEC N_STATES THREADS SEED VARIANT_SPEC...
//!
//! Root decisions (>= 3 legal steps, one random one per game phase) come from
//! 4-player all-sets games played by BASE with a light random move mix. At
//! each, every variant searches once; its step is judged two ways:
//! - playout regret: value (the searcher's utility) of BASE's pick minus the
//!   variant's, each the mean of 128 greedy3:0.1 playouts from fresh
//!   determinizations (independent of every variant's search);
//! - reference regret: the same difference in a reference search's Q (BASE at
//!   16x sims, 2 seeds).
//! plus the agreement with BASE's pick and with the reference's, the mean
//! prior of the pick, and the root's top-visit share. BASE with a second seed
//! is the first row (the noise floor).
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use wingspan::agent::AgentSpec;
use wingspan::determinize::determinize;
use wingspan::engine::{self, Node};
use wingspan::mcts::{playout, Playout, Utility};

const PLAYOUTS: usize = 128;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let util = Utility::default();
    let base = AgentSpec::parse(&a[0], util).unwrap();
    let (n, threads, seed): (usize, usize, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap());
    let names: Vec<String> = std::iter::once(a[0].clone()).chain(a[4..].iter().cloned()).collect();
    let specs: Vec<AgentSpec> = names.iter().map(|s| AgentSpec::parse(s, util).unwrap()).collect();
    let next = AtomicUsize::new(0);
    // Per variant: [agree base, agree ref, prior, top share, playout regret, sq, ref regret, sq]
    let acc = Mutex::new((0usize, vec![[0.0f64; 8]; specs.len()]));
    let sets = wingspan::agent::parse_sets("all").unwrap();
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= n {
                    break;
                }
                let mut rng = SmallRng::seed_from_u64(seed * 1_000_003 + k as u64);
                // A state: random depth into a greedy3:0.1 game.
                let target = rng.gen_range(5..140);
                let mut s = engine::new_game(wingspan::agent::game_config(4, sets));
                let mut d = 0;
                let ok = loop {
                    match engine::node(&s) {
                        Node::Terminal => break false,
                        Node::Chance => {
                            let o = engine::sample_chance(&s, &mut rng);
                            engine::apply_chance(&mut s, o);
                        }
                        Node::Decision(_) => {
                            let ls = engine::legal_steps(&s);
                            if d >= target && ls.len() >= 3 {
                                break true;
                            }
                            d += 1;
                            let st = wingspan::mcts::greedy3_step(&s, &ls, 0.1, &mut rng);
                            engine::apply_step(&mut s, st);
                        }
                    }
                };
                if !ok {
                    continue;
                }
                let me = match engine::node(&s) {
                    Node::Decision(m) => m,
                    _ => unreachable!(),
                };
                let legal = engine::legal_steps(&s);
                // Reference Q and pick.
                let (mut rn, mut rq) = (vec![0u32; legal.len()], vec![0f64; legal.len()]);
                for j in 0..2u64 {
                    let r = base.player(seed ^ 0x77 ^ (k as u64) << 8 ^ j).search(&s, base.cfg.sims * 16, false).unwrap();
                    for (i, &(_, v, q)) in r.steps.iter().enumerate() {
                        rn[i] += v;
                        rq[i] += v as f64 * q as f64;
                    }
                }
                let rbest = (0..legal.len()).max_by_key(|&i| rn[i]).unwrap();
                let refq = |i: usize| if rn[i] > 0 { rq[i] / rn[i] as f64 } else { 0.0 };
                let b = base.player(seed ^ 0xBA5E ^ (k as u64) << 8).search(&s, base.cfg.sims, false).unwrap();
                let bi = legal.iter().position(|&x| x == b.best()).unwrap();
                let mut vcache: Vec<Option<f64>> = vec![None; legal.len()];
                let value = |i: usize, vc: &mut Vec<Option<f64>>| -> f64 {
                    if let Some(v) = vc[i] {
                        return v;
                    }
                    let mut r2 = SmallRng::seed_from_u64(seed ^ 0xF00D ^ (k as u64) << 16);
                    let mut t = 0.0;
                    for _ in 0..PLAYOUTS {
                        let mut x = determinize(&s, me, &mut r2);
                        engine::apply_step(&mut x, legal[i]);
                        playout(&mut x, &mut r2, Playout::Greedy3(0.1));
                        t += util.terminal(&x)[me.idx()] as f64;
                    }
                    let v = t / PLAYOUTS as f64;
                    vc[i] = Some(v);
                    v
                };
                let mut rows = Vec::new();
                for (vi, sp) in specs.iter().enumerate() {
                    let r = sp.player(seed ^ 0xCAFE ^ ((k as u64) << 8) ^ vi as u64).search(&s, sp.cfg.sims, false).unwrap();
                    let i = legal.iter().position(|&x| x == r.best()).unwrap();
                    let tot: u32 = r.steps.iter().map(|x| x.1).sum();
                    let top = r.steps.iter().map(|x| x.1).max().unwrap();
                    let (pr, rr) = if i == bi {
                        (0.0, 0.0)
                    } else {
                        (value(bi, &mut vcache) - value(i, &mut vcache), refq(bi) - refq(i))
                    };
                    rows.push([
                        (i == bi) as u8 as f64,
                        (i == rbest) as u8 as f64,
                        r.priors[i] as f64,
                        top as f64 / tot.max(1) as f64,
                        pr,
                        pr * pr,
                        rr,
                        rr * rr,
                    ]);
                }
                let mut g = acc.lock().unwrap();
                g.0 += 1;
                for (x, y) in g.1.iter_mut().zip(rows) {
                    for j in 0..8 {
                        x[j] += y[j];
                    }
                }
            });
        }
    });
    let (m, rows) = acc.into_inner().unwrap();
    let m = m as f64;
    println!("{m} states; regrets are utility lost vs BASE's pick (± 95%)");
    println!("{:>6} {:>6} {:>6} {:>6}  {:>17} {:>17}  spec", "=base", "=ref", "prior", "top", "playout regret", "ref regret");
    for (nm, r) in names.iter().zip(rows) {
        let ci = |s: f64, q: f64| 1.96 * ((q / m - (s / m) * (s / m)).max(0.0) / m).sqrt();
        let short = nm.rsplit('/').next().unwrap();
        println!(
            "{:6.3} {:6.3} {:6.3} {:6.3}  {:+.4} ± {:.4}  {:+.4} ± {:.4}  {}",
            r[0] / m, r[1] / m, r[2] / m, r[3] / m, r[4] / m, ci(r[4], r[5]), r[6] / m, ci(r[6], r[7]), short
        );
    }
}

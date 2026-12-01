//! Random-playout throughput (no invariant checks), plus state size.
//!
//!     cargo run --release --bin bench -- [--games N] [--players P] [--sets european]
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::engine::{self, Node};
use wingspan::Config;
use wingspan::data::Set;

/// `--nn [--batch 1,8,...]`: single-threaded network throughput, scalar
/// `Net::evaluate` against `Net::evaluate_batch` per batch size, on random
/// nets of width 256/4 blocks and 128/3 blocks (head 64) over decision states
/// from random playouts (all sets, 2-5 players).
fn bench_nn(args: &[String]) {
    use wingspan::nn::{BatchScratch, Net, Scratch};
    // Accelerate reads this on first use: keep its GEMMs on this thread.
    std::env::set_var("VECLIB_MAXIMUM_THREADS", "1");
    let batches: Vec<usize> = args
        .iter()
        .position(|a| a == "--batch")
        .and_then(|i| args.get(i + 1))
        .map(|v| v.split(',').map(|x| x.parse().unwrap()).collect())
        .unwrap_or_else(|| vec![1, 8, 16, 32, 64, 128]);
    let sets: Vec<Set> = wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).filter(|&s| s != Set::Core).collect();
    let mut rng = SmallRng::seed_from_u64(1);
    let mut pos = Vec::new();
    let mut g = 0u8;
    while pos.len() < 1024 {
        let mut s = engine::new_game(Config::with_sets(2 + g % 4, if g % 2 == 0 { &sets[..] } else { &[] }));
        g = g.wrapping_add(1);
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                Node::Decision(m) => {
                    let ls = engine::legal_steps(&s);
                    if rng.gen_bool(0.1) && pos.len() < 1024 {
                        pos.push((s.clone(), m, ls.to_vec()));
                    }
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
    let t0 = std::time::Instant::now();
    let mut cards = 0usize;
    for (s, m, _) in &pos {
        cards += wingspan::encode::encode(s, *m).cards.len();
    }
    let enc = pos.len() as f64 / t0.elapsed().as_secs_f64();
    println!("encode alone: {enc:.0}/s ({:.1} us), {:.0} card rows per obs", 1e6 / enc, cards as f64 / pos.len() as f64);
    for &(w, blocks) in &[(256usize, 4usize), (128, 3)] {
        let net = Net::random(w, blocks, 64, 1);
        let mut sc = Scratch::default();
        let mut sink = 0.0f32;
        let reps = 3;
        let t0 = std::time::Instant::now();
        for _ in 0..reps {
            for (s, m, l) in &pos {
                sink += net.evaluate(s, *m, l, &mut sc).value[0];
            }
        }
        let scalar = (reps * pos.len()) as f64 / t0.elapsed().as_secs_f64();
        print!("width {w} blocks {blocks}: scalar {scalar:.0} evals/s ({:.1} us)", 1e6 / scalar);
        for &b in &batches {
            let mut bs = BatchScratch::default();
            let t0 = std::time::Instant::now();
            for _ in 0..reps {
                for chunk in pos.chunks(b) {
                    let items: Vec<_> = chunk.iter().map(|(s, m, l)| (s, *m, l.as_slice())).collect();
                    sink += net.evaluate_batch(&items, &mut bs)[0].value[0];
                }
            }
            let r = (reps * pos.len()) as f64 / t0.elapsed().as_secs_f64();
            print!(" | B={b} {r:.0} ({:.2}x)", r / scalar);
        }
        println!();
        std::hint::black_box(sink);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--nn") {
        return bench_nn(&args);
    }
    // --sets european,oceania: expansions to add to core (RULES-EUROPEAN §EU-1.1).
    let sets: Vec<Set> = args
        .iter()
        .position(|a| a == "--sets")
        .and_then(|i| args.get(i + 1))
        .map(|v| {
            // Names as `--sets` elsewhere (`agent::SET_NAMES`); `all` is
            // every set, `promos` the six promo packs.
            v.split(',')
                .filter(|x| !x.is_empty() && *x != "core")
                .flat_map(|x| -> Vec<Set> {
                    match x {
                        "all" => wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).filter(|&s| s != Set::Core).collect(),
                        "promos" => wingspan::agent::SET_NAMES.iter().map(|&(_, s)| s).filter(|s| format!("{s:?}").starts_with("Promo")).collect(),
                        other => vec![wingspan::agent::SET_NAMES
                            .iter()
                            .find(|(n, _)| *n == other)
                            .unwrap_or_else(|| panic!("unknown set {other}"))
                            .1],
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let get = |k: &str, d: u64| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).map(|v| v.parse().unwrap()).unwrap_or(d);
    let games = get("--games", 20000);
    let n = get("--players", 4) as u8;
    let mut rng = SmallRng::seed_from_u64(1);
    let (mut decisions, mut chances) = (0u64, 0u64);
    let t0 = std::time::Instant::now();
    for _ in 0..games {
        let mut s = engine::new_game(Config::with_sets(n, &sets));
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    chances += 1;
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o)
                }
                Node::Decision(_) => {
                    decisions += 1;
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
    let dt = t0.elapsed().as_secs_f64();
    println!(
        "{n}p: {:.0} games/s, {:.2} M decisions/s, {:.0} decisions + {:.0} chance events per game; GameState {} bytes",
        games as f64 / dt,
        decisions as f64 / dt / 1e6,
        decisions as f64 / games as f64,
        chances as f64 / games as f64,
        std::mem::size_of::<wingspan::GameState>()
    );
}

//! Play a game against random agents, choosing from the numbered legal steps.
//!
//!     cargo run --release --bin play -- [seed] [players] [--seat N] [--all]
//!
//! --all   you choose for every seat (hot-seat; useful for setting up a rule case)
//! At the prompt: a number picks that step, `b` prints the board, `q` quits.
use brass::describe::{describe, render, SEAT_NAME};
use brass::engine::{self, Node};
use brass::{busy_random, Config};
use rand::rngs::SmallRng;
use rand::SeedableRng;
use std::io::{self, BufRead, Write};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut nums = Vec::new();
    let mut seat = 0u8;
    let mut all = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seat" => {
                seat = args[i + 1].parse().expect("--seat N");
                i += 1;
            }
            "--all" => all = true,
            a => nums.push(a.parse::<u64>().expect("seed / players")),
        }
        i += 1;
    }
    let seed = nums.first().copied().unwrap_or(1);
    let n = nums.get(1).copied().unwrap_or(4) as u8;
    let mut rng = SmallRng::seed_from_u64(seed);
    let mut s = engine::new_game(Config::new(n));
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    let mut shown = (255u8, 0u8);
    loop {
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, o);
            }
            Node::Decision(p) => {
                let ls = engine::legal_steps(&s);
                if !all && p != seat {
                    let k = busy_random(&s, &ls, &mut rng);
                    println!("  {:<6} {}", SEAT_NAME[p as usize], describe(&s, ls[k]));
                    engine::apply_step(&mut s, ls[k]);
                    continue;
                }
                if (s.era, s.round) != shown {
                    shown = (s.era, s.round);
                    print!("\n{}", render(&s));
                }
                println!("\n{} to choose ({:?}):", SEAT_NAME[p as usize], s.stack.top().unwrap());
                for (k, st) in ls.iter().enumerate() {
                    println!("  {k:>3}. {}", describe(&s, *st));
                }
                loop {
                    print!("> ");
                    io::stdout().flush().unwrap();
                    let Some(Ok(line)) = lines.next() else { return };
                    let line = line.trim();
                    if line == "q" {
                        return;
                    }
                    if line == "b" {
                        print!("{}", render(&s));
                        continue;
                    }
                    match line.parse::<usize>() {
                        Ok(k) if k < ls.len() => {
                            engine::apply_step(&mut s, ls[k]);
                            break;
                        }
                        _ => println!("pick 0..{}, b, or q", ls.len() - 1),
                    }
                }
            }
        }
    }
    print!("\n{}", render(&s));
}

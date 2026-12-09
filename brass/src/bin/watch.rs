//! Print a whole game played by random agents, step by step.
//!
//!     cargo run --release --bin watch -- [seed] [players] [--board] [--draws] [--uniform]
//!
//! --board   print the full state at the start of every round
//! --draws   also print the cards each player draws
//! --uniform pick uniformly among legal steps (default prefers doing things)
//! --quiet   hide automatic events (forced steps, resource sources, flips, income)
use brass::data::*;
use brass::describe::{describe, render, SEAT_NAME};
use brass::engine::{self, Node};
use brass::state::Frame;
use brass::{busy_random, Config};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let nums: Vec<u64> = args.iter().filter_map(|a| a.parse().ok()).collect();
    let seed = nums.first().copied().unwrap_or(1);
    let n = nums.get(1).copied().unwrap_or(4) as u8;
    let board = args.iter().any(|a| a == "--board");
    let draws = args.iter().any(|a| a == "--draws");
    let uniform = args.iter().any(|a| a == "--uniform");
    brass::trace::enable(!args.iter().any(|a| a == "--quiet"));
    let flush = || {
        for e in brass::trace::take() {
            println!("        . {e}");
        }
    };

    let mut rng = SmallRng::seed_from_u64(seed);
    let mut s = engine::new_game(Config::new(n));
    let mut last = (255u8, 0u8);
    println!("Brass: Birmingham, {n} players, seed {seed}");
    loop {
        if matches!(s.stack.top(), Some(Frame::Act)) && (s.era, s.round) != last {
            last = (s.era, s.round);
            if board {
                print!("\n{}", render(&s));
            } else {
                let era = if s.era == 0 { "Canal" } else { "Rail" };
                println!("\n== {era} Era, round {}", s.round);
                for p in s.order[..n as usize].iter() {
                    let pl = &s.players[*p as usize];
                    println!("   {:<6} £{:<3} income {:>3}  VP {:>3}", SEAT_NAME[*p as usize], pl.money, pl.income(), pl.vp);
                }
            }
        }
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let o = engine::sample_chance(&s, &mut rng);
                match s.stack.top() {
                    Some(Frame::SetupMerchant { space }) => {
                        println!("setup: {} gets a merchant that {}", LOC_NAME[MSPACES[space as usize].0 as usize], MKIND_NAME[o.0 as usize])
                    }
                    Some(Frame::SetupOrder { pos }) => println!("setup: turn order {} is {}", pos + 1, SEAT_NAME[o.0 as usize]),
                    Some(Frame::Deal { p, .. }) if draws => println!("      {} draws {}", SEAT_NAME[p as usize], card_name(o.0)),
                    _ => {}
                }
                engine::apply_chance(&mut s, o);
                flush();
            }
            Node::Decision(p) => {
                let ls = engine::legal_steps(&s);
                let i = if uniform { rng.gen_range(0..ls.len()) } else { busy_random(&s, &ls, &mut rng) };
                let lead = if matches!(s.stack.top(), Some(Frame::Act)) { "*" } else { " " };
                println!(" {lead} {:<6} {}   [{} options]", SEAT_NAME[p as usize], describe(&s, ls[i]), ls.len());
                let before: Vec<i32> = s.seats().map(|q| s.players[q as usize].vp).collect();
                let era = s.era;
                engine::apply_step(&mut s, ls[i]);
                flush();
                if s.era != era || s.over {
                    println!("\n-- end of {} Era scoring --", if era == 0 { "Canal" } else { "Rail" });
                    for q in s.seats() {
                        println!("   {:<6} +{} VP -> {}", SEAT_NAME[q as usize], s.players[q as usize].vp - before[q as usize], s.players[q as usize].vp);
                    }
                }
            }
        }
    }
    println!("\n{}", render(&s));
}

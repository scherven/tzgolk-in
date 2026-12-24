//! Plays games and writes them down for a person to read: each turn's board, every
//! decision with its options, the net's probabilities, its value of the position, and
//! what the floor struck, forced or advised against.
//!
//! `watch A B FIRST_DEAL GAMES`: A and B are net files or `floor` or `floor_random`;
//! A sits at seat 0. Nets choose at temperature 1, as in training.

use mtg_aky::act::Tgt;
use mtg_aky::game::AkyGame;
use mtg_aky::view::{Obj, Types, View, Zone};
use rand08::rngs::SmallRng;
use rand08::{Rng, SeedableRng};
use selfplay::nn::{softmax, Net, Scratch};
use selfplay::Game;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

enum Who {
    Net(Box<Net>),
    Bot(selfplay::game::BotFn<AkyGame>, u8),
}

fn main() {
    std::thread::Builder::new().stack_size(256 << 20).spawn(run).expect("a thread").join().expect("no panic");
}

fn who(s: &str) -> Who {
    match AkyGame::bot(s) {
        Some(f) => Who::Bot(f, AkyGame::bot_mode(s)),
        None => Who::Net(Box::new(Net::load_for::<AkyGame>(s, &AkyGame::spec()).expect("a net"))),
    }
}

fn thing(o: &Obj) -> String {
    let mut t = o.name.text.to_string();
    if o.is_creature() {
        t += &format!(" {}/{}", o.power, o.toughness);
        if o.damage > 0 {
            t += &format!(" dmg{}", o.damage);
        }
    }
    if o.loyalty > 0 {
        t += &format!(" loy{}", o.loyalty);
    }
    if o.tapped {
        t += " (T)";
    }
    if o.sick && o.is_creature() {
        t += " (new)";
    }
    t
}

fn board(v: &View, seat: u8) -> String {
    let mine = |land: bool| {
        let mut l: Vec<String> = v.objs.iter().filter(|o| o.zone == Zone::Battlefield && o.controller == seat && (o.is(Types::LAND) && !o.is_creature()) == land).map(thing).collect();
        l.sort();
        let mut out: Vec<(String, u32)> = Vec::new();
        for x in l {
            match out.last_mut() {
                Some(p) if p.0 == x => p.1 += 1,
                _ => out.push((x, 1)),
            }
        }
        out.into_iter().map(|(x, n)| if n > 1 { format!("{n}x {x}") } else { x }).collect::<Vec<_>>().join(", ")
    };
    format!("life {} hand {} | {} || {}", v.players[seat as usize].life, v.players[seat as usize].hand, mine(false), mine(true))
}

fn hand(v: &View) -> String {
    let mut h: Vec<&str> = v.objs.iter().filter(|o| o.zone == Zone::Hand && o.owner == v.me).map(|o| o.name.text).collect();
    h.sort_unstable();
    h.join(", ")
}

fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let players = [who(&args[0]), who(&args[1])];
    let (first, games): (u64, u64) = (args[2].parse().expect("a deal"), args[3].parse().expect("a number"));
    let (mut sc, mut logits, mut value, mut p) = (Scratch::default(), Vec::new(), Vec::new(), Vec::new());
    for deal in first..first + games {
        let mut g = AkyGame::new(2, deal);
        for (s, w) in players.iter().enumerate() {
            g.set_mode(s as u8, match w {
                Who::Net(n) => n.mode,
                Who::Bot(_, m) => *m,
            });
        }
        let mut rng = SmallRng::seed_from_u64(deal ^ 0xF00D);
        println!("\n######## DEAL {deal}");
        let mut last = (0, 9);
        let mut k = 0;
        while let Some(seat) = g.to_move() {
            let v = g.decision().view.clone();
            if (v.turn, v.active) != last {
                last = (v.turn, v.active);
                println!("\n== turn {} (seat {}'s)", v.turn, v.active);
            }
            let mut legal = Vec::new();
            g.legal(&mut legal);
            let verdict = g.verdict();
            let d = g.decision();
            p.clear();
            let mut val = String::new();
            let pick = match &players[seat as usize] {
                Who::Net(n) => {
                    n.evaluate::<AkyGame>(&[&g], &[&legal], &mut sc, &mut logits, &mut value);
                    softmax(&logits, 1.0, &mut p);
                    val = format!(" value {:+.2}", value[0]);
                    let mut r = rng.gen::<f32>();
                    p.iter().position(|x| { r -= x; r < 0.0 }).unwrap_or(p.len() - 1)
                }
                Who::Bot(f, _) => f(&g, &legal, &mut rng),
            };
            println!("[{k}] seat {seat} {:?} {}{val}", v.step, v.ask.waiting.name());
            println!("    me   {}", board(&v, seat));
            println!("    them {}", board(&v, 1 - seat));
            println!("    hand {}", hand(&v));
            if !v.stack.is_empty() {
                println!("    stack {}", v.stack.iter().map(|e| format!("{}:{}", e.controller, e.name.map_or("?", |n| n.text))).collect::<Vec<_>>().join(" < "));
            }
            let b = &v.beyond;
            if b.asks.is_some() || !b.about.is_empty() || !b.next.is_empty() {
                let of = |t: &Tgt| match t {
                    Tgt::Player(p) => format!("seat {p}"),
                    Tgt::Card(id) => v.obj(*id).map_or("?".into(), thing),
                };
                println!("    asks {} about [{}] next {:?}", b.asks.map_or("-", |n| n.text), b.about.iter().map(of).collect::<Vec<_>>().join(", "), b.next.iter().map(|n| n.text).collect::<Vec<_>>());
            }
            let picked = d.index_of(legal[pick]).expect("legal");
            for i in 0..d.ids.len() {
                let mut notes = Vec::new();
                if let Some(x) = legal.iter().position(|a| *a == d.ids[i]).filter(|_| d.ids[i] != u16::MAX) {
                    if let Some(x) = p.get(x) {
                        notes.push(format!("{:.0}%", x * 100.0));
                    }
                } else {
                    notes.push("NOT OFFERED".into());
                }
                notes.extend(verdict.struck.iter().filter(|s| s.0 == i).map(|s| format!("struck {:?}", s.1)));
                notes.extend(verdict.forced.iter().filter(|s| s.0 == i).map(|s| format!("forced {:?}", s.1)));
                notes.extend(verdict.leans.iter().filter(|s| s.0 == i).map(|s| format!("advised against {:?}", s.1)));
                println!("   {} {}  [{}]", if i == picked { ">>" } else { "  " }, mtg_aky::words::option(d, i), notes.join(", "));
            }
            g.apply(legal[pick]);
            k += 1;
        }
        println!("END deal {deal}: scores {:?} notes {:?} stats {}", g.scores(), g.take_notes(), g.stats().unwrap_or_default());
    }
}

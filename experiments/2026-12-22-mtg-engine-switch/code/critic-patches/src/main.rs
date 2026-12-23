mod util; mod walk; mod combat; mod boards; mod pay; mod leak; mod det;
use std::cell::RefCell;
use std::sync::{Arc, Mutex};
use util::*;
thread_local!(static LAST: RefCell<String> = const { RefCell::new(String::new()) });
pub fn last_panic() -> String { LAST.with(|l| l.borrow().clone()) }
fn main() {
    std::panic::set_hook(Box::new(|i| { let m = i.payload().downcast_ref::<String>().cloned().or_else(|| i.payload().downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default(); let l = i.location().map(|l| format!("{}:{}", l.file().rsplit('/').next().unwrap(), l.line())).unwrap_or_default(); LAST.with(|x| *x.borrow_mut() = format!("{} at {l}", m.chars().take(140).collect::<String>())); }));
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize, d: u64| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
    let pool = Arc::new(antikythera_dsl::builtin_pool());
    let book = Mutex::new(Book::default());
    match a[1].as_str() {
        // walk fdn|rnd GAMES SEED0 THREADS DEALEVERY
        "walk" => {
            let (games, seed0, th) = (num(3, 100), num(4, 0), num(5, 3) as usize);
            let opt = walk::Opt { look: a.get(7).map(|_| (num(7, 0) as u32, num(8, 0) as u32)), deals: num(6, 10), rough: std::env::var_os("ROUGH").is_some(), follow: 60 };
            let human = if a[2] == "fdn" { fdn(&pool, 37) } else { vec![] };
            let cards = deckable(&pool); eprintln!("{} cards for random decks", cards.len());
            threads(th, games, &book, "walk", |i, b| { let s = seed0 + i; let mut r = R(mix(s) ^ 5);
                let (x, y) = if a[2] == "fdn" { (human[r.below(human.len())].clone(), human[r.below(human.len())].clone()) } else { (rnd_deck(&pool, &cards, &mut r), rnd_deck(&pool, &cards, &mut r)) };
                walk::game(&pool, x, y, s, &opt, b); });
        }
        // boards N SEED0 THREADS BIG
        "boards" => { let s = boards::sets(&pool); eprintln!("{} plain {} fight {} other {} walkers", s.plain.len(), s.fight.len(), s.other.len(), s.walkers.len()); let (s0, big) = (num(3, 0), num(5, 4) as usize);
            threads(num(4, 3) as usize, num(2, 100), &book, "boards", |i, b| boards::board(&pool, &s, s0 + i, big, b)); }
        // pay N SEED0 THREADS fdn|all
        "pay" => { let s = pay::sets(&pool, a[5] == "fdn"); let s0 = num(3, 0); threads(num(4, 3) as usize, num(2, 100), &book, "pay", |i, b| pay::case(&pool, &s, s0 + i, b)); }
        "start" => { let h = fdn(&pool, 37); let (mut zero, mut bad) = (0, 0); let n = num(2, 2000);
            for s in 0..n { let c = cfg(h[s as usize % h.len()].clone(), h[(s as usize * 7 + 1) % h.len()].clone(), s); let f = |e: &antikythera_core::engine::Engine| format!("{:?}", e.state().players.iter().map(|p| p.hand.iter().chain(&p.library).map(|i| (e.state().objects[*i].card, e.state().objects[*i].serial, *i)).collect::<Vec<_>>()).collect::<Vec<_>>());
                let go = |p: Option<u8>| antikythera_core::engine::Engine::new_with(pool.clone(), &c, &antikythera_core::engine::EngineOptions { starting_player: p.map(antikythera_core::ids::PlayerId), lazy_combat: false });
                let (x, y, z, o) = (go(None), go(Some(0)), go(Some(1)), antikythera_core::engine::Engine::new(pool.clone(), &c)); zero += u32::from(x.state().starting_player.0 == 0);
                if f(&x) != f(&y) || f(&x) != f(&z) || f(&x) != f(&o) || y.state().starting_player.0 != 0 || z.state().starting_player.0 != 1 || y.current().decision().unwrap().player.0 != 0 || z.current().decision().unwrap().player.0 != 1 || o.state().starting_player != x.state().starting_player { bad += 1; } }
            println!("starting player: {n} seeds, {zero} drawn for player 0, {bad} with other shuffles or another starter than given"); return; }
        "leak" => { let h = fdn(&pool, 37); leak::run(&pool, &h, num(2, 1000)); return; }
        // det fdn|rnd N SEED0 THREADS
        "det" => { let human = if a[2] == "fdn" { fdn(&pool, 37) } else { vec![] }; let cards = deckable(&pool); let s0 = num(4, 0);
            threads(num(5, 3) as usize, num(3, 100), &book, "det", |i, b| { let s = s0 + i; let mut r = R(mix(s) ^ 5); let (x, y) = if a[2] == "fdn" { (human[r.below(human.len())].clone(), human[r.below(human.len())].clone()) } else { (rnd_deck(&pool, &cards, &mut r), rnd_deck(&pool, &cards, &mut r)) }; det::game(&pool, x, y, s, b); });
            println!("hash of all games {:016x}", det::SUM.load(std::sync::atomic::Ordering::Relaxed)); }
        _ => panic!("what?"),
    }
    book.lock().unwrap().print();
}

use crate::util::*;
use antikythera_core::card::*;
use antikythera_core::decision::*;
use antikythera_core::engine::*;
use antikythera_core::ids::*;
use std::sync::atomic::{AtomicU64, Ordering};

pub static SUM: AtomicU64 = AtomicU64::new(0);
fn h(s: &str) -> u64 { s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)) }
pub fn full(e: &Engine) -> u64 { let s = e.state(); let mut x = h(&world(s)); for (n, v) in dump(s) { if n != "lazy_combat" { x = mix(x ^ h(&v)); } } mix(x ^ h(&format!("{:?}", e.current()))) }
/// A game, played again from its history, from clones in the middle, on another thread, and with shown_state and deal asked or not.
pub fn game(pool: &P, a: Vec<CardRef>, d: Vec<CardRef>, seed: u64, b: &mut Book) {
    let c = cfg(a, d, seed); let p = PlayerId((seed % 3 == 0) as u8);
    let o = EngineOptions { starting_player: (seed % 3 != 2).then_some(p), lazy_combat: false };
    let mut e = Engine::new_with(pool.clone(), &c, &o); let mut quiet = Engine::new_with(pool.clone(), &c, &o);
    if o.starting_player.is_some_and(|p| e.state().starting_player != p || e.state().active_player != p) { b.add("the starting player isn't the one given", || format!("{seed}")); }
    let mut r = R(mix(seed ^ 0xDE7)); let mut n = 0; let mut mid: Option<Engine> = None; let cut = 50 + r.below(400);
    while let StepResult::Decision(q) = e.current().clone() {
        if n > 2500 || e.state().objects.len() > 260 { break; }
        let k = r.below(q.options.len()) as u32;
        // Looking changes nothing.
        let _ = e.shown_state().stack.len(); if n % 3 == 0 { let v = q.player; let w = e.deal(v, n as u64).unwrap(); let _ = w.shown_state().stack.len(); let mut w = w; w.step(k.min(w.current().decision().unwrap().options.len() as u32 - 1)).unwrap(); }
        if n == cut { mid = Some(e.clone()); }
        let before = e.unforeseen().questions; if std::env::var_os("TELL").is_some() { let s = e.shown_state(); eprintln!("{seed} step {n} turn {} {:?} {} | stack {:?} | graves {:?}", s.turn_number, q.kind, q.options[k as usize].describe(s), s.stack.iter().map(|i| s.pool.get(s.objects[*i].card).name.clone()).collect::<Vec<_>>(), s.players.iter().map(|p| p.graveyard.iter().rev().take(2).map(|i| s.pool.get(s.objects[*i].card).name.clone()).collect::<Vec<_>>()).collect::<Vec<_>>()); }
        e.step(k).unwrap(); if e.unforeseen().questions > before { b.add(format!("unforeseen question: {:?}", e.unforeseen().last), || format!("{seed} step {n} turn {} {:?} {}", e.state().turn_number, q.kind, q.options[k as usize].describe(e.state()))); } quiet.step(k).unwrap(); n += 1;
        if n % 25 == 0 && full(&e) != full(&quiet) { b.add("another game when shown_state and deal are asked", || format!("{seed} step {n}")); break; }
    }
    let end = full(&e); let hist: Vec<u32> = e.history().to_vec();
    if full(&quiet) != end { b.add("another end when shown_state and deal are asked", || format!("{seed}")); }
    let again = std::thread::scope(|s| s.spawn(|| { let mut x = Engine::new_with(pool.clone(), &c, &o); for k in &hist { x.step(*k).unwrap(); } full(&x) }).join().unwrap());
    if again != end { b.add("another game from its history", || format!("{seed}")); }
    if let Some(m) = mid { let rest = hist[m.history().len()..].to_vec(); let x = std::thread::spawn(move || { let mut m = m; for k in rest { m.step(k).unwrap(); } full(&m) }).join().unwrap(); if x != end { b.add("another game from a clone moved to another thread", || format!("{seed}")); } else { b.count("clones moved between threads", 1); } }
    b.count("games", 1); b.count("questions", n as u64); b.count("games to the end", u64::from(e.is_over()));
    SUM.fetch_add(mix(end ^ seed), Ordering::Relaxed);
}

use crate::util::*;
use antikythera_core::card::*;
use antikythera_core::decision::*;
use antikythera_core::engine::*;
use antikythera_core::ids::*;
use antikythera_core::state::*;
use slotmap::Key;
use std::collections::{BTreeMap, HashMap};

fn idx(i: ObjId) -> usize { (i.data().as_ffi() & 0xffff_ffff) as usize }
/// Chi square against a uniform share, with its degrees of freedom, as standard deviations.
fn dev(obs: &[f64], want: &[f64]) -> f64 { let x: f64 = obs.iter().zip(want).filter(|x| *x.1 > 0.0).map(|(o, w)| (o - w) * (o - w) / w).sum(); let n = want.iter().filter(|w| **w > 0.0).count() as f64 - 1.0; (x - n) / (2.0 * n).sqrt() }

pub fn run(pool: &P, decks: &[Vec<CardRef>], games: u64) {
    // One deck, many seeds: what ids and serials say of player 1's cards at player 0's first question.
    let deck = decks[3].clone(); let n = deck.len();
    let kinds: BTreeMap<u32, usize> = { let mut m = BTreeMap::new(); for c in &deck { let k = m.len(); m.entry(c.0).or_insert(k); } m };
    let mut copies = vec![0.0; kinds.len()]; for c in &deck { copies[kinds[&c.0]] += 1.0; }
    let mut by_id: HashMap<usize, Vec<f64>> = HashMap::new(); let mut by_serial = vec![vec![0.0; kinds.len()]; n]; let mut place = vec![vec![0.0; n]; n]; let mut hand = vec![0.0; n];
    let mut near = 0.0; let mut hand_place = vec![vec![0.0; kinds.len()]; 7];
    for seed in 0..games {
        let e = Engine::new_with(pool.clone(), &cfg(deck.clone(), deck.clone(), mix(seed)), &EngineOptions { starting_player: Some(PlayerId((seed % 2) as u8)), lazy_combat: false });
        let s = e.state(); let p = &s.players[1];
        let mut line = Vec::new();
        for (k, i) in p.hand.iter().chain(&p.library).enumerate() { let o = &s.objects[*i]; let c = kinds[&o.card.0]; by_id.entry(idx(*i)).or_insert_with(|| vec![0.0; kinds.len()])[c] += 1.0; let q = o.serial as usize - 1 - n; by_serial[q][c] += 1.0; place[q][k] += 1.0; line.push(q); if k < 7 { hand[q] += 1.0; hand_place[k][c] += 1.0; } }
        near += line.windows(2).filter(|w| w[0].abs_diff(w[1]) == 1).count() as f64;
    }
    let g = games as f64;
    println!("deck of {n}, {} different cards, {games} seeds; deviations in standard deviations of chi square, |x| under 4 is chance", kinds.len());
    let want: Vec<f64> = copies.iter().map(|c| c * g / n as f64).collect();
    let mut a: Vec<f64> = by_serial.iter().map(|r| dev(r, &want)).collect(); a.sort_by(f64::total_cmp); println!("serial -> card: worst {:.2}, median {:.2}", a[n - 1], a[n / 2]);
    let w2 = vec![g / n as f64; n]; let mut a: Vec<f64> = place.iter().map(|r| dev(r, &w2)).collect(); a.sort_by(f64::total_cmp); println!("serial -> place (hand, then library): worst {:.2}, median {:.2}", a[n - 1], a[n / 2]);
    println!("serial -> in the opening hand: {:.2}", dev(&hand, &vec![7.0 * g / n as f64; n]));
    println!("neighbours in the deck with neighbouring serials: {:.4} a game, by chance {:.4}", near / g, (n as f64 - 1.0) * 2.0 / n as f64);
    let mut a: Vec<f64> = hand_place.iter().map(|r| dev(r, &want)).collect(); a.sort_by(f64::total_cmp); println!("place in hand -> card: worst {:.2}", a[6]);
    let sure = by_id.values().filter(|r| r.iter().filter(|x| **x > 0.0).count() == 1).count(); println!("object ids of player 1's hidden cards: {} seen, {sure} always the same card (so an id {} its card)", by_id.len(), if sure > 0 { "TELLS" } else { "doesn't tell" });
    let mut d: Vec<f64> = by_id.values().filter(|r| r.iter().sum::<f64>() > g / 4.0).map(|r| { let t: f64 = r.iter().sum(); dev(r, &copies.iter().map(|c| c * t / n as f64).collect::<Vec<_>>()) }).collect(); d.sort_by(f64::total_cmp); if !d.is_empty() { println!("id -> card: worst {:.1}, median {:.1}", d[d.len() - 1], d[d.len() / 2]); }

    // Deals of one position: each hidden card as likely in each place.
    let mut told = Book::default(); let mut r = R(9);
    let (mut worst, mut tests, mut over) = (f64::MIN, 0, 0);
    let mut orders = (0u64, 0u64);
    for gm in 0..60u64 {
        let mut e = Engine::new(pool.clone(), &cfg(decks[r.below(decks.len())].clone(), decks[r.below(decks.len())].clone(), 777 + gm));
        let stop = 30 + r.below(500); let mut k = 0; let mut done = 0;
        while let StepResult::Decision(q) = e.current() {
            if q.kind == DecisionKind::SearchLibrary { let s = e.shown_state(); let at: Vec<usize> = q.options.iter().filter_map(|o| match o { Choice::Target(Target::Object(i)) => s.players.iter().find_map(|p| p.library.iter().position(|x| x == i)), _ => None }).collect(); if at.len() > 2 { orders.0 += 1; orders.1 += u64::from(at.windows(2).all(|w| w[0] < w[1]) || at.windows(2).all(|w| w[0] > w[1])); } }
            if k >= stop && (e.mid_decision() || done == 0) && done < 3 {
                done += 1; let v = q.player; let s = e.shown_state();
                for owner in 0..2usize {
                    let slots: Vec<ObjId> = s.players[owner].hand.iter().chain(&s.players[owner].library).copied().filter(|i| !s.identity_known(v, *i)).collect();
                    if slots.len() < 5 || q.kind == DecisionKind::SearchLibrary { continue; }
                    let sers: HashMap<u32, usize> = slots.iter().enumerate().map(|(n, i)| (s.objects[*i].serial, n)).collect();
                    let m = slots.len(); let mut t = vec![vec![0.0; m]; m]; let times = 1500;
                    for x in 0..times { let w = e.deal(v, mix(x ^ gm << 32)).unwrap(); let z = w.shown_state(); for (a, i) in slots.iter().enumerate() { match sers.get(&z.objects[*i].serial) { Some(c) => t[a][*c] += 1.0, None => told.add("a card from elsewhere", || format!("{gm} {k}")) } } }
                    let w = vec![times as f64 / m as f64; m]; for row in &t { let d = dev(row, &w); tests += 1; worst = worst.max(d); over += usize::from(d > 3.0); }
                }
            }
            if k > 900 { break; }
            let c = r.below(q.options.len()); e.step(c as u32).unwrap(); k += 1;
        }
    }
    println!("deals: place -> card over 1,500 deals each: {tests} places, worst {worst:.2} sd, {over} above 3 sd (chance: about {:.0})", tests as f64 * 0.005);
    println!("searches: {} with 3 or more options, in {} the options stand in the library's order", orders.0, orders.1);
    told.print();
}

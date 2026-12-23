use crate::util::*;
use antikythera_core::card::*;
use antikythera_core::decision::*;
use antikythera_core::engine::*;
use antikythera_core::ids::*;
use antikythera_core::mana::*;
use antikythera_core::state::*;
use antikythera_core::turn::Step;
use std::collections::BTreeSet;

type Pool = [u8; 6];
const ANY: &[&[u8]] = &[&[0], &[1], &[2], &[3], &[4]];
/// (name, ways to activate, weight)
const SRC: &[(&str, &[&[u8]], u32)] = &[
    ("Plains", &[&[0]], 9), ("Island", &[&[1]], 9), ("Swamp", &[&[2]], 9), ("Mountain", &[&[3]], 9), ("Forest", &[&[4]], 9), ("Wastes", &[&[5]], 2),
    ("Thornwood Falls", &[&[4], &[1]], 4), ("Dimir Guildgate", &[&[1], &[2]], 4), ("Drossforge Bridge", &[&[2], &[3]], 2), ("Underground Sea", &[&[1], &[2]], 2), ("Savai Triome", &[&[3], &[0], &[2]], 2), ("Restless Anchorage", &[&[0], &[1]], 2),
    ("Rogue's Passage", &[&[5]], 4), ("Mutavault", &[&[5]], 2), ("City of Brass", ANY, 2), ("Mana Confluence", ANY, 2), ("Karplusan Forest", &[&[5], &[3], &[4]], 3), ("Llanowar Wastes", &[&[5], &[2], &[4]], 3),
    ("Simic Growth Chamber", &[&[4, 1]], 3), ("Azorius Chancery", &[&[0, 1]], 3), ("Sol Ring", &[&[5, 5]], 3), ("Worn Powerstone", &[&[5, 5]], 2), ("Palladium Myr", &[&[5, 5]], 2), ("Gilded Lotus", &[&[0, 0, 0], &[1, 1, 1], &[2, 2, 2], &[3, 3, 3], &[4, 4, 4]], 2),
    ("Mind Stone", &[&[5]], 2), ("Manalith", ANY, 2), ("Darksteel Ingot", ANY, 1), ("Copper Myr", &[&[4]], 2), ("Birds of Paradise", ANY, 3), ("Llanowar Elves", &[&[4]], 5), ("Boreal Druid", &[&[5]], 2), ("Dryad Arbor", &[&[4]], 2), ("Lotus Petal", ANY, 3), ("Treasure", ANY, 5),
    ("Soulstone Sanctuary", &[&[5]], 3), ("Elvish Archdruid", &[&[4]], 3), ("Bloom Tender", &[&[4]], 1),
];
const GREEN: [u8; 16] = [4; 16];
/// n green mana by one tap.
fn green(n: usize) -> &'static [&'static [u8]] { const fn row(n: usize) -> &'static [u8] { GREEN.split_at(n).0 } static T: [[&[u8]; 1]; 12] = [[row(0)], [row(1)], [row(2)], [row(3)], [row(4)], [row(5)], [row(6)], [row(7)], [row(8)], [row(9)], [row(10)], [row(11)]]; &T[n] }
/// The FDN ones.
const FDN: &[&str] = &["Plains", "Island", "Swamp", "Mountain", "Forest", "Thornwood Falls", "Rogue's Passage", "Llanowar Elves", "Treasure", "Soulstone Sanctuary", "Elvish Archdruid", "Bloom Tender"];

/// What each source could have made, in every way: the pools reached.
fn pools(srcs: &[&[&[u8]]]) -> BTreeSet<Pool> {
    let mut all = BTreeSet::from([[0u8; 6]]);
    for s in srcs { let mut next = all.clone(); for p in &all { for w in *s { let mut q = *p; for m in *w { q[*m as usize] += 1; } next.insert(q); } } all = next; }
    all
}
fn pays(p: &Pool, need: &Pool, generic: u32) -> bool { let mut left = 0u32; for i in 0..6 { if p[i] < need[i] { return false; } left += u32::from(p[i] - need[i]); } left >= generic }
fn payable(srcs: &[&[&[u8]]], need: &Pool, generic: u32) -> bool { pools(srcs).iter().any(|p| pays(p, need, generic)) }

pub struct Sets { cards: Vec<(CardRef, Pool, u32)>, src: Vec<(CardRef, usize)> }
pub fn sets(pool: &CardPool, fdn: bool) -> Sets {
    let mut cards = Vec::new();
    for r in deckable(pool) { let d = pool.get(r); if d.power.is_none() || d.is_land() { continue; } let t = d.oracle_text.to_lowercase(); if ["cost", "kicker", "rather than", "convoke", "delve", "enters", "cast", "mana", "affinity", "improvise", "evoke", "dash", "flash", "morph", "disguise", "bestow", "mutate", "spectacle", "emerge", "warp", "offspring", "plot", "suspend", "foretell", "hand", "impending", "sneak", "blitz", "prototype", "{", "squad", "gift", "as an additional", "devoid", "sunburst", "converge", "adamant"].iter().any(|w| t.contains(w)) || d.name.contains("//") || !d.faces.is_empty() { continue; }
        let (mut n, mut g, mut ok) = ([0u8; 6], 0u32, true);
        for s in d.mana_cost.symbols() { match s { ManaSymbol::Colored(c) => n[*c as usize] += 1, ManaSymbol::Colorless => n[5] += 1, ManaSymbol::Generic(k) => g += u32::from(*k), _ => ok = false } }
        if ok && g + n.iter().map(|x| *x as u32).sum::<u32>() > 0 { cards.push((r, n, g)); } }
    let mut src = Vec::new(); for (i, (n, _, w)) in SRC.iter().enumerate() { if fdn && !FDN.contains(n) || !fdn && matches!(*n, "Elvish Archdruid" | "Bloom Tender") { continue; } let r = pool.lookup(n).or_else(|| pool.iter().find(|(_, d)| d.token && d.name == *n).map(|x| x.0)).unwrap_or_else(|| panic!("{n}")); for _ in 0..*w { src.push((r, i)); } }
    Sets { cards, src }
}
pub fn case(pool: &P, s: &Sets, seed: u64, b: &mut Book) {
    let mut r = R(mix(seed ^ 0x9A1));
    let pick: Vec<(CardRef, usize)> = (0..1 + r.below(7)).map(|_| s.src[r.below(s.src.len())]).collect();
    let forest = pool.lookup("Forest").unwrap();
    let perms: Vec<_> = pick.iter().map(|x| { let mut p = SetupPermanent::new(x.0); p.tapped = r.p(8); p }).collect();
    let free: Vec<bool> = perms.iter().map(|p| !p.tapped).collect();
    // Cards near the edge of what can be paid.
    let hand: Vec<_> = (0..5).map(|_| s.cards[r.below(s.cards.len())]).collect();
    let me = PlayerSetup { life: 20, library: vec![forest; 5], hand: hand.iter().map(|x| x.0).collect(), battlefield: perms, ..PlayerSetup::default() };
    let you = PlayerSetup { life: 20, library: vec![forest; 5], ..PlayerSetup::default() };
    let e = Engine::from_setup(pool.clone(), &Setup { players: vec![me, you], turn_number: 5, active_player: PlayerId(0), step: Step::PrecombatMain, seed, logging: false, opening_hand: false });
    let StepResult::Decision(d) = e.current() else { return };
    let st = e.state();
    let at = |x: &str| format!("[pay {seed}] {x} with {:?}", pick.iter().zip(&free).map(|(p, f)| format!("{}{}", SRC[p.1].0, if *f { "" } else { "(T)" })).collect::<Vec<_>>());
    let bf: Vec<ObjId> = st.battlefield.clone();
    if d.kind != DecisionKind::PriorityAction || bf.len() != pick.len() { b.add("setup isn't as meant", || at("")); return; }
    let elves = pick.iter().filter(|p| matches!(SRC[p.1].0, "Llanowar Elves" | "Elvish Archdruid" | "Bloom Tender")).count();
    let way = |i: usize| -> &'static [&'static [u8]] { if SRC[pick[i].1].0 == "Elvish Archdruid" { green(elves) } else { SRC[pick[i].1].1 } };
    let ways = |keep: &dyn Fn(usize) -> bool| -> Vec<&'static [&'static [u8]]> { (0..pick.len()).filter(|i| free[*i] && keep(*i)).map(way).collect() };
    let sac = |i: usize| matches!(SRC[pick[i].1].0, "Lotus Petal" | "Treasure");
    let all = pools(&ways(&|_| true));
    let lasting = pools(&ways(&|i| !sac(i)));
    for (k, c) in hand.iter().enumerate() {
        let id = st.players[0].hand[k];
        let say = || format!("{} {}", pool.get(c.0).name, pool.get(c.0).mana_cost);
        let can = all.iter().any(|p| pays(p, &c.1, c.2));
        let at_ = d.options.iter().position(|o| *o == Choice::Cast(id));
        b.count("casts judged", 1);
        if at_.is_some() != can { b.add(if can { "payable but not offered" } else { "offered but not payable" }, || at(&say())); continue; }
        let Some(i) = at_ else { continue };
        b.count("casts paid", 1);
        let mut x = e.clone();
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { x.step(i as u32).unwrap(); })).is_err() { b.add(format!("PANIC paying: {}", crate::last_panic()), || at(&say())); continue; }
        let t = x.shown_state();
        if !t.stack.iter().any(|i| t.objects[*i].serial == st.objects[id].serial) { b.add("cast, but it isn't on the stack", || at(&say())); continue; }
        let used: Vec<usize> = (0..pick.len()).filter(|i| free[*i] && t.objects.get(bf[*i]).is_none_or(|o| o.tapped)).collect();
        let left: u32 = t.players[0].mana_pool.colored.iter().map(|x| *x as u32).sum::<u32>() + t.players[0].mana_pool.colorless as u32;
        let names = || used.iter().map(|i| SRC[pick[*i].1].0).collect::<Vec<_>>();
        if !payable(&ways(&|i| used.contains(&i)), &c.1, c.2) { b.add("what was tapped can't have paid it", || format!("{} tapped {:?}", at(&say()), names())); }
        if used.iter().any(|u| payable(&ways(&|i| used.contains(&i) && i != *u), &c.1, c.2)) { b.add("more tapped than needed", || format!("{} tapped {:?} left {left}", at(&say()), names())); }
        if used.iter().any(|u| sac(*u)) && lasting.iter().any(|p| pays(p, &c.1, c.2)) { b.add("a Treasure used though others can pay", || format!("{} tapped {:?}", at(&say()), names())); }
        let burnt = used.iter().filter(|u| sac(**u)).count();
        if burnt > 0 { for s in used.iter().filter(|u| sac(**u)) { if payable(&ways(&|i| i != *s && (!sac(i) || used.contains(&i))), &c.1, c.2) && !lasting.iter().any(|p| pays(p, &c.1, c.2)) { b.add("more sacrificed than needed", || format!("{} tapped {:?}", at(&say()), names())); break; } } }
        let single = used.iter().all(|i| way(*i).iter().all(|w| w.len() == 1)); if single && left > 0 { b.add("mana left over from single sources", || at(&say())); }
        // The rule: with single-mana sources only, no swap of a used source for a free one of an earlier class pays as well.
        let one = |i: usize| way(i).iter().all(|w| w.len() == 1);
        if (0..pick.len()).all(|i| !free[i] || one(i)) && c.1.iter().all(|n| *n == 0) {
            let class = |i: usize| -> u32 { let n = SRC[pick[i].1].0; let cr = matches!(n, "Copper Myr" | "Birds of Paradise" | "Llanowar Elves" | "Boreal Druid" | "Elvish Archdruid" | "Bloom Tender"); let land = !cr && !matches!(n, "Mind Stone" | "Manalith" | "Darksteel Ingot" | "Lotus Petal" | "Treasure" | "Dryad Arbor"); let only_c = SRC[pick[i].1].1 == [&[5u8][..]]; let basic = i < 99 && matches!(n, "Plains" | "Island" | "Swamp" | "Mountain" | "Forest" | "Wastes");
                let cl = if only_c { 0 } else if basic { 1 } else { 2 }; let pain = matches!(n, "Karplusan Forest" | "Llanowar Wastes"); let kd = if land { if cl == 2 && !pain { 1 } else { 0 } } else if cr { 3 } else if n == "Dryad Arbor" { 4 } else { 2 }; (if sac(i) { 1000 } else { 0 }) + cl * 10 + kd };
            let mut want: Vec<usize> = (0..pick.len()).filter(|i| free[*i]).collect(); want.sort_by_key(|i| class(*i)); want.truncate(c.2 as usize); want.sort();
            b.count("generic payments held against the order", 1);
            if want != used { let nm = |v: &[usize], w: &[usize]| { let mut n: Vec<_> = v.iter().filter(|i| !w.contains(i)).map(|i| SRC[pick[*i].1].0).collect(); n.sort(); n }; b.add(format!("generic mana: another order than the rule's: tapped {:?} in place of {:?}", nm(&used, &want), nm(&want, &used)), || format!("{} tapped {:?} wanted {:?}", at(&say()), names(), want.iter().map(|i| SRC[pick[*i].1].0).collect::<Vec<_>>())); }
        }
    }
}

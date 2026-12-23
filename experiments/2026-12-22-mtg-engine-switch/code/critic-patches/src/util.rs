use antikythera_core::card::*;
use antikythera_core::decision::Choice;
use antikythera_core::engine::*;
use antikythera_core::ids::*;
use antikythera_core::state::*;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
pub struct R(pub u64);
impl R {
    pub fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(1); mix(self.0) }
    pub fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
    pub fn p(&mut self, percent: u64) -> bool { self.next() % 100 < percent }
}

/// Faults by kind, each with a count and the first few places.
#[derive(Default)]
pub struct Book { pub m: BTreeMap<String, (u64, Vec<String>)>, pub c: BTreeMap<String, u64> }
impl Book {
    pub fn add(&mut self, kind: impl Into<String>, at: impl FnOnce() -> String) {
        let e = self.m.entry(kind.into()).or_default();
        e.0 += 1;
        if e.1.len() < 3 { e.1.push(at()); }
    }
    pub fn count(&mut self, k: &str, n: u64) { *self.c.entry(k.into()).or_default() += n; }
    pub fn merge(&mut self, o: Book) {
        for (k, v) in o.m { let e = self.m.entry(k).or_default(); e.0 += v.0; for x in v.1 { if e.1.len() < 3 { e.1.push(x); } } }
        for (k, v) in o.c { *self.c.entry(k).or_default() += v; }
    }
    pub fn print(&self) {
        println!("-- counts"); for (k, v) in &self.c { println!("{v:>10}  {k}"); }
        println!("-- faults: {} kinds", self.m.len());
        for (k, v) in &self.m { println!("{:>8}  {k}", v.0); for x in &v.1 { println!("            {}", x.chars().take(900).collect::<String>()); } }
    }
}

pub fn name(s: &GameState, id: ObjId) -> String {
    match s.objects.get(id) { Some(o) => s.pool.get(o.card).name.clone(), None => s.lki.get(&id).map_or("?".into(), |l| format!("(gone) {}", s.pool.get(l.object.card).name)) }
}

pub fn ids_of(c: &Choice, f: &mut impl FnMut(ObjId)) {
    use Choice::*;
    match c {
        Bottom(i) | PlayLand(i) | Cast(i) | AddAttacker(i) | Sacrifice(i) | CastEvoke(i) | CastDash(i) | CastWarp(i) | CastPermitted(i) | CastFree(i) | CastSneak(i)
        | CastImpending(i) | CastWebSlinging(i) | CastAlt(i) | CastBestow(i) | CastMutate(i) | CastOverload(i) | CastAwaken(i) | CastDisturb(i) | Suspend(i) | Foretell(i)
        | Plot(i) | CastFaceDown(i) | TurnFaceUp(i) | IgnoreSearchBan(i) => f(*i),
        Target(antikythera_core::state::Target::Object(i)) | AttackTarget(antikythera_core::state::Target::Object(i)) => f(*i),
        Attackers(v) | ScryBottom(v) | SurveilGraveyard(v) => v.iter().for_each(|i| f(*i)),
        Blocks(v) => v.iter().for_each(|(a, b)| { f(*a); f(*b) }),
        AddBlock { blocker, attacker } => { f(*blocker); f(*attacker) }
        Division(v) => v.iter().for_each(|(t, _)| if let antikythera_core::state::Target::Object(i) = t { f(*i) }),
        Discard { card, .. } => f(*card),
        Activate { source, sacrifice, discard, .. } => { f(*source); sacrifice.iter().for_each(|i| f(*i)); discard.iter().for_each(|i| f(*i)) }
        KeepLegend { obj, .. } | CopyOf { obj, .. } | Unlock { obj, .. } => f(*obj),
        CastFace { card, .. } => f(*card),
        CastHarmonize { card, tap } => { f(*card); tap.iter().for_each(|i| f(*i)) }
        AttackersAt(v) => v.iter().for_each(|(a, _)| f(*a)),
        _ => {}
    }
}

pub fn fdn(pool: &CardPool, every: usize) -> Vec<Vec<CardRef>> {
    let p = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/human/fdn-decks.jsonl";
    let t = std::fs::read_to_string(p).unwrap();
    let mut out = Vec::new(); let mut bad = 0;
    for l in t.lines().step_by(every) {
        let v: serde_json::Value = serde_json::from_str(l).unwrap();
        match v["deck"].as_array().unwrap().iter().map(|n| pool.lookup(n.as_str().unwrap())).collect::<Option<Vec<_>>>() { Some(d) => out.push(d), None => bad += 1 }
    }
    eprintln!("{} decks, {bad} with a card not in the pool", out.len());
    out
}

pub fn deckable(pool: &CardPool) -> Vec<CardRef> {
    // The front of every card that can be in a deck.
    let mut back = std::collections::HashSet::new();
    for (r, d) in pool.iter() { if let Some(f) = d.faces.iter().find(|f| f.0 > r.0) { let _ = f; for f in &d.faces { if f.0 > r.0 { back.insert(f.0); } } } }
    pool.iter().filter(|(r, d)| !d.token && !d.emblem && d.rooms.is_empty() && !back.contains(&r.0) && !d.oracle_text.is_empty() && (d.is_land() || d.mana_cost.symbols().len() > 0) && !pool.is_face_down(*r)).map(|(r, _)| r).collect()
}

pub fn rnd_deck(pool: &CardPool, cards: &[CardRef], r: &mut R) -> Vec<CardRef> {
    let names = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let cols = [antikythera_core::mana::Color::White, antikythera_core::mana::Color::Blue, antikythera_core::mana::Color::Black, antikythera_core::mana::Color::Red, antikythera_core::mana::Color::Green];
    let a = r.below(5); let b = (a + 1 + r.below(4)) % 5;
    let mut d = Vec::new();
    while d.len() < 24 {
        let c = cards[r.below(cards.len())]; let x = pool.get(c);
        if x.is_land() && !r.p(20) { continue; }
        if (0..5).any(|i| i != a && i != b && x.colors().contains(cols[i])) { continue; }
        d.push(c); if r.p(25) { d.push(c); }
    }
    for k in 0..16 { d.push(pool.lookup(names[if k % 2 == 0 { a } else { b }]).unwrap()); }
    d
}

pub fn threads(n: usize, games: u64, book: &Mutex<Book>, out: &str, f: impl Fn(u64, &mut Book) + Sync) {
    let next = std::sync::atomic::AtomicU64::new(0);
    let t0 = std::time::Instant::now();
    std::thread::scope(|s| { for _ in 0..n { std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, || loop {
        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if i >= games { return; }
        let mut b = Book::default(); let one = std::time::Instant::now();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(i, &mut b)));
        if let Err(e) = r { let m = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default(); let _ = m; b.add(format!("PANIC {}", crate::last_panic()), || format!("game {i}")); }
        if one.elapsed().as_secs() >= 8 { eprintln!("slow: {out} game {i}, {:.0} s", one.elapsed().as_secs_f64()); }
        let mut g = book.lock().unwrap(); g.merge(b);
        if i % (games / 20).max(1) == 0 { eprintln!("{out}: {i} of {games}, {:.0} s, {} kinds of fault", t0.elapsed().as_secs_f64(), g.m.len()); }
    }).unwrap(); } });
}

pub fn dump(s: &GameState) -> Vec<(&'static str, String)> { s.field_dump() }
pub fn world(s: &GameState) -> String {
    let mut o = String::new();
    for (id, x) in &s.objects { o += &format!("{id:?} {x:?}\n"); }
    for p in &s.players { o += &format!("{p:?}\n"); }
    o
}
pub type P = Arc<CardPool>;
pub fn cfg(a: Vec<CardRef>, b: Vec<CardRef>, seed: u64) -> GameConfig { GameConfig { decks: vec![a, b], starting_life: 20, seed, logging: false, sideboards: Vec::new() } }

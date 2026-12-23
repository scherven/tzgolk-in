use crate::util::*;
use antikythera_core::card::*;
use antikythera_core::decision::*;
use antikythera_core::engine::*;
use antikythera_core::ids::*;
use antikythera_core::state::*;
use std::collections::{BTreeMap, HashMap};

pub struct Opt { pub look: Option<(u32, u32)>, pub deals: u64, pub rough: bool, pub follow: usize }

fn kind(d: &Decision) -> String { let s = format!("{:?}", d.kind); s.split([' ', '(', '{']).next().unwrap().to_string() }
/// What is resolving or entering, to name a mid-action question by.
pub fn culprit(e: &Engine) -> String {
    let s = e.shown_state();
    let top = s.stack.last().map(|i| { let o = &s.objects[*i]; let src = o.ability.as_ref().map(|a| name(s, a.source)); src.map_or_else(|| name(s, *i), |x| format!("ability of {x}")) });
    top.unwrap_or_else(|| "no stack".into())
}
fn empty(x: &str) -> bool { matches!(x, "[]" | "None" | "{}" | "0" | "false" | "[0, 0]" | "[0, 0, 0, 0]") }

pub fn check_shown(e: &Engine, at: &dyn Fn() -> String, b: &mut Book) {
    let StepResult::Decision(d) = e.current() else { return };
    let s = e.shown_state();
    let f = s.zone_faults();
    if !f.is_empty() { b.add(format!("shown: zone faults: {}", f[0].chars().take(60).collect::<String>()), || format!("{} {} {f:?} {}", culprit(e), kind(d), at())); }
    if !e.mid_decision() {
        if !std::ptr::eq(s, e.state()) { b.add("ordinary question: shown isn't state", || at()); }
    }
    b.count(&format!("{} questions {}", if e.mid_decision() { "mid" } else { "ordinary" }, kind(d)), 1);
    let mut null = 0u64; let mut gone = Vec::new(); let mut unknown = Vec::new();
    for o in &d.options { ids_of(o, &mut |id| match s.objects.get(id) {
        None => if format!("{id:?}") != "ObjId(4294967295v1)" { gone.push(id) } else { null += 1 },
        Some(o) => if !matches!(o.zone, Zone::Battlefield | Zone::Stack) && !s.identity_known(d.player, id) { unknown.push(id) },
    }); }
    if null > 0 { b.count("questions whose options name no object (null id)", 1); }
    if !gone.is_empty() { b.add(format!("option names an object not in shown: {} {}", kind(d), culprit(e)), || format!("{} serial {:?} {}", name(s, gone[0]), s.serial(gone[0]), at())); }
    if !unknown.is_empty() && d.kind != DecisionKind::SearchLibrary {
        let o = &s.objects[unknown[0]];
        b.add(format!("option names a card the seat doesn't know: {} {:?} {}", kind(d), o.zone, culprit(e)), || format!("{} {}", name(s, unknown[0]), at())); }
}

/// Fields that are empty in the picture though they are the same before and after.
fn check_fields(e: &Engine, after: &Engine, at: &dyn Fn() -> String, b: &mut Book) {
    let (was, now, then) = (dump(e.state()), dump(e.shown_state()), dump(after.shown_state()));
    let StepResult::Decision(d) = e.current() else { return };
    for ((x, y), z) in was.iter().zip(&now).zip(&then) {
        if empty(&y.1) && !empty(&x.1) && !empty(&z.1) {
            b.add(format!("field empty in shown, not before nor after: {} at {} {}", x.0, kind(d), if x.0 == "combat" || x.0 == "players" { "".into() } else { culprit(e) }), || format!("{} | {} | {} {}", x.1.chars().take(200).collect::<String>(), y.1, z.1.chars().take(200).collect::<String>(), at()));
        }
    }
    // The stack: nothing of it is missing.
    let (s, t) = (e.state(), e.shown_state());
    let resolving = s.stack.last().copied();
    for i in &s.stack { if !t.stack.contains(i) {
        let which = if Some(*i) == resolving { "the top" } else { "another" };
        let where_ = t.serial(*i).and_then(|n| t.by_serial(n)).map(|n| t.objects[n].zone);
        b.add(format!("shown stack lacks {which} entry of before: {} now {where_:?}", kind(d)), || format!("{} resolving {} {}", name(s, *i), culprit(e), at()));
    } }
}

fn game_names(s: &GameState) -> BTreeMap<u32, (String, u8)> { s.objects.values().filter(|o| o.serial <= s.dealt_cards).map(|o| (o.serial, (s.pool.get(o.card).name.clone(), o.owner.0))).collect() }

fn check_serials(first: &BTreeMap<u32, (String, u8)>, was: &[(ObjId, u32, u32)], turn: u32, maxs: &mut u32, e: &Engine, at: &dyn Fn() -> String, b: &mut Book) {
    let s = e.state();
    let now = game_names(s);
    if &now != first { let x: Vec<_> = now.iter().filter(|(k, v)| first.get(k) != Some(v)).take(4).collect(); b.add("serials: a card has another's number, or is gone", || format!("{x:?} first {:?} {}", x.first().map(|k| first.get(k.0)), at())); }
    let live: HashMap<u32, ObjId> = s.objects.iter().map(|(i, o)| (o.serial, i)).collect();
    for (id, ser, t) in was {
        if s.objects.contains_key(*id) { if s.objects[*id].serial != *ser { b.add("serials: a live object's number changed", || format!("{} {}", name(s, *id), at())); } continue; }
        if s.turn_number != turn { continue; }
        if s.serial(*id) != Some(*ser) && *t != u32::MAX { b.add("serials: gone object's old id doesn't tell it", || format!("{:?} {:?} {} token {} lki {} {}", s.serial(*id), ser, s.pool.get(antikythera_core::card::CardRef(*t)).name, *ser as usize > first.len(), s.lki.contains_key(id), at())); }
        // Follow the engine's own chain of moves.
        let mut i = *id; let mut n = 0;
        while let Some(l) = s.lki.get(&i) { let Some(m) = l.moved_to else { break }; i = m; n += 1; if s.objects.contains_key(i) || n > 40 { break; } }
        if n > 0 && let Some(o) = s.objects.get(i) { if o.serial != *ser { b.add("serials: the card moved and its number didn't", || format!("{} {}", name(s, i), at())); } else { b.count("serials followed through a move", 1); } }
        if *ser > s.dealt_cards && live.contains_key(ser) { b.add("serials: a token's or ability's number lives on in another object", || format!("{} {}", name(s, live[ser]), at())); }
    }
    for (_, o) in &s.objects { if o.serial > *maxs { if o.serial > s.dealt_cards { b.count("serials new", 1); } } }
    *maxs = (*maxs).max(s.objects.values().map(|o| o.serial).max().unwrap_or(0));
}

/// Cards of a library known to a player right after it was shuffled.
fn check_shuffle(was: &[Vec<ObjId>], e: &Engine, at: &dyn Fn() -> String, b: &mut Book) {
    let s = e.state();
    for (p, old) in was.iter().enumerate() {
        let new = &s.players[p].library; let pos = |v: &[ObjId]| v.iter().enumerate().map(|(i, x)| (*x, i)).collect::<HashMap<_, _>>();
        let q = pos(new); let kept: Vec<usize> = old.iter().filter_map(|i| q.get(i).copied()).collect();
        let up = kept.windows(2).filter(|w| w[0] < w[1]).count();
        if kept.len() > 6 && up * 4 < kept.len() * 3 {
            b.count("shuffles seen", 1);
            for v in 0..2u8 { let k: Vec<_> = new.iter().filter(|i| s.identity_known(PlayerId(v), **i)).collect(); if !k.is_empty() { b.add(format!("known in a library just shuffled: {} card(s)", k.len().min(4)), || format!("player {v} knows {:?} of {p}'s, place {:?} of {} {}", k.iter().map(|i| name(s, **i)).collect::<Vec<_>>(), new.iter().position(|x| x == k[0]), new.len(), at())); } }
        }
    }
}
fn strip(o: &GameObject) -> GameObject { let mut o = o.clone(); (o.card, o.serial) = (CardRef(0), 0); o }

pub fn check_deal(e: &Engine, seed: u64, follow: usize, r: &mut R, at: &dyn Fn() -> String, b: &mut Book) {
    let StepResult::Decision(d) = e.current() else { return };
    let v = d.player; let k = kind(d); let mid = if e.mid_decision() { "mid" } else { "ordinary" };
    let w = match e.deal(v, seed) { Ok(w) => w, Err(x) => { b.add(format!("deal refuses at {mid} {k} {}: {x}", culprit(e)), || at()); return; } };
    b.count(&format!("deals {mid}"), 1);
    let tag = format!("deal at {mid} {k}");
    match w.current() { StepResult::Decision(x) if format!("{x:?}") == format!("{d:?}") => {}, _ => b.add(format!("{tag}: another question or options"), || at()) }
    if e.mid_decision() != w.mid_decision() { b.add(format!("{tag}: mid differs"), || at()); }
    let (s, t) = (e.shown_state(), w.shown_state());
    let f = t.zone_faults(); if !f.is_empty() { b.add(format!("{tag}: zone faults"), || format!("{f:?} {}", at())); }
    let search = d.kind == DecisionKind::SearchLibrary;
    let mut offered = Vec::new(); for o in &d.options { ids_of(o, &mut |i| offered.push(i)); }
    // Objects.
    let (mut n_hidden, mut stay) = (0u64, 0u64); let mut groups: HashMap<u8, u64> = HashMap::new();
    if s.objects.len() != t.objects.len() { b.add(format!("{tag}: number of objects"), || at()); }
    for (id, o) in &s.objects {
        let Some(p) = t.objects.get(id) else { b.add(format!("{tag}: an object is missing"), || at()); continue };
        let known = s.identity_known(v, id) || (search && offered.contains(&id));
        if known != (t.identity_known(v, id) || (search && offered.contains(&id))) { b.add(format!("{tag}: known in one world only, {:?}", o.zone), || format!("{} {known} {}", name(s, id), at())); }
        if known { if format!("{o:?}") != format!("{p:?}") { b.add(format!("{tag}: a known card changed, {:?} {:?} controller me {}", o.zone, o.kind, o.controller == v), || format!("{} -> {} {}", name(s, id), name(t, id), at())); } }
        else {
            let (mut x, mut y) = (strip(o), strip(p));
            if !s.pool.is_face_down(o.def) { (x.def, y.def) = (CardRef(0), CardRef(0)); if p.def != p.card && o.def == o.card { b.add(format!("{tag}: def isn't its card's"), || format!("{} {}", name(t, id), at())); } }
            if format!("{x:?}") != format!("{y:?}") { b.add(format!("{tag}: a hidden object's other fields changed"), || format!("{x:?} {y:?} {}", at())); }
            if o.kind == ObjKind::Card && !search { n_hidden += 1; *groups.entry(o.owner.0).or_default() += 1; stay += u64::from(o.serial == p.serial); }
        }
    }
    b.count("hidden places", n_hidden); b.count("hidden places that kept their card", stay); b.count("groups dealt (about as many should have kept)", groups.values().filter(|n| **n > 0).count() as u64);
    for p in 0..2u8 {
        let cards = |s: &GameState| { let mut c: Vec<_> = s.objects.values().filter(|o| o.owner.0 == p).map(|o| (o.serial, o.card.0)).collect(); c.sort(); c };
        if cards(s) != cards(t) { b.add(format!("{tag}: not the same cards for player {p}"), || at()); }
    }
    // Everything else.
    for (x, y) in dump(s).iter().zip(&dump(t)) { if x.1 != y.1 {
        if matches!(x.0, "rng" | "version" | "cversion") { continue; }
        if x.0 == "players" && search { let g = |s: &GameState| { let mut p = s.players.clone(); for q in &mut p { q.library.sort(); } format!("{p:?}") }; if g(s) == g(t) { continue; } }
        b.add(format!("{tag}: field {} changed", x.0), || format!("{} -> {} {}", x.1.chars().take(200).collect::<String>(), y.1.chars().take(200).collect::<String>(), at()));
    } }
    for (x, y) in s.players.iter().zip(&t.players) { if search { let (mut a, mut c) = (x.library.clone(), y.library.clone()); a.sort(); c.sort(); if a != c { b.add("search: another library", || at()); } } }
    // Memory of objects that are gone.
    for (i, l) in &t.lki {
        let mut n = *i; let mut c = 0; while let Some(l) = t.lki.get(&n) { let Some(m) = l.moved_to else { break }; n = m; c += 1; if c > 40 || t.objects.contains_key(n) { break; } }
        if let Some(o) = t.objects.get(n) && c > 0 && !t.identity_known(v, n) && (o.card != l.object.card || o.serial != l.object.serial) {
            b.add(format!("deal: what is remembered (lki) of a hidden object is the true card: {:?} to {:?}", l.object.zone, o.zone), || format!("{} but now {} {}", t.pool.get(l.object.card).name, name(t, n), at()));
        }
    }
    // The same from another world.
    let w2 = w.deal(v, seed ^ 77).unwrap(); let e2 = e.deal(v, seed ^ 77).unwrap();
    if world(w2.shown_state()) != world(e2.shown_state()) { b.add(format!("{tag}: the world tells of the true one"), || at()); }
    // Relisted.
    if !e.mid_decision() {
        let (x, y) = (e.relist(), w.relist());
        let a = |x: &StepResult| match x { StepResult::Decision(d) => format!("{:?} {:?}", d.kind, d.options), StepResult::Over(g) => format!("over {g:?}") };
        if a(&x) != a(&y) { b.add(format!("{tag}: listed anew, the options differ in the dealt world"), || { let (StepResult::Decision(p), StepResult::Decision(q)) = (&x, &y) else { return at() }; let only: Vec<_> = p.options.iter().filter(|o| !q.options.contains(o)).map(|o| o.describe(s)).collect(); let new: Vec<_> = q.options.iter().filter(|o| !p.options.contains(o)).map(|o| o.describe(t)).collect(); format!("only true {only:?} only dealt {new:?} {}", at()) }); }
        if a(&x) != format!("{:?} {:?}", d.kind, d.options) { b.add(format!("relist differs from the question itself at {k} (the test's own trust)"), || { let StepResult::Decision(p) = &x else { return at() }; format!("listed anew only {:?}; in the question only {:?} {}", p.options.iter().filter(|o| !d.options.contains(o)).map(|o| o.describe(s)).collect::<Vec<_>>(), d.options.iter().filter(|o| !p.options.contains(o)).map(|o| o.describe(s)).collect::<Vec<_>>(), at()) }); }
    }
    // The answer does to the cards the seat knows what it does in the true game.
    if std::env::var_os("AFTER").is_some() {
        let known: HashMap<u32, ObjId> = s.objects.iter().filter(|(i, o)| o.kind == ObjKind::Card && (s.identity_known(v, *i) || offered.contains(i))).map(|(i, o)| (o.serial, i)).collect();
        for k in 0..d.options.len().min(4) as u32 {
            let (mut x, mut y) = (e.clone(), w.clone()); x.step(k).unwrap(); y.step(k).unwrap();
            let (x, y) = (x.shown_state(), y.shown_state());
            b.count(&format!("answers compared {mid}"), 1);
            let f = |s: &GameState| -> HashMap<u32, String> { s.objects.values().filter(|o| known.contains_key(&o.serial)).map(|o| (o.serial, format!("{:?} {:?} {} {:?} {}", o.zone, o.controller, o.tapped, o.counters, s.pool.get(o.card).name))).collect() };
            let (p, q) = (f(x), f(y));
            if let Some((n, z)) = p.iter().find(|(n, z)| q.get(n) != Some(z)) { b.add(format!("after the answer a known card is elsewhere in the dealt world: {mid} {} {}", kind(d), culprit(e)), || format!("{z} | {:?} option {} {}", q.get(n), d.options[k as usize].describe(s), at())); break; }
        }
    }
    // Play on in it.
    let mut w = w; let who = culprit(e);
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for n in 0..follow {
            let StepResult::Decision(x) = w.current() else { break };
            let c = r.below(x.options.len()) as u32; w.step(c).unwrap();
            let f = w.shown_state().zone_faults(); if !f.is_empty() { return Some(format!("zone faults after {n}: {f:?}")); }
            if w.unforeseen().bad_answers + w.unforeseen().questions + w.unforeseen().misfits > 0 { return Some(format!("unforeseen after {n}: {:?}", w.unforeseen())); }
        }
        None
    }));
    match res { Ok(None) => {}, Ok(Some(x)) => b.add(format!("{tag}: played on in the dealt world: {}", x.chars().take(50).collect::<String>()), || format!("{who} {x} {}", at())), Err(_) => { let m = crate::last_panic(); b.add(format!("{tag}: PANIC played on in the dealt world: {m}"), || format!("{who} {}", at())) } }
}

pub fn game(pool: &P, a: Vec<CardRef>, d2: Vec<CardRef>, seed: u64, opt: &Opt, b: &mut Book) {
    let e_decks = (a.clone(), d2.clone()); let mut e = Engine::new(pool.clone(), &cfg(a, d2, seed));
    let mut r = R(mix(seed ^ 0xC417)); let mut rc = R(mix(seed ^ 0xC0B));
    let mut lazy = opt.rough.then(|| crate::combat::Lazy { e: Engine::new_with(pool.clone(), &cfg(e_decks.0, e_decks.1, seed), &EngineOptions { lazy_combat: true, starting_player: None }) });
    let first = game_names(e.state());
    let mut maxs = 0; let mut n = 0u32;
    while let StepResult::Decision(d) = e.current() {
        if n > 3000 || e.state().objects.len() > 260 { b.count("games cut at 3000 questions or 260 objects", 1); break; }
        if d.options.is_empty() { b.add("a question without options", || format!("{:?}", d.kind)); break; }
        let turn = e.state().turn_number;
        let at = || format!("[seed {seed} step {n} turn {turn}]");
        let mid = e.mid_decision();
        if let Some((x, y)) = opt.look && n >= x && n <= y {
            let s = e.shown_state();
            println!("== step {n} turn {turn} {:?} mid {mid} {:?} by {} resolving {}", s.step, d.kind, d.player, culprit(&e));
            println!("   battlefield {:?}", s.battlefield.iter().map(|i| format!("{}{}#{}{}", name(s, *i), if s.objects[*i].tapped { "(T)" } else { "" }, s.objects[*i].serial, if s.objects[*i].controller.0 == 0 { "a" } else { "b" })).collect::<Vec<_>>());
            println!("   stack {:?} hands {:?}", s.stack.iter().map(|i| name(s, *i)).collect::<Vec<_>>(), s.players.iter().map(|p| p.hand.iter().map(|i| format!("{}#{}", name(s, *i), s.objects[*i].serial)).collect::<Vec<_>>()).collect::<Vec<_>>());
            println!("   unforeseen {:?} graveyards {:?}", e.unforeseen(), s.players.iter().map(|p| p.graveyard.iter().rev().take(4).map(|i| name(s, *i)).collect::<Vec<_>>()).collect::<Vec<_>>()); println!("   options {:?}", d.options.iter().take(12).map(|o| o.describe(s)).collect::<Vec<_>>());
        }
        check_shown(&e, &at, b);
        if mid || r.next() % opt.deals == 0 { check_deal(&e, r.next(), if r.p(20) { opt.follow } else { 3 }, &mut r, &at, b); }
        if opt.rough { crate::combat::check(&e, 3000, &mut rc, &at, b); }
        let was: Vec<_> = e.state().objects.iter().map(|(i, o)| (i, o.serial, if matches!(o.kind, ObjKind::Card | ObjKind::Token) { o.def.0 } else { u32::MAX })).collect();
        let c = r.below(d.options.len()); let libs: Vec<Vec<ObjId>> = e.state().players.iter().map(|p| p.library.clone()).collect();
        if opt.look.is_some_and(|(x, y)| n >= x && n <= y) { println!("   -> {}", d.options[c].describe(e.shown_state())); }
        let before = mid.then(|| e.clone());
        if let Some(l) = &mut lazy { l.step(&e, c as u32, &mut rc, &at, b); }
        e.step(c as u32).unwrap();
        if let Some(l) = &lazy && n % 7 == 0 && let Some(w) = crate::combat::same(&e, &l.e) && !w.starts_with("question") { b.add("lazy: another state", || format!("{w} {}", at())); }
        if let Some(x) = before { check_fields(&x, &e, &at, b); }
        check_shuffle(&libs, &e, &at, b);
        check_serials(&first, &was, turn, &mut maxs, &e, &at, b);
        n += 1;
    }
    let u = e.unforeseen(); if u != &Unforeseen::default() { b.add("unforeseen isn't zero", || format!("{u:?} seed {seed}")); }
    b.count("games", 1); b.count("steps", n as u64);
}

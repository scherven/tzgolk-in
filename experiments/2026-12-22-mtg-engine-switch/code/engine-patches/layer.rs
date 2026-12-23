use super::{Tally, mix};
use antikythera_core::decision::{Choice, DecisionKind};
use antikythera_core::engine::{DeclareError, Engine};
use antikythera_core::decision::StepResult;
use antikythera_core::ids::ObjId;
use antikythera_core::state::{GameState, Target};

pub struct Watch { k: u64, cards: Vec<(antikythera_core::card::CardRef, antikythera_core::ids::PlayerId)>, on: Vec<String>, n: u64, lazy: Option<Engine> }
fn kind(k: &DecisionKind) -> String { format!("{k:?}").split([' ', '{']).next().unwrap().to_string() }
fn ids(c: &Choice) -> Vec<ObjId> {
    match c {
        Choice::Target(Target::Object(i)) | Choice::Sacrifice(i) | Choice::Discard { card: i, .. } | Choice::KeepLegend { obj: i, .. } | Choice::CopyOf { obj: i, .. } => vec![*i],
        Choice::ScryBottom(v) | Choice::SurveilGraveyard(v) => v.clone(),
        _ => vec![],
    }
}
fn top(s: &GameState) -> String { s.stack.last().map_or("-".into(), |i| s.pool.get(s.objects[*i].def).name.clone()) }
fn deal(s: &GameState) -> Vec<(antikythera_core::card::CardRef, antikythera_core::ids::PlayerId)> {
    let mut v: Vec<_> = s.objects.values().filter(|o| o.serial <= s.dealt_cards).map(|o| (o.serial, (o.card, o.owner))).collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}
impl Watch {
    pub fn new(e: &Engine, k: u64, on: &[String]) -> Self { Watch { k, cards: deal(e.state()), on: on.to_vec(), n: 0, lazy: None } }
    pub fn check(&mut self, e: &Engine, i: u32, t: &mut Tally) {
        self.n += 1;
        let _ = (self.k, mix(0));
        if self.n == 1 && self.on.iter().any(|y| y == "combat" || y == "all") { let mut l = e.clone(); l.set_lazy_combat(true); self.lazy = Some(l); }
        if let Some(l) = &mut self.lazy {
            let d = e.current().decision().unwrap();
            let left = l.current().decision().unwrap().options.is_empty();
            if left != matches!(d.kind, DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers | DecisionKind::AssignCombatDamage { .. }) && !(matches!(d.options[0], Choice::AddAttacker(_) | Choice::AddBlock { .. } | Choice::Done)) { *t.entry(format!("LAZY left out {left} at {:?}", d.kind)).or_insert(0) += 1; }
            if self.n % 2 == 0 { l.list_options(); if format!("{:?}", l.current()) != format!("{:?}", e.current()) { *t.entry(format!("LAZY list differs {:?}", d.kind)).or_insert(0) += 1; } }
            l.step(i).unwrap();
        }
        let on = |x: &str| self.on.iter().any(|y| y == x || y == "all");
        let d = e.current().decision().unwrap();
        let mut bad = |what: String| { *t.entry(what).or_insert(0) += 1; };
        if on("deal") { dealt(e, self.k.wrapping_mul(613) ^ self.n, &mut bad); }
        if on("combat") { combat(e, self.k.wrapping_mul(977) ^ self.n, &mut bad); }
        if on("serial") {
            let s = e.shown_state();
            for f in s.zone_faults() { bad(format!("FAULT {} on {}: {f}", kind(&d.kind), top(s))); }
            if deal(s) != self.cards { bad(format!("CHANGED cards by serial at {} on {}", kind(&d.kind), top(s))); }
        }
        if e.unforeseen().questions + e.unforeseen().bad_answers > 0 { bad(format!("UNFORESEEN decisions seen after {:?}", e.unforeseen())); }
        if on("shown") && e.mid_decision() {
            let s = e.shown_state();
            bad(format!("mid {}", kind(&d.kind)));
            for f in s.zone_faults() { bad(format!("FAULT {} on {}: {f}", kind(&d.kind), top(s))); }
            for c in &d.options { for i in ids(c) { if i != ObjId::default() && !s.objects.contains_key(i) { bad(format!("GONE {} on {}: an option names an object the shown state lacks", kind(&d.kind), top(s)));  if std::env::var("DBG").is_ok() { eprintln!("GONE {i:?} of {:?} lki {:?}\n{}", d, s.lki.get(&i).map(|l| (l.object.kind.clone(), l.object.zone, l.moved_to)), s.describe(d.player)); } } } }
            for b in &s.battlefield { std::hint::black_box(s.characteristics(*b)); }
        }
    }
}

fn state_key(e: &Engine) -> String {
    let s = e.state();
    let bf: Vec<String> = s.battlefield.iter().map(|i| { let o = &s.objects[*i]; format!("{i:?}{}{}{}", o.tapped, o.damage, o.controller) }).collect();
    let d = match e.current() { StepResult::Decision(d) => format!("{:?}{:?}{:?}", d.player, d.kind, d.options), StepResult::Over(r) => format!("{r:?}") };
    format!("{} {} {:?} {:?} {bf:?} {d}", s.version, s.next_timestamp, s.players.iter().map(|p| (p.life, p.hand.len(), p.mana_pool)).collect::<Vec<_>>(), s.combat)
}
fn combat(e: &Engine, seed: u64, bad: &mut dyn FnMut(String)) {
    let d = e.current().decision().unwrap();
    let s = e.state();
    let mut r = seed;
    let mut rnd = |n: usize| { r = mix(r); (r % n.max(1) as u64) as usize };
    if e.mid_decision() { return; }
    if e.check_attackers(&[]) == Err(DeclareError::Begun) || e.check_blockers(&[]) == Err(DeclareError::Begun) { bad("one at a time".into()); return; }
    match &d.kind {
        DecisionKind::DeclareAttackers => {
            let you = s.active_player;
            let foe = s.opponent(you);
            let mine: Vec<ObjId> = s.permanents_of(you).filter(|i| s.characteristics(*i).is_some_and(|c| c.is_creature())).collect();
            for b in s.battlefield.iter().filter(|b| s.can_attack_now(**b) && s.objects[**b].controller == you) { if !mine.contains(b) { bad("BARS a non-creature can attack".into()); } }
            for id in &mine {
                let can = !matches!(e.check_attackers(&[(*id, Target::Player(foe))]), Err(DeclareError::CantAttack(_)));
                if can != s.can_attack_now(*id) { bad(format!("BARS {} {can} {:?}", s.name_of(*id), s.attack_bars(*id))); }
            }
            if !matches!(d.options[0], Choice::Attackers(_)) { bad("attack: one at a time".into()); return; }
            let walkers = mine.iter().any(|i| s.attack_targets(*i) != [Target::Player(foe)] && s.can_attack_now(*i));
            let listed: std::collections::HashSet<Vec<ObjId>> = d.options.iter().map(|c| { let Choice::Attackers(v) = c else { panic!() }; v.clone() }).collect();
            bad(if walkers { "attack asked with several targets".into() } else { "attack asked".to_string() });
            for _ in 0..12 {
                let set: Vec<ObjId> = if rnd(3) > 0 { let Choice::Attackers(v) = &d.options[rnd(d.options.len())] else { panic!() }; v.clone() } else { mine.iter().copied().filter(|_| rnd(2) == 0).collect() };
                let mut asked: Vec<(ObjId, Target)> = set.iter().map(|i| { let t = s.attack_targets(*i); (*i, if t.is_empty() { Target::Player(foe) } else { t[rnd(t.len())] }) }).collect();
                if asked.len() > 1 { let (a, b) = (rnd(asked.len()), rnd(asked.len())); asked.swap(a, b); }
                let got = e.check_attackers(&asked);
                if got.is_ok() != listed.contains(&set) && !(walkers && listed.contains(&set)) { bad(format!("ATTACK {got:?} listed {} walkers {walkers}: {:?} must {:?}", listed.contains(&set), set.iter().map(|i| s.name_of(*i).to_string()).collect::<Vec<_>>(), s.must_attack().iter().map(|i| s.name_of(*i).to_string()).collect::<Vec<_>>())); }
                if got.is_ok() && listed.contains(&set) {
                    let mut a = e.clone(); a.declare_attackers(&asked).unwrap();
                    let mut b = e.clone(); b.step(d.options.iter().position(|c| *c == Choice::Attackers(set.clone())).unwrap() as u32).unwrap();
                    let mut ok = true;
                    while let Some(x) = b.current().decision() { let DecisionKind::ChooseAttackTarget { attacker } = &x.kind else { break };
                        let want = asked.iter().find(|(i, _)| i == attacker).unwrap().1;
                        let Some(k) = x.options.iter().position(|c| *c == Choice::AttackTarget(want)) else { ok = false; bad("ATTACK target not listed".into()); break };
                        b.step(k as u32).unwrap(); }
                    if ok && state_key(&a) != state_key(&b) && !walkers { bad(format!("ATTACK another game {}\n   {}\n   {}", asked.len(), state_key(&a), state_key(&b))); }
                    else if ok && walkers { let (x, y) = (a.state(), b.state()); if format!("{:?}", x.combat) != format!("{:?}", y.combat) || x.players.iter().map(|p| p.life).collect::<Vec<_>>() != y.players.iter().map(|p| p.life).collect::<Vec<_>>() || format!("{:?}", a.current()) != format!("{:?}", b.current()) { bad("ATTACK another game (targets)".into()); } }
                }
            }
        }
        DecisionKind::DeclareBlockers => {
            let you = d.player;
            let mine: Vec<ObjId> = s.permanents_of(you).filter(|i| s.characteristics(*i).is_some_and(|c| c.is_creature())).collect();
            let atk: Vec<ObjId> = s.combat.as_ref().unwrap().attackers.iter().map(|a| a.id).collect();
            for b in &mine {
                let can = !matches!(e.check_blockers(&[(*b, atk[0])]), Err(DeclareError::CantBlock(_)));
                if can != s.can_block_now(*b) { bad(format!("BLOCKNOW {}", s.name_of(*b))); }
                for a in &atk { let c = !matches!(e.check_blockers(&[(*b, *a)]), Err(DeclareError::CantBlock(_) | DeclareError::CantBlockThat { .. }));
                    if c != (s.can_block_now(*b) && s.can_block_pair(*b, *a)) { bad(format!("PAIR {} {}", s.name_of(*b), s.name_of(*a))); } }
            }
            if !matches!(d.options[0], Choice::Blocks(_)) { bad("block: one at a time".into()); return; }
            bad(if s.block_demands_now().is_empty() { "block asked".into() } else { "block asked with demands".to_string() });
            let listed: std::collections::HashSet<Vec<(ObjId, ObjId)>> = d.options.iter().map(|c| { let Choice::Blocks(v) = c else { panic!() }; v.clone() }).collect();
            for _ in 0..12 {
                let set: Vec<(ObjId, ObjId)> = if rnd(3) > 0 { let Choice::Blocks(v) = &d.options[rnd(d.options.len())] else { panic!() }; v.clone() }
                    else { let mut v = Vec::new(); for b in &mine { for a in &atk { if rnd(1 + atk.len()) == 0 { v.push((*b, *a)); } } } v };
                let mut asked = set.clone();
                if asked.len() > 1 { let (a, b) = (rnd(asked.len()), rnd(asked.len())); asked.swap(a, b); }
                let got = e.check_blockers(&asked);
                if got.is_ok() != listed.contains(&set) && !(got == Err(DeclareError::NotTogether) && set.iter().all(|x| x.0 == set[0].0) && s.characteristics(set[0].0).unwrap().has(antikythera_core::card::Keyword::CantBlockAlone)) { bad(format!("BLOCK {got:?} listed {}: {:?}", listed.contains(&set), set.iter().map(|(b, a)| format!("{} -> {}", s.name_of(*b), s.name_of(*a))).collect::<Vec<_>>())); }
                if got.is_ok() && listed.contains(&set) {
                    let mut a = e.clone(); a.declare_blockers(&asked).unwrap();
                    let mut b = e.clone(); b.step(d.options.iter().position(|c| *c == Choice::Blocks(set.clone())).unwrap() as u32).unwrap();
                    if state_key(&a) != state_key(&b) { bad(format!("BLOCK another game {}", asked.len())); }
                }
            }
        }
        DecisionKind::AssignCombatDamage { .. } => {
            let q = s.damage_question().unwrap();
            bad(format!("damage asked{}", if q.as_unblocked.is_some() { " as unblocked" } else if q.through.is_some() { " trample" } else { "" }));
            let mut to: Vec<Target> = q.slots.iter().map(|x| x.0).chain(q.through).collect(); if let Some(t) = q.as_unblocked { if !to.contains(&t) { to.push(t); } }
            for _ in 0..10 {
                let set: Vec<(Target, u32)> = if rnd(2) == 0 { let Choice::Division(v) = &d.options[rnd(d.options.len())] else { panic!() }; v.clone() } else {
                    let mut left = q.power; let mut v = Vec::new(); for (i, t) in to.iter().enumerate() { let n = if i + 1 == to.len() { left } else { rnd(left as usize + 1) as u32 }; left -= n; if n > 0 { v.push((*t, n)); } } v };
                let l = d.options.contains(&Choice::Division(set.clone()));
                let mut asked = set.clone(); asked.reverse();
                let got = e.check_damage(&asked);
                if got.is_ok() != l && !(d.options.len() == 1 && got.is_ok()) { bad(format!("DAMAGE {got:?} listed {l} {q:?} {set:?}")); }
                if got.is_ok() && l { let mut a = e.clone(); a.assign_damage(&asked).unwrap(); let mut b = e.clone(); b.step(d.options.iter().position(|c| *c == Choice::Division(set.clone())).unwrap() as u32).unwrap();
                    if state_key(&a) != state_key(&b) { bad("DAMAGE another game".into()); } }
            }
        }
        _ => {}
    }
}

fn hidden_ids(s: &GameState) -> Vec<ObjId> { s.players.iter().flat_map(|p| p.hand.iter().chain(&p.library).copied()).collect() }
fn dealt(e: &Engine, seed: u64, bad: &mut dyn FnMut(String)) {
    let d = e.current().decision().unwrap();
    let v = d.player;
    let mid = e.mid_decision();
    if !mid && mix(seed) % 8 != 0 { return; }
    let s = e.shown_state();
    let at = format!("{} on {}", kind(&d.kind), if mid { top(s) } else { "-".into() });
    for c in &d.options { for i in ids(c) { if s.objects.get(i).is_some_and(|o| matches!(o.zone, antikythera_core::state::Zone::Hand | antikythera_core::state::Zone::Library)) && !s.identity_known(v, i) { bad(format!("UNMARKED {at}: an option names a card of {:?} not marked as known", s.objects[i].zone)); break; } } }
    for r in 0..2u64 {
        let sd = mix(seed ^ (r << 40));
        let w = match e.deal(v, sd) { Ok(w) => w, Err(x) => { bad(format!("NO DEAL {x} at {at}")); return; } };
        bad(format!("dealt{}", if mid { " mid" } else { "" }));
        if format!("{:?}", w.current()) != format!("{:?}", e.current()) { bad(format!("DEAL another question {at}")); }
        let t = w.shown_state();
        for f in t.zone_faults() { bad(format!("DEAL FAULT {at}: {f}")); }
        if deal(t) != deal(s) { bad(format!("DEAL cards differ {at}")); }
        let (a, b) = (serde_json::to_string(&s.observe(v)).unwrap(), serde_json::to_string(&t.observe(v)).unwrap());
        if a != b { bad(format!("DEAL seen differs {at}")); }
        for c in &d.options { for i in ids(c) { if let (Some(x), Some(y)) = (s.objects.get(i), t.objects.get(i)) { if (x.card, x.serial, x.zone) != (y.card, y.serial, y.zone) && !(s.pool.is_face_down(x.def) && s.pool.is_face_down(y.def) && !s.identity_known(v, i)) { bad(format!("DEAL option {at}: {} is {}", s.name_of(i), t.name_of(i))); } } } }
        for i in hidden_ids(s) { let (x, y) = (&s.objects[i], &t.objects[i]);
            if s.identity_known(v, i) != t.identity_known(v, i) { bad(format!("DEAL knowledge {at}")); }
            if s.identity_known(v, i) { if x.serial != y.serial { bad(format!("DEAL known card moved {at}")); } }
            else { bad("slots".into()); if x.serial == y.serial { bad("slots same card".into()); } } }
        for z in 0..2 { let (x, y) = (&s.players[z], &t.players[z]); if x.hand != y.hand { bad("DEAL hand order".into()); } if x.library.len() != y.library.len() { bad("DEAL library".into()); } }
        if !mid { let mut q = w.clone(); q.determinize(v, sd); let undone = { let n = &q.current().decision().unwrap().options; n.len() == d.options.len() + 1 && n.iter().filter(|o| !d.options.contains(o)).all(|o| matches!(o, Choice::Cast(_))) };
            if undone { bad("listed anew: a cast that was undone just before".into()); } else if format!("{:?}", q.current()) != format!("{:?}", e.current()) { bad(format!("DEAL listed anew differs {at}")); if std::env::var("DBG").is_ok() { let (x, y) = (&e.current().decision().unwrap().options, &q.current().decision().unwrap().options); eprintln!("ANEW only before {:?} only after {:?}\n{}", x.iter().filter(|o| !y.contains(o)).map(|o| o.describe(w.state())).collect::<Vec<_>>(), y.iter().filter(|o| !x.contains(o)).map(|o| o.describe(w.state())).collect::<Vec<_>>(), s.describe(v)); } } }
        let mut q = w.clone();
        let again = w.deal(v, sd).unwrap();
        if deal_places(again.shown_state()) != deal_places(t) { bad(format!("DEAL not the same from the same seed {at}")); if std::env::var("DBG").is_ok() { let u = again.shown_state(); eprintln!("NOTSAME {}", s.describe(v)); for (i, o) in &s.objects { if s.pool.is_face_down(o.def) || o.exiled_face_down() { eprintln!("NOTSAME down {i:?} {:?} {} alt {:?} from {:?} knows {} serial {} t {} u {}", o.zone, s.pool.get(o.card).name, o.alt, o.cast.cast_from(), s.identity_known(v, i), o.serial, t.objects[i].serial, u.objects[i].serial); } } for i in hidden_ids(s) { if t.objects[i].serial != u.objects[i].serial { eprintln!("NOTSAME {i:?} {:?} {:?} true {} t {} {} u {} {} known {}", s.objects[i].zone, s.objects[i].kind, s.pool.get(s.objects[i].card).name, t.pool.get(t.objects[i].card).name, t.objects[i].serial, t.pool.get(u.objects[i].card).name, u.objects[i].serial, s.identity_known(v, i)); } } } }
        for n in 0..6u64 { let Some(x) = q.current().decision() else { break }; let i = mix(sd ^ n) % x.options.len() as u64; q.step(i as u32).unwrap();
            if *q.unforeseen() != Default::default() { bad(format!("DEAL unforeseen {at} {:?}", q.unforeseen())); break; }
            if std::env::var("DBG").is_ok() && !q.state().zone_faults().is_empty() { eprintln!("k {seed} n {n} at {at} r {r}\n orig {:?}\n {}\n dealt now {:?}\n {}\n faults {:?} {}", e.current(), s.describe(v), q.current(), q.state().describe(v), q.state().zone_faults(), s.objects.values().filter(|o| o.serial <= s.dealt_cards).count()); }
            for f in q.state().zone_faults() { bad(format!("DEAL FAULT later {at}: {f}")); } }
    }
}
fn deal_places(s: &GameState) -> Vec<u32> { hidden_ids(s).iter().map(|i| s.objects[*i].serial).collect() }

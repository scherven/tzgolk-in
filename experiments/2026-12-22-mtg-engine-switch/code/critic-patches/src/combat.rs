use crate::util::*;
use antikythera_core::decision::*;
use antikythera_core::engine::*;
use antikythera_core::ids::*;
use antikythera_core::state::*;
use std::collections::BTreeSet;

type Atk = Vec<(ObjId, Target)>;
type Blk = Vec<(ObjId, ObjId)>;
fn key(t: &Target) -> (u8, u64) { match t { Target::Player(p) => (0, p.0 as u64), Target::Object(i) => (1, { use slotmap::Key; i.data().as_ffi() }) } }
fn id(i: &ObjId) -> u64 { use slotmap::Key; i.data().as_ffi() }
fn asked<'a>(e: &'a Engine) -> Option<&'a Decision> { e.current().decision() }
fn norm_a(v: &Atk) -> Vec<(u64, (u8, u64))> { let mut x: Vec<_> = v.iter().map(|(a, t)| (id(a), key(t))).collect(); x.sort(); x }
fn norm_b(v: &Blk) -> Vec<(u64, u64)> { let mut x: Vec<_> = v.iter().map(|(a, t)| (id(a), id(t))).collect(); x.sort(); x }
fn norm_d(v: &[(Target, u32)]) -> Vec<((u8, u64), u32)> { let mut x: Vec<_> = v.iter().filter(|x| x.1 > 0).map(|(a, t)| (key(a), *t)).collect(); x.sort(); x }

/// Every attack the lists lead to, with the engine after it.
fn attacks(e: &Engine, limit: usize) -> Option<Vec<(Atk, Engine)>> {
    let mut out = Vec::new(); let mut todo: Vec<(Vec<ObjId>, Atk, Engine)> = Vec::new();
    let d = asked(e)?;
    for (i, o) in d.options.iter().enumerate() {
        let Choice::Attackers(set) = o else { return None };
        let mut x = e.clone(); x.step(i as u32).unwrap(); todo.push((set.clone(), vec![], x));
    }
    while let Some((set, got, x)) = todo.pop() {
        if todo.len() + out.len() > limit { return None; }
        if let Some(d) = asked(&x) && let DecisionKind::ChooseAttackTarget { attacker } = d.kind && !x.mid_decision() {
            for (i, o) in d.options.iter().enumerate() { let Choice::AttackTarget(t) = o else { panic!("{o:?}") }; let mut y = x.clone(); y.step(i as u32).unwrap(); let mut g = got.clone(); g.push((attacker, *t)); todo.push((set.clone(), g, y)); }
            continue;
        }
        // Those not asked about had one thing to attack.
        let mut full = got.clone();
        for a in &set { if !got.iter().any(|(b, _)| a == b) { let mut t = e.state().attack_targets(*a); if t.len() != 1 { t.retain(|t| !got.iter().any(|(_, u)| u == t)); } full.push((*a, t.first().copied().unwrap_or(Target::Player(PlayerId(9))))); if t.len() != 1 { return None; } } }
        out.push((full, x));
    }
    Some(out)
}

pub fn same(a: &Engine, b: &Engine) -> Option<String> {
    let q = |e: &Engine| format!("{:?}", e.current());
    if q(a) != q(b) { return Some(format!("question {} | {}", q(a).chars().take(300).collect::<String>(), q(b).chars().take(300).collect::<String>())); }
    let (sa, sb) = (a.shown_state(), b.shown_state()); let mid = a.mid_decision(); if mid != b.mid_decision() { return Some("mid".into()); }
    if world(sa) != world(sb) { return Some("objects or players".into()); }
    for (x, y) in dump(sa).iter().zip(&dump(sb)) { if x.1 != y.1 && !matches!(x.0, "version" | "cversion" | "tap_epoch" | "lazy_combat") && !(mid && x.0 == "flow") { return Some(format!("{}: {} | {}", x.0, x.1.chars().take(300).collect::<String>(), y.1.chars().take(300).collect::<String>())); } }
    None
}

pub fn check(e: &Engine, limit: usize, r: &mut R, at: &dyn Fn() -> String, b: &mut Book) {
    if e.mid_decision() { return; }
    let Some(d) = asked(e) else { return };
    let s = e.state();
    let put = |v: &Atk| v.iter().map(|(a, t)| format!("{}#{}>{}", name(s, *a), s.objects[*a].serial, match t { Target::Player(p) => format!("P{}", p.0), Target::Object(i) => name(s, *i) })).collect::<Vec<_>>().join(", ");
    match d.kind {
        DecisionKind::DeclareAttackers => {
            if !d.options.iter().all(|o| matches!(o, Choice::Attackers(_))) { b.count("attackers: asked one at a time", 1); one_by_one_a(e, r, at, b); return; }
            let Some(list) = attacks(e, limit) else { b.count("attackers: too many or not told", 1); return };
            let legal: BTreeSet<_> = list.iter().map(|x| norm_a(&x.0)).collect();
            if legal.len() != list.len() { b.count("attackers: a declaration listed twice", 1); }
            let me = s.active_player; let them = PlayerId(1 - me.0);
            let mine: Vec<ObjId> = s.battlefield.iter().copied().filter(|i| s.objects[*i].controller == me && s.characteristics(*i).is_some_and(|c| c.is_creature())).collect();
            let mut ts = vec![Target::Player(them)];
            ts.extend(s.battlefield.iter().filter(|i| s.characteristics(**i).is_some_and(|c| !c.is_creature() && !c.is_land())).filter(|i| s.objects[**i].controller == them || s.attack_targets(mine[0.min(mine.len() - 1)]).contains(&Target::Object(**i))).map(|i| Target::Object(*i)));
            if mine.is_empty() { return; }
            let total = (ts.len() as f64 + 1.0).powi(mine.len() as i32);
            b.count("attackers: questions compared", 1);
            // Bars and targets, creature by creature.
            for i in &s.battlefield { if s.objects[*i].controller != me { continue; }
                let inlist = list.iter().any(|x| x.0.iter().any(|y| y.0 == *i));
                if s.can_attack_now(*i) != inlist { b.add(format!("can_attack_now {} but in {} listed attack", !inlist, if inlist { "a" } else { "no" }), || format!("{} bars {:?} tax {} {}", name(s, *i), s.attack_bars(*i), s.attack_tax(&[(*i, Target::Player(them))]), at())); }
                if inlist { let t: BTreeSet<_> = list.iter().flat_map(|x| x.0.iter().filter(|y| y.0 == *i).map(|y| key(&y.1))).collect(); let u: BTreeSet<_> = s.attack_targets(*i).iter().map(key).collect(); if t != u { b.add("attack_targets isn't what the lists give", || format!("{} {t:?} {u:?} {}", name(s, *i), at())); } }
            }
            let mut try_ = |v: &Atk| {
                let ok = e.check_attackers(v); b.count("attackers: declarations judged", 1);
                if ok.is_ok() != legal.contains(&norm_a(v)) { b.add(format!("attack {}", if ok.is_ok() { "accepted, not in the list".to_string() } else { let x = ok.as_ref().unwrap_err(); format!("in the list, refused: {}", format!("{x:?}").split(['(', ' ']).next().unwrap()) }), || format!("[{}] {ok:?} {}", put(v), at())); }
            };
            if total <= limit as f64 {
                let base = ts.len() + 1; let mut n = vec![0usize; mine.len()];
                'all: loop {
                    let v: Atk = n.iter().enumerate().filter(|(_, k)| **k > 0).map(|(i, k)| (mine[i], ts[k - 1])).collect(); try_(&v);
                    for i in 0..=n.len() { if i == n.len() { break 'all; } n[i] += 1; if n[i] < base { break; } n[i] = 0; }
                }
            } else { for _ in 0..200 { let v: Atk = mine.iter().filter_map(|m| r.p(50).then(|| (*m, ts[if r.p(70) { 0 } else { r.below(ts.len()) }]))).collect(); try_(&v); } for x in &list { try_(&x.0); } }
            // Nonsense.
            for v in [vec![(mine[0], Target::Player(me))], vec![(mine[0], ts[0]), (mine[0], ts[0])], s.battlefield.iter().filter(|i| s.objects[**i].controller == them).take(1).map(|i| (*i, ts[0])).collect()] { if !v.is_empty() && e.check_attackers(&v).is_ok() { b.add("attack: nonsense accepted", || format!("{} {}", put(&v), at())); } }
            // An attack the lists have and the check refuses as too dear: the lists must have sent fewer.
            for (v, after) in &list { if let Err(DeclareError::CantPay { .. }) = e.check_attackers(v) { let n = after.shown_state().combat.as_ref().map_or(0, |c| c.attackers.len()); if n >= v.len() { b.add("attack refused as too dear, but the lists carried it out", || format!("[{}] {n} attack {}", put(v), at())); } else { b.count("attackers: too dear, and the lists left some at home", 1); } } }
            // The same game after it, in any order given.
            for _ in 0..2 { let (v, after) = &list[r.below(list.len())]; let mut v = v.clone(); for i in (1..v.len()).rev() { v.swap(i, r.below(i + 1)); }
                let mut x = e.clone(); match x.declare_attackers(&v) { Err(_) => continue, Ok(_) => {} } if let Some(w) = same(&x, after) { b.add("attack: another game than through the lists", || format!("[{}] {w} {}", put(&v), at())); } else { b.count("attackers: same game after", 1); } }
        }
        DecisionKind::DeclareBlockers => {
            if !d.options.iter().all(|o| matches!(o, Choice::Blocks(_))) { b.count("blockers: asked one at a time", 1); one_by_one_b(e, r, at, b); return; }
            let list: Vec<Blk> = d.options.iter().map(|o| { let Choice::Blocks(v) = o else { unreachable!() }; v.clone() }).collect();
            let legal: BTreeSet<_> = list.iter().map(norm_b).collect();
            let me = PlayerId(1 - s.active_player.0);
            let atk: Vec<ObjId> = s.combat.as_ref().unwrap().attackers.iter().map(|a| a.id).collect();
            let mine: Vec<ObjId> = s.battlefield.iter().copied().filter(|i| s.objects[*i].controller == me && s.characteristics(*i).is_some_and(|c| c.is_creature())).collect();
            b.count("blockers: questions compared", 1);
            let pairs: Vec<(ObjId, ObjId)> = mine.iter().flat_map(|m| atk.iter().map(move |a| (*m, *a))).collect();
            for p in &pairs { let inlist = list.iter().any(|v| v.contains(p)); let can = s.can_block_pair(p.0, p.1) && s.can_block_now(p.0);
                if can != inlist { b.add(format!("can_block_pair and now {can} but in {} listed block (min {} max {:?} tax {})", if inlist { "a" } else { "no" }, s.min_blockers(p.1), s.max_blockers(p.1), s.block_tax(&[*p]) > 0), || format!("{} blocks {} demands {:?} {}", name(s, p.0), name(s, p.1), s.block_demands_now(), at())); } }
            let bput = |v: &Blk| v.iter().map(|(x, y)| format!("{}#{} blocks {}#{}", name(s, *x), s.objects[*x].serial, name(s, *y), s.objects[*y].serial)).collect::<Vec<_>>().join(", ");
            let mut try_ = |v: &Blk| {
                let ok = e.check_blockers(v); b.count("blockers: declarations judged", 1);
                if ok.is_ok() != legal.contains(&norm_b(v)) { b.add(format!("block {}", if ok.is_ok() { "accepted, not in the list".to_string() } else { let x = ok.as_ref().unwrap_err(); format!("in the list, refused: {}", format!("{x:?}").split(['(', ' ']).next().unwrap()) }), || format!("[{}] {ok:?} {}", bput(v), at())); }
            };
            if pairs.len() < 20 && (1usize << pairs.len()) <= limit { for m in 0..1u32 << pairs.len() { try_(&pairs.iter().enumerate().filter(|(i, _)| m >> i & 1 == 1).map(|x| *x.1).collect()); } }
            else { for _ in 0..300 { let p = [10, 25, 40][r.below(3)]; try_(&pairs.iter().filter(|_| r.p(p)).copied().collect()); } for v in &list { try_(v); } }
            for v in [vec![(atk[0], atk[0])], mine.first().map(|m| vec![(*m, *m)]).unwrap_or_default()] { if !v.is_empty() && e.check_blockers(&v).is_ok() { b.add("block: nonsense accepted", || at()); } }
            for _ in 0..2 { let k = r.below(list.len()); let mut after = e.clone(); after.step(k as u32).unwrap(); let mut v = list[k].clone(); for i in (1..v.len()).rev() { v.swap(i, r.below(i + 1)); } let mut x = e.clone(); if x.declare_blockers(&v).is_err() { continue; } if let Some(w) = same(&x, &after) { b.add("block: another game than through the lists", || format!("[{}] {w} {}", bput(&v), at())); } else { b.count("blockers: same game after", 1); } }
        }
        DecisionKind::AssignCombatDamage { attacker } => {
            let list: Vec<Vec<(Target, u32)>> = d.options.iter().map(|o| { let Choice::Division(v) = o else { panic!("{o:?}") }; v.clone() }).collect();
            let legal: BTreeSet<_> = list.iter().map(|v| norm_d(v)).collect();
            let Some(q) = s.damage_question() else { b.add("no damage_question at the question", || at()); return };
            if q.source != attacker { b.add("damage_question of another", || at()); }
            let mut to: Vec<Target> = q.slots.iter().map(|x| x.0).chain(q.through).chain(q.as_unblocked).collect(); to.dedup();
            for p in 0..2 { let t = Target::Player(PlayerId(p)); if !to.contains(&t) { to.push(t); } }
            b.count("damage: questions compared", 1);
            let full = list.len() > 1; if !full { b.count("damage: list of one", 1); }
            let rule = |v: &[(Target, u32)]| -> bool { let v: Vec<_> = v.iter().filter(|x| x.1 > 0).collect(); let sum: u32 = v.iter().map(|x| x.1).sum(); let to = |t: Target| v.iter().find(|x| x.0 == t).map_or(0, |x| x.1);
                sum == q.power && ((v.len() == 1 && Some(v[0].0) == q.as_unblocked) || (v.iter().all(|x| Some(x.0) == q.through || q.slots.iter().any(|s| s.0 == x.0)) && (q.through.is_none_or(|t| to(t) == 0) || q.slots.iter().all(|s| to(s.0) >= s.1)))) };
            let mut n = 0u64; let mut cur = vec![0u32; to.len()];
            fn go(k: usize, left: u32, cur: &mut Vec<u32>, n: &mut u64, f: &mut dyn FnMut(&[u32])) { if *n > 40_000 { return; } if k == cur.len() - 1 { for x in [left, left + 1] { cur[k] = x; *n += 1; f(cur); } cur[k] = 0; return; } for x in 0..=left { cur[k] = x; go(k + 1, left - x, cur, n, f); } cur[k] = 0; }
            go(0, q.power, &mut cur, &mut n, &mut |c| { let v: Vec<(Target, u32)> = to.iter().copied().zip(c.iter().copied()).collect(); let ok = e.check_damage(&v); if ok.is_ok() != rule(&v) && q.power > 0 { b.add("damage: not as the rule has it", || format!("{c:?} {q:?} {ok:?} {}", at())); } if ok.is_ok() != legal.contains(&norm_d(&v)) && (full || ok.is_err()) { b.add(format!("damage {}", if ok.is_ok() { "accepted, not in the list" } else { "in the list, refused" }), || format!("{} {c:?} {q:?} {ok:?} list {} {}", name(s, attacker), list.len(), at())); } });
            b.count("damage: divisions judged", n);
            for v in &list { if e.check_damage(v).is_err() { b.add("damage in the list, refused", || format!("{v:?} {q:?} {}", at())); } }
            let k = r.below(list.len()); let mut after = e.clone(); after.step(k as u32).unwrap(); let mut x = e.clone(); if x.assign_damage(&list[k]).is_ok() { if let Some(w) = same(&x, &after) { b.add("damage: another game than through the lists", || format!("{w} {}", at())); } else { b.count("damage: same game after", 1); } }
        }
        _ => {}
    }
}

/// The same game played with the lists left out, some declarations made whole.
pub struct Lazy { pub e: Engine }
impl Lazy {
    pub fn step(&mut self, listed: &Engine, c: u32, r: &mut R, at: &dyn Fn() -> String, b: &mut Book) {
        let (x, y) = (asked(listed).unwrap(), asked(&self.e).unwrap());
        if format!("{:?}{:?}", x.player, x.kind) != format!("{:?}{:?}", y.player, y.kind) { b.add("lazy: another question", || format!("{:?} {:?} {}", x.kind, y.kind, at())); }
        let combat = matches!(x.kind, DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers | DecisionKind::AssignCombatDamage { .. });
        if y.options.is_empty() { if !combat { b.add("lazy: empty list elsewhere", || format!("{:?} {}", y.kind, at())); } b.count("lazy: lists left out", 1); { let mut w = self.e.deal(y.player, r.next()).unwrap(); if format!("{:?}", w.current()) != format!("{:?}", self.e.current()) { b.add("lazy: a dealt world asks another thing", || at()); } if format!("{:?}", w.list_options().options) != format!("{:?}", x.options) { b.add("lazy: a dealt world lists other options", || format!("{:?} {}", x.kind, at())); } } if r.p(50) { let o = format!("{:?}", self.e.list_options().options); if o != format!("{:?}", x.options) { b.add("lazy: list_options gives another list", || at()); } } }
        else if format!("{:?}", x.options) != format!("{:?}", y.options) { b.add("lazy: other options", || format!("{:?} {}", x.kind, at())); }
        self.e.step(c).unwrap();
    }
}

fn say(s: &GameState, v: &Atk) -> String { v.iter().map(|(a, t)| format!("{}#{}>{}", name(s, *a), s.objects[*a].serial, match t { Target::Player(p) => format!("P{}", p.0), Target::Object(i) => name(s, *i) })).collect::<Vec<_>>().join(", ") }
/// Too many attacks to list: a declaration is legal when it can be made one creature at a time.
fn one_by_one_a(e: &Engine, r: &mut R, at: &dyn Fn() -> String, b: &mut Book) {
    let s = e.state(); let me = s.active_player;
    let mine: Vec<ObjId> = s.battlefield.iter().copied().filter(|i| s.objects[*i].controller == me && s.can_attack_now(*i)).collect();
    for _ in 0..12 {
        let p = [15, 50, 85, 100][r.below(4)];
        let v: Atk = mine.iter().copied().filter(|_| r.p(p)).collect::<Vec<_>>().iter().map(|m| { let t = s.attack_targets(*m); (*m, t[r.below(t.len())]) }).collect();
        let ok = e.check_attackers(&v);
        let mut x = e.clone(); let mut left = v.clone(); let mut why = "";
        for _ in 0..80 { let Some(d) = asked(&x) else { break }; let i = match d.kind {
            DecisionKind::DeclareAttackers if left.is_empty() => d.options.iter().position(|o| *o == Choice::Done),
            DecisionKind::DeclareAttackers => d.options.iter().position(|o| matches!(o, Choice::AddAttacker(a) if left.iter().any(|l| l.0 == *a))),
            DecisionKind::ChooseAttackTarget { attacker } => d.options.iter().position(|o| matches!(o, Choice::AttackTarget(t) if v.contains(&(attacker, *t)))),
            _ => break };
            let Some(i) = i else { why = if left.is_empty() { "no Done or target" } else { "not offered" }; break };
            if let Choice::AddAttacker(a) = d.options[i] { left.retain(|l| l.0 != a); } x.step(i as u32).unwrap(); }
        let got = x.shown_state().combat.as_ref().map(|c| c.attackers.iter().map(|a| (a.id, a.attacking)).collect::<Vec<_>>()).unwrap_or_default();
        let reached = why.is_empty() && norm_a(&got) == norm_a(&v);
        b.count("attackers: one by one compared", 1);
        if reached != ok.is_ok() { b.add(format!("attack one by one: {} but direct {}", if reached { "possible".into() } else { format!("not possible ({why})") }, match &ok { Ok(()) => "accepted".into(), Err(x) => format!("{x:?}").split(['(', ' ']).next().unwrap().to_string() }), || format!("[{}] got [{}] must {:?} {}", say(s, &v), say(s, &got), s.must_attack().len(), at())); }
        else if reached { let mut y = e.clone(); y.declare_attackers(&v).unwrap(); if let Some(w) = same(&x, &y) { b.add("attack: another game than one by one", || format!("{w} {}", at())); } else { b.count("attackers: one by one, same game after", 1); } }
    }
}
fn one_by_one_b(e: &Engine, r: &mut R, at: &dyn Fn() -> String, b: &mut Book) {
    let s = e.state(); let me = PlayerId(1 - s.active_player.0);
    let atk: Vec<ObjId> = s.combat.as_ref().unwrap().attackers.iter().map(|a| a.id).collect();
    let mine: Vec<ObjId> = s.battlefield.iter().copied().filter(|i| s.objects[*i].controller == me && s.can_block_now(*i)).collect();
    let bput = |v: &Blk| v.iter().map(|(x, y)| format!("{}#{} blocks {}#{}", name(s, *x), s.objects[*x].serial, name(s, *y), s.objects[*y].serial)).collect::<Vec<_>>().join(", ");
    for _ in 0..12 {
        let p = [15, 50, 85, 100][r.below(4)];
        let v: Blk = mine.iter().copied().filter(|_| r.p(p)).collect::<Vec<_>>().iter().filter_map(|m| { let c: Vec<_> = atk.iter().filter(|a| s.can_block_pair(*m, **a)).collect(); (!c.is_empty()).then(|| (*m, *c[r.below(c.len())])) }).collect();
        let ok = e.check_blockers(&v);
        let mut x = e.clone(); let mut left = v.clone(); let mut why = "";
        for _ in 0..80 { let Some(d) = asked(&x) else { break }; let i = match d.kind {
            DecisionKind::DeclareBlockers if left.is_empty() => d.options.iter().position(|o| *o == Choice::Done),
            DecisionKind::DeclareBlockers => d.options.iter().position(|o| matches!(o, Choice::AddBlock { blocker, attacker } if left.contains(&(*blocker, *attacker)))),
            _ => break };
            let Some(i) = i else { why = if left.is_empty() { "no Done" } else { "not offered" }; break };
            if let Choice::AddBlock { blocker, attacker } = d.options[i] { left.retain(|l| *l != (blocker, attacker)); } x.step(i as u32).unwrap(); }
        let got: Blk = x.shown_state().combat.as_ref().map(|c| c.attackers.iter().flat_map(|a| a.blockers.iter().map(|b| (*b, a.id)).collect::<Vec<_>>()).collect()).unwrap_or_default();
        let reached = why.is_empty() && norm_b(&got) == norm_b(&v);
        b.count("blockers: one by one compared", 1);
        if reached != ok.is_ok() { b.add(format!("block one by one: {} but direct {}", if reached { "possible".into() } else { format!("not possible ({why})") }, match &ok { Ok(()) => "accepted".into(), Err(x) => format!("{x:?}").split(['(', ' ']).next().unwrap().to_string() }), || format!("[{}] got [{}] demands {:?} {}", bput(&v), bput(&got), s.block_demands_now(), at())); }
        else if reached { let mut y = e.clone(); y.declare_blockers(&v).unwrap(); if let Some(w) = same(&x, &y) { b.add("block: another game than one by one", || format!("{w} {}", at())); } else { b.count("blockers: one by one, same game after", 1); } }
    }
}

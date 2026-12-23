use crate::{combat, util::*};
use antikythera_core::card::*;
use antikythera_core::decision::*;
use antikythera_core::engine::*;
use antikythera_core::ids::*;
use antikythera_core::turn::Step;

pub struct Sets { pub plain: Vec<CardRef>, pub fight: Vec<CardRef>, pub other: Vec<CardRef>, pub walkers: Vec<CardRef> }
pub fn sets(pool: &CardPool) -> Sets {
    let c = deckable(pool);
    let has = |r: &CardRef, w: &[&str]| { let t = pool.get(*r).oracle_text.to_lowercase(); w.iter().any(|x| t.contains(x)) };
    let creature = |r: &CardRef| pool.get(*r).power.is_some() && !has(r, &["when this creature enters", "as this creature enters"]);
    let words = ["attack", "block", "menace", "defender", "decayed", "goad"];
    Sets {
        plain: c.iter().copied().filter(|r| creature(r) && pool.get(*r).toughness != Some(0)).collect(),
        fight: c.iter().copied().filter(|r| creature(r) && pool.get(*r).toughness != Some(0) && (has(r, &words) || has(r, &["trample", "deathtouch"]))).collect(),
        other: c.iter().copied().filter(|r| pool.get(*r).power.is_none() && !pool.get(*r).is_land() && has(r, &["can't attack", "can't block", "attack if able", "block if able", "attacks each", "creatures can attack", "can block", "assign combat damage", "defender", "attack you"]) && !pool.get(*r).types.contains(CardType::Instant) && !pool.get(*r).types.contains(CardType::Sorcery) && !has(r, &["enchant "])).collect(),
        walkers: c.iter().copied().filter(|r| pool.get(*r).loyalty > 0).collect(),
    }
}
pub fn board(pool: &P, s: &Sets, seed: u64, big: usize, b: &mut Book) {
    let mut r = R(mix(seed ^ 0xB0A2D));
    let lands: Vec<CardRef> = ["Plains", "Island", "Swamp", "Mountain", "Forest"].iter().map(|n| pool.lookup(n).unwrap()).collect();
    let mut side = |r: &mut R| {
        let mut p = PlayerSetup { life: 40, library: (0..12).map(|i| lands[i % 5]).collect(), ..PlayerSetup::default() };
        for _ in 0..r.below(6) { p.battlefield.push(SetupPermanent::new(lands[r.below(5)])); }
        for _ in 0..1 + r.below(big) { let from = if r.p(65) { &s.fight } else { &s.plain }; let mut x = SetupPermanent::new(from[r.below(from.len())]); x.tapped = r.p(12); p.battlefield.push(x); }
        if r.p(35) { p.battlefield.push(SetupPermanent::new(s.other[r.below(s.other.len())])); }
        while r.p(30) { p.battlefield.push(SetupPermanent::new(s.walkers[r.below(s.walkers.len())])); }
        p
    };
    let players = vec![side(&mut r), side(&mut r)];
    let setup = Setup { players, turn_number: 6, active_player: PlayerId(0), step: Step::BeginningOfCombat, seed, logging: false, opening_hand: false };
    let mut e = Engine::from_setup(pool.clone(), &setup);
    let mut lazy = combat::Lazy { e: Engine::from_setup_with(pool.clone(), &setup, &EngineOptions { lazy_combat: true, starting_player: None }) };
    b.count("boards", 1);
    for n in 0..60 {
        let StepResult::Decision(d) = e.current() else { break };
        let at = || format!("[board {seed} question {n}]");
        if d.options.is_empty() { b.add("no options", || at()); break; }
        combat::check(&e, 4096, &mut r, &at, b);
        let mut c = r.below(d.options.len());
        match d.kind {
            DecisionKind::DeclareAttackers => for _ in 0..3 { let k = r.below(d.options.len()); if let (Choice::Attackers(x), Choice::Attackers(y)) = (&d.options[c], &d.options[k]) && y.len() > x.len() { c = k; } },
            DecisionKind::DeclareBlockers => for _ in 0..3 { let k = r.below(d.options.len()); if let (Choice::Blocks(x), Choice::Blocks(y)) = (&d.options[c], &d.options[k]) && y.len() > x.len() { c = k; } },
            DecisionKind::PriorityAction if r.p(85) => c = d.options.iter().position(|o| *o == Choice::Pass).unwrap_or(c),
            _ => {}
        }
        if std::env::var_os("LOOK").is_some() { println!("{n} {:?} {:?} {:?} -> {} of {} | {:?}", e.state().step, d.kind, d.player, d.options[c].describe(e.state()), d.options.len(), if n == 4 { e.state().battlefield.iter().map(|i| format!("{}{}{}", name(e.state(), *i), if e.state().objects[*i].controller.0 == 0 { 'a' } else { 'b' }, if e.state().can_attack_now(*i) { "!" } else { "" })).collect() } else { vec![] }); }
        lazy.step(&e, c as u32, &mut r, &at, b);
        e.step(c as u32).unwrap();
        if let Some(w) = combat::same(&e, &lazy.e) && !w.starts_with("question") { b.add("lazy: another state", || format!("{w} {}", at())); break; }
        if e.state().turn_number > 6 { b.count("boards to the end of the turn", 1); break; }
        b.count(&format!("board questions {:?}", e.state().step), 1);
    }
    if e.unforeseen().questions + e.unforeseen().bad_answers > 0 { b.add("board: unforeseen", || format!("{:?} {seed}", e.unforeseen())); }
}

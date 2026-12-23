//! Antikythera side of the differential tester (README.md one folder up). Follows phase_play: plays the same options from the same
//! positions, all choices, and writes what differs.   aky-play POSITIONS.jsonl LEAD.jsonl DIFF.jsonl THREADS [ID: print that position's edges]
use antikythera_core::card::{AbilityDef, CardPool, CardRef, CardType, CounterKind, Keyword, Subtype, Supertype, TriggerSpec, TurnEvent};
use antikythera_core::decision::{Choice, Decision, DecisionKind, StepResult};
use antikythera_core::engine::{Engine, PlayerSetup, Setup, SetupPermanent};
use antikythera_core::ids::{ObjId, PlayerId};
use antikythera_core::mana::Color;
use antikythera_core::state::{AltCast, Chosen, GameResult, GameState, ObjKind, Target, Zone};
use antikythera_core::turn::Step;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Steps of one edge before it is cut short. Large, so that phase's end positions can be looked for among all of them.
const NODES: usize = 60_000;

#[derive(Deserialize)]
struct Perm {
    name: String,
    #[serde(default)]
    tapped: bool,
    #[serde(default)]
    counters: BTreeMap<String, u32>,
    #[serde(default)]
    attach: Option<[usize; 2]>,
}
#[derive(Deserialize)]
struct Side {
    life: i32,
    hand: Vec<String>,
    graveyard: Vec<String>,
    library: Vec<String>,
    board: Vec<Perm>,
}
#[derive(Deserialize)]
struct Pos {
    id: u64,
    seed: u64,
    active: u8,
    turn: u32,
    players: [Side; 2],
    #[serde(default)]
    mana: Vec<String>,
    #[serde(default)]
    focus: String,
}
type Pairs = Vec<(String, String)>;
#[derive(Deserialize, Default)]
struct Edge {
    label: String,
    #[serde(default)]
    attack: Pairs,
    #[serde(default)]
    block: Pairs,
    #[serde(default)]
    trick: Option<String>,
    leaves: BTreeMap<String, BTreeSet<String>>,
    cut: bool,
    #[serde(default)]
    few: bool,
    problems: BTreeSet<String>,
}
#[derive(Deserialize)]
struct Run {
    kind: String,
    trick: Option<(String, u8)>,
    parent: Option<(usize, usize, String)>,
    options: BTreeMap<String, BTreeSet<String>>,
    edges: Vec<Edge>,
}
#[derive(Deserialize)]
struct Lead {
    id: u64,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    root: String,
    #[serde(default)]
    runs: Vec<Run>,
}

fn hash(seed: u64, s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for b in s.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    h ^= h >> 32;
    h = h.wrapping_mul(0xd6e8_feb8_6659_fd93);
    h ^ (h >> 32)
}

fn counter(k: CounterKind) -> String {
    match k {
        CounterKind::PlusOnePlusOne => "p1p1".into(),
        CounterKind::MinusOneMinusOne => "m1m1".into(),
        k => format!("{k:?}").to_lowercase(),
    }
}

const BASICS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// An object's name; of a split card or Room the first half's, as phase has it.
fn name_of(s: &GameState, id: ObjId) -> &str {
    s.name_of(id).split(" // ").next().unwrap_or("?")
}

/// The name as phase has it: a permanent without a name (face down) has none, a Room those of its unlocked doors.
fn shown(s: &GameState, id: ObjId) -> String {
    match name_of(s, id) {
        "face-down creature" => String::new(),
        _ if s.obj(id).is_some_and(|o| s.pool.get(o.def).doors.is_some()) => s.room_names(id).join(" // "),
        n => n.into(),
    }
}

fn text(s: &GameState, id: ObjId, full: bool) -> String {
    let (Some(o), Some(c)) = (s.obj(id), s.characteristics(id)) else { return "gone".into() };
    let mut t = format!("{}{}", o.controller.0, shown(s, id));
    if o.zone != Zone::Battlefield {
        return format!("{:?}:{}{}", o.zone, o.owner.0, name_of(s, id));
    }
    if o.owner != o.controller {
        t += " owned by other";
    }
    if o.kind == ObjKind::Token {
        t += " token";
    }
    t.push(' ');
    for (k, x) in [(CardType::Artifact, 'A'), (CardType::Creature, 'C'), (CardType::Enchantment, 'E'), (CardType::Land, 'L'), (CardType::Planeswalker, 'P')] {
        if c.types.contains(k) {
            t.push(x);
        }
    }
    t.push(':');
    for (k, x) in [(Color::White, 'W'), (Color::Blue, 'U'), (Color::Black, 'B'), (Color::Red, 'R'), (Color::Green, 'G')] {
        if c.colors.contains(k) {
            t.push(x);
        }
    }
    if c.is_creature() {
        t += &format!(" {}/{}", c.power(), c.toughness());
    }
    if o.tapped && (full || !BASICS.contains(&name_of(s, id))) {
        t += " tapped";
    }
    if o.damage > 0 {
        t += &format!(" damage={}", o.damage);
    }
    let mut n: Vec<String> = o.counters.iter().filter(|(_, n)| *n > 0).map(|(k, n)| format!("{}={n}", counter(*k))).collect();
    n.sort();
    for n in n {
        t += &format!(" {n}");
    }
    if c.is_creature() {
        const SHOWN: [&str; 13] = ["deathtouch", "defender", "doublestrike", "firststrike", "flying", "haste", "hexproof", "indestructible", "lifelink", "menace", "reach", "trample", "vigilance"];
        let k: BTreeSet<String> = c.keywords.iter().map(|k| format!("{k:?}").to_lowercase()).filter(|k| SHOWN.contains(&k.as_str())).collect();
        if !k.is_empty() {
            t += &format!(" [{}]", k.into_iter().collect::<Vec<_>>().join(","));
        }
    }
    if let Chosen::Color(k) = o.chosen {
        t += &format!(" chose {k:?}");
    }
    if let Some(h) = o.attached_to {
        t += &format!(" on {}", s.obj(h).map_or(String::from("gone"), |x| format!("{}{}", x.controller.0, shown(s, h))));
    }
    t
}

fn canon(s: &GameState, c: &Choice) -> String {
    // An option about a trigger or a replacement is only a number.
    let d = format!("{c:?}");
    let mut out = String::with_capacity(d.len());
    let mut rest = d.as_str();
    while let Some(i) = rest.find("ObjId(") {
        out += &rest[..i];
        let tail = &rest[i + 6..];
        let end = tail.find(')').unwrap_or(0);
        let id = ids_in(s).find(|x| format!("{x:?}").as_str() == &rest[i..i + 6 + end + 1]);
        out += &id.map_or("?".into(), |x| {
            // Two equal tokens aren't the same choice if a spell already aims at one of them, an ability is one's own, or one is in combat.
            let aimed = s.stack.iter().filter(|o| s.obj(**o).is_some_and(|o| o.targets.contains(&Target::Object(x)) || o.ability.is_some_and(|a| a.source == x))).count();
            let role = s.combat.as_ref().map_or(String::new(), |c| match c.attackers.iter().find(|a| a.id == x) {
                Some(a) => format!(" attacks {:?}{}{}", a.attacking, a.blocked, a.blockers.len()),
                None => c.attackers.iter().filter(|a| a.blockers.contains(&x)).map(|a| format!(" blocks {:?}", a.id)).collect(),
            });
            // What it wears, by who controls each.
            let mut worn: Vec<u8> = s.battlefield.iter().filter_map(|o| s.obj(*o)).filter(|o| o.attached_to == Some(x)).map(|o| o.controller.0).collect();
            worn.sort_unstable();
            let by = s.stack.iter().filter(|o| s.obj(**o).is_some_and(|o| o.ability.is_some_and(|a| a.source == x))).count();
            format!("{}{role} worn{worn:?}{}", text(s, x, true), if aimed > 0 { format!(" aimed{aimed} by{by}") } else { String::new() })
        });
        rest = &tail[(end + 1).min(tail.len())..];
    }
    out + rest
}
fn ids_in(s: &GameState) -> impl Iterator<Item = ObjId> + '_ {
    s.objects.iter().map(|(i, _)| i)
}

fn names(s: &GameState, ids: &[ObjId]) -> Vec<String> {
    ids.iter().filter(|i| s.obj(**i).is_some_and(|o| o.kind == ObjKind::Card)).map(|i| name_of(s, *i).to_string()).collect()
}
fn sorted(mut v: Vec<String>) -> String {
    v.sort();
    v.join(",")
}
fn is_land(s: &GameState, id: ObjId) -> bool {
    s.characteristics(id).is_some_and(|c| c.is_land())
}

/// Legendary, the subtypes, prowess, protection from colours, ward and whether it is new, for the end positions only.
fn line(s: &GameState, id: ObjId) -> String {
    let Some(c) = s.characteristics(id) else { return String::new() };
    let mut v: Vec<String> = c.subtypes.iter().map(|t| s.pool.subtype_name(*t).to_string()).collect();
    if c.has_subtype(Subtype::ALL_CREATURE_TYPES) || c.is_creature() && c.keywords.contains(Keyword::Changeling) {
        v = vec!["(every creature type)".into()];
    }
    if c.supertypes.contains(Supertype::Legendary) {
        v.push("Legendary".into());
    }
    if c.is_creature() {
        for (k, n) in [(Keyword::Prowess, "~prowess"), (Keyword::ProtectionFromWhite, "~protW"), (Keyword::ProtectionFromBlue, "~protU"), (Keyword::ProtectionFromBlack, "~protB"), (Keyword::ProtectionFromRed, "~protR"), (Keyword::ProtectionFromGreen, "~protG")] {
            if c.keywords.contains(k) {
                v.push(n.into());
            }
        }
        if c.abilities.iter().any(|a| matches!(s.pool.ability(*a), AbilityDef::Triggered(t) if matches!(t.trigger, TriggerSpec::Ward))) {
            v.push("~ward".into());
        }
        if s.obj(id).is_some_and(|o| !o.controlled_since_turn_start) {
            v.push("~new".into());
        }
    }
    if v.is_empty() || BASICS.contains(&name_of(s, id)) && v == [name_of(s, id)] { String::new() } else { format!(" <{}>", sorted(v)) }
}

fn leaf(s: &GameState, over: Option<GameResult>, rng0: u128, mana: &[String]) -> String {
    match over {
        Some(GameResult::Win { winner }) => return format!("over, winner Some({})", winner.0),
        Some(GameResult::Draw) => return "over, winner None".into(),
        None => {}
    }
    let random = s.rng.get_word_pos() != rng0;
    let p = [s.player(PlayerId(0)), s.player(PlayerId(1))];
    let mut out = format!("{} active{} | life0 {} | life1 {}", format!("{:?}", s.step).to_lowercase(), s.active_player.0, p[0].life, p[1].life);
    for (k, x) in p.iter().enumerate() {
        out += &format!(" | hand{k} {} | grave{k} {}", sorted(names(s, &x.hand)), sorted(names(s, &x.graveyard)));
        let mut lib = names(s, &x.library);
        lib.reverse();
        out += &format!(" | lib{k} {} {}", if random { "~" } else { "" }, lib.len());
        let key = if random { sorted(lib.clone()) } else { lib.join(",") };
        out += &format!(" {:04x} {}", hash(0, &key) & 0xffff, if random { String::new() } else { lib.iter().take(3).cloned().collect::<Vec<_>>().join(",") });
    }
    let ex: Vec<ObjId> = p[0].exile.iter().chain(&p[1].exile).copied().collect();
    // "*": someone may play it from there. Its counters (stash).
    let may = |i: ObjId| s.exile_casts.as_ref().is_some_and(|e| e.playable.iter().any(|p| p.card == i)) || s.obj(i).is_some_and(|o| o.alt == AltCast::Foretold);
    let ex: Vec<String> = ex.iter().flat_map(|i| names(s, &[*i]).into_iter().map(|n| n + if may(*i) { "*" } else { "" } + &s.obj(*i).map_or(String::new(), |o| o.counters.iter().filter(|(_, n)| *n > 0).map(|(k, n)| format!(" {}={n}", counter(*k))).collect::<String>()))).collect();
    out += &format!(" | exile {}", sorted(ex));
    let source = |id: ObjId| is_land(s, id) || name_of(s, id) == "Treasure" || mana.iter().any(|m| m == name_of(s, id));
    for k in 0..2 {
        out += &format!(" | mana{k} {}", s.battlefield.iter().filter(|i| s.obj(**i).is_some_and(|o| o.controller.0 == k && !o.tapped) && source(**i)).count());
    }
    // What this turn's effects ask for later: life gained and lost, cards drawn, lands played, spells cast.
    for k in 0..2u8 {
        let n = |e| s.tallied(e, PlayerId(k));
        let casts = s.cast_this_turn.iter().filter(|c| c.caster == PlayerId(k)).count();
        out += &format!(" | turn{k} gained={} lost={} drew={} lands={} casts={casts}", n(TurnEvent::LifeGained), n(TurnEvent::LifeLost), n(TurnEvent::Drew), p[k as usize].lands_played_this_turn);
    }
    let b: Vec<String> = s.battlefield.iter().map(|i| text(s, *i, false) + &line(s, *i)).collect();
    out + " | board " + &board(b)
}

/// Equal permanents once, with how many.
fn board(mut b: Vec<String>) -> String {
    b.sort();
    let mut out: Vec<(String, usize)> = Vec::new();
    for t in b {
        match out.last_mut() {
            Some((l, n)) if *l == t => *n += 1,
            _ => out.push((t, 1)),
        }
    }
    out.into_iter().map(|(t, n)| if n > 1 { format!("{t} x{n}") } else { t }).collect::<Vec<_>>().join("; ")
}

fn step_name(p: Step) -> &'static str {
    match p {
        Step::Untap => "untap",
        Step::Upkeep => "upkeep",
        Step::Draw => "draw",
        Step::PrecombatMain => "main1",
        Step::BeginningOfCombat => "begin",
        Step::DeclareAttackers => "attackers",
        Step::DeclareBlockers => "blockers",
        Step::FirstStrikeDamage | Step::CombatDamage => "damage",
        Step::EndOfCombat => "endcombat",
        Step::PostcombatMain => "main2",
        Step::End => "end",
        Step::Cleanup => "cleanup",
    }
}

fn plays(s: &GameState, d: &Decision) -> BTreeMap<String, Vec<u32>> {
    let mut out: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for (i, c) in d.options.iter().enumerate() {
        let t = format!("{c:?}");
        let (verb, id) = match c {
            Choice::Pass => continue,
            Choice::PlayLand(id) => ("land", *id),
            Choice::Activate { source, ability, .. } => {
                if matches!(s.pool.ability(*ability), AbilityDef::Activated(a) if a.is_mana_ability()) {
                    continue;
                }
                ("activate", *source)
            }
            // The other face of a card that is a land there too (the Pathways).
            Choice::CastFace { card, face } if s.obj(*card).and_then(|o| s.pool.get(o.card).faces.get(*face as usize)).is_some_and(|f| s.pool.get(*f).is_land()) => ("land", *card),
            Choice::Suspend(id) | Choice::Foretell(id) | Choice::Plot(id) | Choice::TurnFaceUp(id) | Choice::Unlock { obj: id, .. } => ("activate", *id),
            _ if t.starts_with("Cast") => {
                let Some(id) = ids_in(s).find(|x| t.contains(&format!("{x:?}"))) else { continue };
                ("cast", id)
            }
            _ => continue,
        };
        let zone = s.obj(id).map_or(Zone::Hand, |o| o.zone);
        let zone = if zone == Zone::Hand || zone == Zone::Battlefield { String::new() } else { format!(" from {zone:?}") };
        out.entry(format!("{verb} {}{zone}", if name_of(s, id) == "face-down creature" { "" } else { name_of(s, id) })).or_default().push(i as u32);
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Resolve,
    Combat,
    Pass,
}
#[derive(Clone, Copy, PartialEq)]
enum Collect {
    No,
    Attack,
    Block,
    Trick,
}
struct Plan<'a> {
    mode: Mode,
    attack: &'a [(String, String)],
    block: &'a [(String, String)],
    trick: Option<(&'a str, u8, Option<&'a str>)>,
    collect: Collect,
    from: u32,
    rng: u128,
    mana: &'a [String],
    wanted: &'a BTreeSet<String>,
}
#[derive(Default)]
struct Out {
    nodes: usize,
    cut: bool,
    leaves: BTreeMap<String, BTreeSet<String>>,
    /// Ways to the same text may differ in what it doesn't show (which card got flashback, which one may be played from exile).
    states: HashMap<String, Vec<Engine>>,
    problems: BTreeSet<String>,
    found: BTreeSet<String>,
    /// How many ways led to the place looked at.
    ways: usize,
}

/// The objects meant by these texts: exact, or one of that name if an effect has changed it since.
fn pick(s: &GameState, ids: &[ObjId], used: &BTreeSet<ObjId>, who: &str) -> Option<ObjId> {
    let name = |t: &str| t.split(':').next().unwrap_or(t).to_string();
    let free = || ids.iter().copied().filter(|i| !used.contains(i));
    // The most words in common (P/T, keywords; counters count for more, against it if only one side has them): a trick or trigger changed one of two of a name. The first of equals.
    let words = |t: &str| t.split([' ', ',', '[', ']']).map(str::to_string).collect::<BTreeSet<String>>();
    let alike = |i: &ObjId| {
        let (a, b) = (words(&text(s, *i, false)), words(who));
        let n = |w: &String| if w.contains('=') { 3 } else { 1 };
        a.intersection(&b).map(n).sum::<i32>() - a.symmetric_difference(&b).filter(|w| w.contains('=')).map(n).sum::<i32>()
    };
    free().find(|i| text(s, *i, false) == who).or_else(|| {
        let mut v: Vec<ObjId> = free().filter(|i| name(&text(s, *i, false)) == name(who)).collect();
        v.sort_by_key(|i| std::cmp::Reverse(alike(i)));
        v.first().copied()
    })
}

fn times(s: &GameState, ids: &[ObjId], out: &mut BTreeSet<String>) {
    let mut n: BTreeMap<String, usize> = BTreeMap::new();
    for id in ids {
        *n.entry(text(s, *id, false)).or_default() += 1;
    }
    out.extend(n.into_iter().filter(|(_, k)| *k > 1).map(|(t, k)| format!("{k} times {t}")));
}

fn attackers(d: &Decision) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = Vec::new();
    for c in &d.options {
        match c {
            Choice::Attackers(x) => v.extend(x),
            Choice::AddAttacker(x) => v.push(*x),
            _ => {}
        }
    }
    v.sort();
    v.dedup();
    v
}
fn blocks(d: &Decision) -> Vec<(ObjId, ObjId)> {
    let mut v: Vec<(ObjId, ObjId)> = Vec::new();
    for c in &d.options {
        match c {
            Choice::Blocks(x) => v.extend(x),
            Choice::AddBlock { blocker, attacker } => v.push((*blocker, *attacker)),
            _ => {}
        }
    }
    v.sort();
    v.dedup();
    v
}

/// Declares exactly this attack. False if the engine doesn't allow it.
fn attack(e: &mut Engine, want: &[(ObjId, String)]) -> bool {
    let mut left: Vec<ObjId> = want.iter().map(|w| w.0).collect();
    loop {
        let StepResult::Decision(d) = e.current().clone() else { return true };
        let i = match d.kind {
            DecisionKind::DeclareAttackers => {
                let whole = d.options.iter().position(|c| matches!(c, Choice::Attackers(v) if v.len() == want.len() && left.iter().all(|x| v.contains(x))));
                whole.or_else(|| {
                    if left.is_empty() { return d.options.iter().position(|c| matches!(c, Choice::Done)) }
                    let i = d.options.iter().position(|c| matches!(c, Choice::AddAttacker(x) if left.contains(x)))?;
                    let Choice::AddAttacker(x) = d.options[i] else { return None };
                    left.retain(|y| *y != x);
                    Some(i)
                })
            }
            DecisionKind::ChooseAttackTarget { attacker } => {
                let at = want.iter().find(|w| w.0 == attacker).map_or("", |w| w.1.as_str());
                d.options.iter().position(|c| match c {
                    Choice::AttackTarget(Target::Player(p)) => at == format!("player{}", p.0) || at == "player",
                    Choice::AttackTarget(Target::Object(o)) => at == name_of(e.state(), *o),
                    _ => false,
                })
            }
            _ => return true,
        };
        let Some(i) = i else { return false };
        if e.step(i as u32).is_err() {
            return false;
        }
    }
}

fn block(e: &mut Engine, want: &[(ObjId, ObjId)]) -> bool {
    let mut left = want.to_vec();
    while let StepResult::Decision(d) = e.current().clone() {
        if d.kind != DecisionKind::DeclareBlockers {
            return true;
        }
        let whole = d.options.iter().position(|c| matches!(c, Choice::Blocks(v) if v.len() == want.len() && want.iter().all(|x| v.contains(x))));
        let i = whole.or_else(|| {
            if left.is_empty() { return d.options.iter().position(|c| matches!(c, Choice::Done)) }
            let i = d.options.iter().position(|c| matches!(c, Choice::AddBlock { blocker, attacker } if left.contains(&(*blocker, *attacker))))?;
            let Choice::AddBlock { blocker, attacker } = d.options[i] else { return None };
            left.retain(|y| *y != (blocker, attacker));
            Some(i)
        });
        let Some(i) = i else { return false };
        if e.step(i as u32).is_err() {
            return false;
        }
    }
    true
}

fn walk(p: &Plan, w: &mut Out, mut e: Engine, mut done: bool, kinds: &BTreeSet<String>, depth: usize) {
    let mut kinds = kinds.clone();
    loop {
        w.nodes += 1;
        if w.nodes > NODES || depth > 60 {
            w.cut = true;
            return;
        }
        let d = match e.current() {
            StepResult::Over(r) => {
                w.leaves.entry(leaf(e.state(), Some(*r), p.rng, p.mana)).or_default().extend(kinds);
                return;
            }
            StepResult::Decision(d) => d.clone(),
        };
        let s = e.state();
        let empty = s.stack.is_empty();
        let options: Vec<u32> = match &d.kind {
            DecisionKind::PriorityAction => {
                if let Some((step, who, label)) = p.trick
                    && !done
                    && d.player.0 == who
                    && if step == "stack" { !empty } else { empty && step_name(s.step) == step }
                {
                    // In a later turn after a shuffle: what was drawn differs between the engines.
                    if p.mode == Mode::Pass && s.rng.get_word_pos() != p.rng {
                        return;
                    }
                    w.ways += 1;
                    let mut options = plays(s, &d);
                    let Some(label) = label else {
                        w.found.extend(options.into_keys());
                        return;
                    };
                    done = true;
                    let Some(o) = options.remove(label) else {
                        w.problems.insert(format!("not offered: {label}"));
                        return;
                    };
                    kinds.insert("trick".into());
                    for o in o {
                        branch(p, w, &e, o, done, &kinds, depth);
                    }
                    return;
                }
                let end = s.step != Step::Cleanup && match p.mode {
                    Mode::Resolve => empty,
                    Mode::Combat => empty && (s.turn_number != p.from || matches!(s.step, Step::PostcombatMain | Step::End)),
                    Mode::Pass => empty && s.turn_number != p.from && s.step == Step::PrecombatMain,
                };
                if end {
                    let l = leaf(s, None, p.rng, p.mana);
                    if p.wanted.contains(&l) && w.states.get(&l).is_none_or(|v| v.len() < SAME_TEXT) {
                        w.states.entry(l.clone()).or_default().push(e.clone());
                    }
                    w.leaves.entry(l).or_default().extend(kinds);
                    return;
                }
                vec![d.options.iter().position(|c| matches!(c, Choice::Pass)).unwrap_or(0) as u32]
            }
            DecisionKind::DeclareAttackers => {
                let ids = attackers(&d);
                if p.collect == Collect::Attack {
                    w.ways += 1;
                    let foe = 1 - s.active_player.0;
                    for id in &ids {
                        w.found.insert(format!("{} > player{foe}", text(s, *id, false)));
                        for pw in s.permanents_of(PlayerId(foe)) {
                            if s.characteristics(pw).is_some_and(|c| c.is_planeswalker()) {
                                w.found.insert(format!("{} > {}", text(s, *id, false), name_of(s, pw)));
                            }
                        }
                    }
                    times(s, &ids, &mut w.found);
                    return;
                }
                let mut used = BTreeSet::new();
                let mut want = Vec::new();
                if p.mode == Mode::Combat {
                    for (a, t) in p.attack {
                        let Some(id) = pick(s, &ids, &used, a) else { continue };
                        used.insert(id);
                        // What it was to attack is gone: it stays at home, as in phase_play.
                        let foe = PlayerId(1 - s.active_player.0);
                        if !t.starts_with("player") && !s.permanents_of(foe).into_iter().any(|o| name_of(s, o) == t.as_str() && s.characteristics(o).is_some_and(|c| c.is_planeswalker())) { continue }
                        want.push((id, t.clone()));
                    }
                }
                let before = e.clone();
                if !attack(&mut e, &want) {
                    if p.mode == Mode::Combat {
                        w.leaves.entry("attack refused".into()).or_default().extend(kinds);
                        return;
                    }
                    // Something must attack: everything attacks the player.
                    e = before;
                    let all: Vec<_> = ids.iter().map(|i| (*i, "player".to_string())).collect();
                    if !attack(&mut e, &all) {
                        w.problems.insert("no attack possible".into());
                        return;
                    }
                }
                continue;
            }
            DecisionKind::DeclareBlockers => {
                let mut pairs = blocks(&d);
                // With many blockers, blocks that must be made ("must be blocked if able") are offered alone first, the others after them.
                let (mut x, mut now) = (e.clone(), d.clone());
                while !now.options.iter().any(|c| matches!(c, Choice::Done | Choice::Blocks(_))) {
                    let Some(i) = now.options.iter().position(|c| matches!(c, Choice::AddBlock { .. })) else { break };
                    if x.step(i as u32).is_err() { break }
                    let StepResult::Decision(n) = x.current().clone() else { break };
                    if n.kind != DecisionKind::DeclareBlockers { break }
                    pairs.extend(blocks(&n));
                    now = n;
                }
                let mut seen = BTreeSet::new();
                pairs.retain(|x| seen.insert(*x));
                pairs.sort();
                let mut ids: Vec<ObjId> = pairs.iter().map(|x| x.0).collect();
                ids.dedup();
                if p.collect == Collect::Block {
                    w.ways += 1;
                    for (b, a) in &pairs {
                        w.found.insert(format!("{} blocks {}", text(s, *b, false), text(s, *a, false)));
                    }
                    times(s, &ids, &mut w.found);
                    return;
                }
                let mut used = BTreeSet::new();
                let mut want = Vec::new();
                if p.mode == Mode::Combat {
                    for (b, a) in p.block {
                        let foes = |b: ObjId| pairs.iter().filter(|x| x.0 == b).map(|x| x.1).collect::<Vec<_>>();
                        let got = pick(s, &ids, &used, b).and_then(|b| pick(s, &foes(b), &BTreeSet::new(), a).map(|a| (b, a)));
                        let Some(got) = got else { continue };
                        used.insert(got.0);
                        want.push(got);
                    }
                }
                if !block(&mut e, &want) {
                    w.leaves.entry("block refused".into()).or_default().extend(kinds);
                    return;
                }
                continue;
            }
            k => {
                kinds.insert(format!("{k:?}").chars().take_while(|c| c.is_alphanumeric()).collect());
                let n = d.options.len();
                // Too many splits: the engine offers one.
                if n == 1 && matches!(&d.options[0], Choice::Division(v) if v.len() > 2) {
                    kinds.insert("OneSplitOffered".into());
                }
                if n > 1 {
                    let mut seen = BTreeSet::new();
                    (0..n as u32).filter(|i| n > 200 || seen.insert(canon(s, &d.options[*i as usize]))).collect()
                } else {
                    vec![0]
                }
            }
        };
        if options.len() == 1 {
            if let Err(x) = e.step(options[0]) {
                w.problems.insert(format!("{x:?}").chars().take(140).collect());
                return;
            }
        } else {
            for o in options {
                branch(p, w, &e, o, done, &kinds, depth);
            }
            return;
        }
    }
}

fn branch(p: &Plan, w: &mut Out, e: &Engine, o: u32, done: bool, kinds: &BTreeSet<String>, depth: usize) {
    if w.nodes > NODES {
        w.cut = true;
        return;
    }
    let mut t = e.clone();
    match t.step(o) {
        Ok(_) => walk(p, w, t, done, kinds, depth + 1),
        Err(x) => {
            w.problems.insert(format!("{x:?}").chars().take(140).collect());
        }
    }
}

/// Phase names a split card or Room by its first half; here that half is a definition of its own, and there is a second whole one, the fused spell.
fn find(pool: &CardPool, n: &str) -> Result<CardRef, String> {
    static WHOLE: std::sync::OnceLock<HashMap<String, CardRef>> = std::sync::OnceLock::new();
    let whole = WHOLE.get_or_init(|| pool.iter().filter_map(|(_, d)| Some((d.name.split_once(" // ")?.0.to_string(), pool.lookup(&d.name)?))).collect());
    let first = n.split(" // ").next().unwrap_or(n);
    pool.lookup(n).filter(|_| !whole.contains_key(n)).or_else(|| whole.get(first).copied()).or_else(|| pool.lookup(first)).ok_or(format!("no card {n}"))
}

fn build(pool: &Arc<CardPool>, p: &Pos) -> Result<Engine, String> {
    let list = |v: &[String], rev: bool| -> Result<Vec<CardRef>, String> {
        let mut v: Vec<CardRef> = v.iter().map(|n| find(pool, n)).collect::<Result<_, _>>()?;
        if rev {
            v.reverse();
        }
        Ok(v)
    };
    let mut players = Vec::new();
    for s in &p.players {
        let mut board = Vec::new();
        for b in &s.board {
            let mut x = SetupPermanent::new(find(pool, &b.name)?);
            x.tapped = b.tapped;
            x.attached_to = b.attach.map(|[k, i]| pool.get(find(pool, &p.players[k].board[i].name).unwrap()).name.clone());
            for (k, n) in &b.counters {
                let k = match k.as_str() {
                    "+1/+1" => CounterKind::PlusOnePlusOne,
                    "loyalty" => CounterKind::Loyalty,
                    "stun" => CounterKind::Stun,
                    k => return Err(format!("counter {k}")),
                };
                x.counters.push((k, *n));
            }
            board.push(x);
        }
        players.push(PlayerSetup { life: s.life, library: list(&s.library, true)?, hand: list(&s.hand, false)?, battlefield: board, graveyard: list(&s.graveyard, false)?, ..Default::default() });
    }
    Ok(Engine::from_setup(pool.clone(), &Setup { players, turn_number: p.turn, active_player: PlayerId(p.active), step: Step::PrecombatMain, seed: p.seed, logging: false, opening_hand: false }))
}

fn explore(plan: &Plan, e: &Engine, first: Option<&[u32]>) -> Out {
    let mut w = Out::default();
    match first {
        None => walk(plan, &mut w, e.clone(), false, &BTreeSet::new(), 0),
        Some(o) => {
            for o in o {
                branch(plan, &mut w, e, *o, false, &BTreeSet::new(), 0);
            }
        }
    }
    w
}

// ---- comparing ----

/// An end position as single facts: "life0 7", "board 1Bear Cub ...".
fn facts(l: &str) -> Vec<&str> {
    let mut v = Vec::new();
    for f in l.split(" | ") {
        if let Some(b) = f.strip_prefix("board ") { v.extend(b.split("; ")) } else { v.push(f) }
    }
    v.sort_unstable();
    v
}
fn minus<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<&'a str> {
    let mut b = b.to_vec();
    a.iter().copied().filter(|x| match b.iter().position(|y| y == x) { Some(i) => { b.swap_remove(i); false } None => true }).collect()
}
/// With hidden things shuffled the order of a library says nothing.
fn blur(l: &str) -> String {
    l.split(" | ").map(|f| if f.starts_with("lib") { let n = f.split_whitespace().find(|x| x.parse::<u32>().is_ok()).unwrap_or(""); format!("{} ~ {n}", &f[..4]) } else { f.to_string() }).collect::<Vec<_>>().join(" | ")
}

/// Without which mana sources are tapped, if one makes more than one mana or is more than a basic land.
fn special(f: &str, mana: &[String]) -> bool {
    f.split_once(' ').is_some_and(|_| { let t = f[1..].split(':').next().unwrap_or(""); mana.iter().any(|m| t.starts_with(m.as_str())) || t.starts_with("Treasure") || t.contains('L') && t.split(' ').next_back().is_some_and(|x| x.contains('L')) && !BASICS.iter().any(|b| t.starts_with(b)) })
}
fn has_special(l: &str, mana: &[String]) -> bool {
    l.split(" | board ").nth(1).unwrap_or("").split("; ").any(|f| special(f, mana))
}
fn unpaid(l: &str, mana: &[String], any: bool) -> String {
    if !any { return l.to_string() }
    let mut v: Vec<String> = Vec::new();
    let mut field: Vec<String> = Vec::new();
    for f in l.split(" | ") {
        if let Some(b) = f.strip_prefix("board ") {
            for t in b.split("; ") {
                let (t, n) = t.rsplit_once(" x").and_then(|(t, n)| Some((t, n.parse::<usize>().ok()?))).unwrap_or((t, 1));
                field.extend(std::iter::repeat_n(if special(t, mana) { let t = t.replace(" tapped", ""); if t[1..].starts_with("Paradise Druid") { t.replace(" [hexproof]", "") } else { t } } else { t.to_string() }, n));
            }
        } else if !f.starts_with("mana") {
            v.push(f.to_string());
        }
    }
    v.join(" | ") + " | board " + &board(field)
}
/// `unpaid`, but with how many sources are untapped.
fn paid(l: &str, mana: &[String]) -> String {
    let m: Vec<&str> = l.split(" | ").filter(|f| f.starts_with("mana")).collect();
    format!("{} | {}", unpaid(l, mana, true), m.join(" | "))
}
/// Sources of more than one mana, or a card that takes a tapped or an untapped one away: how many are tapped depends on which.
const MANY: [&str; 6] = ["Paradise Druid", "Giada, Font of Hope", "Mischievous Pup", "Soulstone Sanctuary", "Bloom Tender", "Elvish Archdruid"];
/// Without the cards a shuffle may have changed.
fn undrawn(l: &str) -> String {
    l.split(" | ").filter(|f| !["hand", "lib", "grave", "exile"].iter().any(|k| f.starts_with(k))).collect::<Vec<_>>().join(" | ")
}
/// As `undrawn`, but with how many cards are in each zone (a comma without a space parts names).
fn counted(l: &str) -> String {
    l.split(" | ").map(|f| {
        if f.starts_with("lib") { let n = f.split_whitespace().find(|x| x.parse::<u32>().is_ok()).unwrap_or(""); return format!("{} {n}", &f[..4]); }
        if !["hand", "grave", "exile"].iter().any(|k| f.starts_with(k)) { return f.to_string() }
        let (k, v) = f.split_once(' ').unwrap_or((f, ""));
        if v.is_empty() { return format!("{k} #0") }
        let b = v.as_bytes();
        let n = 1 + (0..b.len()).filter(|i| b[*i] == b',' && b.get(i + 1) != Some(&b' ')).count();
        format!("{k} #{n}")
    }).collect::<Vec<_>>().join(" | ")
}
/// The two most alike of what only one has: for reading.
fn nearest(a: &BTreeMap<String, BTreeSet<String>>, p: &BTreeMap<String, BTreeSet<String>>) -> serde_json::Value {
    let oa: Vec<&String> = a.keys().filter(|l| !p.contains_key(*l)).collect();
    let op: Vec<&String> = p.keys().filter(|l| !a.contains_key(*l)).collect();
    let (na, np) = (oa.len(), op.len());
    let fa: Vec<&String> = if oa.is_empty() { a.keys().collect() } else { oa };
    let fp: Vec<&String> = if op.is_empty() { p.keys().collect() } else { op };
    let mut best: Option<(usize, Vec<&str>, Vec<&str>)> = None;
    for x in fa.iter().take(60) { for y in fp.iter().take(60) {
        let (x, y) = (facts(x), facts(y));
        let (i, j) = (minus(&x, &y), minus(&y, &x));
        if best.as_ref().is_none_or(|b| i.len() + j.len() < b.0) { best = Some((i.len() + j.len(), i, j)); }
    }}
    let (_, i, j) = best.unwrap_or_default();
    serde_json::json!({"a": i, "p": j, "na": na, "np": np, "common": a.len() - na, "kinds": []})
}

/// Kinds of choice where phase lists only some of the legal ones, on purpose.
const FEWER: [&str; 9] = ["AssignCombatDamage", "Divide", "Surveil", "Scry", "OrderTriggers", "ChooseX", "Discard", "ChooseReplacement", "Edict"];

type Diff = serde_json::Value;

/// States with the same text tried as the start of a later stage: the one that agrees best with phase counts.
const SAME_TEXT: usize = 12;

/// Later stages followed, and those that couldn't be because their start differs (mostly by which lands paid).
static LATER: AtomicUsize = AtomicUsize::new(0);
static LOST: AtomicUsize = AtomicUsize::new(0);

fn compare_edge(lead: &Edge, w: &Out, mana: &[String], uniform: bool, base: &serde_json::Value, out: &mut Vec<Diff>) {
    let mut push = |what: &str, extra: serde_json::Value| {
        let mut v = base.clone();
        v["what"] = what.into();
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        out.push(v);
    };
    let odd: Vec<&String> = lead.problems.iter().filter(|p| !p.starts_with("not offered")).collect();
    if !odd.is_empty() {
        push("phase problem", serde_json::json!({"p": odd}));
    }
    // On some ways the one who wanted to do it is gone.
    let gone = |v: &BTreeSet<String>| v.iter().all(|p| p.starts_with("not offered"));
    if !gone(&w.problems) || w.leaves.is_empty() && !w.problems.is_empty() && !lead.leaves.is_empty() {
        push(if w.cut { "search cut short in A" } else { "aky problem" }, serde_json::json!({"a": w.problems, "kinds": []}));
        return;
    }
    let random = lead.leaves.keys().chain(w.leaves.keys()).any(|l| l.contains(" ~ "));
    let side = |m: &BTreeMap<String, BTreeSet<String>>| -> BTreeMap<String, BTreeSet<String>> { m.iter().map(|(l, k)| (if random { blur(l) } else { l.clone() }, k.clone())).collect() };
    let (mut a, mut p) = (side(&w.leaves), side(&lead.leaves));
    // Which mana sources were tapped, and what a shuffle put on top, are not rulings: without them if they differ.
    let blurred = |m: &BTreeMap<String, BTreeSet<String>>, f: &dyn Fn(&str) -> String| -> BTreeMap<String, BTreeSet<String>> { m.iter().map(|(l, k)| (f(l), k.clone())).collect() };
    let same = |a: &BTreeMap<String, BTreeSet<String>>, p: &BTreeMap<String, BTreeSet<String>>| a.keys().eq(p.keys());
    let mut aside = None;
    if !same(&a, &p) {
        let any = a.keys().chain(p.keys()).any(|l| has_special(l, mana));
        let (x, y) = (blurred(&a, &|l| unpaid(l, mana, any)), blurred(&p, &|l| unpaid(l, mana, any)));
        if x.keys().ne(a.keys()) || y.keys().ne(p.keys()) {
            (a, p) = (x, y);
            aside = Some("payment only");
        }
        if random && !uniform && !same(&a, &p) {
            let (x, y) = (blurred(&a, &undrawn), blurred(&p, &undrawn));
            if same(&x, &y) || lead.cut && y.keys().all(|l| x.contains_key(l)) || w.cut && x.keys().all(|l| y.contains_key(l)) {
                let (x, y) = (blurred(&a, &counted), blurred(&p, &counted));
                let ok = same(&x, &y) || lead.cut && y.keys().all(|l| x.contains_key(l)) || w.cut && x.keys().all(|l| y.contains_key(l));
                let u = if lead.cut { " cut" } else { "" };
                if ok { push(&format!("random cards only{u}"), nearest(&a, &p)); } else {
                    push(&format!("random cards only counts{u}"), nearest(&x, &y));
                }
                return;
            }
            // What was drawn or found may lead elsewhere. Libraries of one card (a third of the positions) say what this can't.
            if !uniform {
                let (x, y) = (blurred(&a, &counted), blurred(&p, &counted));
                push("random, not compared", nearest(&x, &y));
                return;
            }
        }
    }
    if let (Some(what), true) = (aside, same(&a, &p)) {
        // Which source paid is no ruling, but how much was paid is: with sources of one mana each, as many are left untapped.
        if !w.cut && !lead.cut && !random && !w.leaves.keys().chain(lead.leaves.keys()).any(|l| MANY.iter().any(|m| l.contains(m))) {
            let (x, y) = (blurred(&w.leaves, &|l| paid(l, mana)), blurred(&lead.leaves, &|l| paid(l, mana)));
            let (da, dp): (Vec<_>, Vec<_>) = (x.keys().filter(|l| !y.contains_key(*l)).collect(), y.keys().filter(|l| !x.contains_key(*l)).collect());
            if !da.is_empty() || !dp.is_empty() {
                let m = |v: &[&String]| v.iter().take(3).map(|l| l.split(" | ").filter(|f| f.starts_with("mana")).collect::<Vec<_>>().join(" ")).collect::<BTreeSet<_>>();
                push("paid amount differs", serde_json::json!({"a": m(&da), "p": m(&dp), "kinds": []}));
                return;
            }
        }
        let many = !w.leaves.keys().chain(lead.leaves.keys()).all(|l| !MANY.iter().any(|m| l.contains(m)));
        let (x, y) = (blurred(&w.leaves, &|l| paid(l, mana)), blurred(&lead.leaves, &|l| paid(l, mana)));
        if many && !w.cut && !lead.cut && !random && !same(&x, &y) { push("payment many", nearest(&x, &y)); return; }
        push(what, nearest(&w.leaves, &lead.leaves));
        return;
    }
    let mut only_a: Vec<&String> = a.keys().filter(|l| !p.contains_key(*l)).collect();
    let mut only_p: Vec<&String> = p.keys().filter(|l| !a.contains_key(*l)).collect();
    if only_a.is_empty() && only_p.is_empty() {
        return;
    }
    let common = a.len() - only_a.len();
    if lead.cut || !odd.is_empty() {
        // phase saw only a part: what only Antikythera has means nothing.
        if common > 0 || only_p.is_empty() { only_a.clear() }
    }
    if w.cut {
        if common > 0 || only_a.is_empty() { only_p.clear() }
    }
    if only_a.is_empty() && only_p.is_empty() {
        return;
    }
    let kinds: BTreeSet<&String> = only_a.iter().flat_map(|l| &a[*l]).chain(only_p.iter().flat_map(|l| &p[*l])).collect();
    // The two most alike, one from each side (from all of the other side if only one has more).
    let fa: Vec<&String> = if only_a.is_empty() { a.keys().collect() } else { only_a.clone() };
    let fp: Vec<&String> = if only_p.is_empty() { p.keys().collect() } else { only_p.clone() };
    let mut best: Option<(usize, Vec<&str>, Vec<&str>)> = None;
    for x in fa.iter().take(60) {
        for y in fp.iter().take(60) {
            let (x, y) = (facts(x), facts(y));
            let (i, j) = (minus(&x, &y), minus(&y, &x));
            if best.as_ref().is_none_or(|b| i.len() + j.len() < b.0) {
                best = Some((i.len() + j.len(), i, j));
            }
        }
    }
    let (_, da, dp) = best.unwrap_or_default();
    // The same event in both is one thing that differs; the rest of the signature is which facts.
    let mut sig: BTreeSet<String> = BTreeSet::new();
    for f in da.iter().chain(&dp) {
        let word = f.split(' ').next().unwrap_or("");
        sig.insert(if ["life", "hand", "grave", "lib", "exile", "mana", "over", "attack", "block", "turn", "precombatmain", "postcombatmain"].iter().any(|k| word.starts_with(k)) { word.trim_end_matches(['0', '1', ',']).into() } else { "board".into() });
    }
    let what = match (only_a.is_empty(), only_p.is_empty()) {
        _ if kinds.iter().any(|k| *k == "OneSplitOffered") => "damage split, A offers one",
        (_, false) if w.cut => "search cut short in A",
        (false, true) => {
            let fewer = only_a.iter().all(|l| a[*l].iter().any(|k| FEWER.contains(&k.as_str()) && (k != "AssignCombatDamage" || lead.few)));
            if fewer { "only in A, a choice phase lists in part" } else { "only in A" }
        }
        (true, false) => "only in P",
        _ => if common > 0 { "both differ" } else { "both differ, none shared" },
    };
    push(what, serde_json::json!({"a": da, "p": dp, "sig": sig, "na": only_a.len(), "np": only_p.len(), "common": common, "kinds": kinds, "random": random, "cut": [w.cut, lead.cut]}));
}

/// `ways`: how many ways led there in Antikythera. With several, creatures have changed differently and phase may have taken fewer ways:
/// then only names are compared, and only what phase alone has counts.
fn compare_options(name: &str, a: &BTreeSet<String>, p: &BTreeSet<String>, ways: usize, base: &serde_json::Value, out: &mut Vec<Diff>) {
    let short = |v: &BTreeSet<String>| -> BTreeSet<String> {
        v.iter().filter(|x| !x.contains(" times ")).map(|x| x.split(" blocks ").map(|y| y.split(':').next().unwrap_or(y)).collect::<Vec<_>>().join(" blocks ")).collect()
    };
    let (a2, p2);
    let (a, p) = if ways > 1 { a2 = short(a); p2 = short(p); (&a2, &p2) } else { (a, p) };
    if a == p || ways > 1 && p.is_subset(a) {
        return;
    }
    let mut v = base.clone();
    let (x, y): (Vec<_>, Vec<_>) = (a.difference(p).collect(), p.difference(a).collect());
    v["what"] = match (x.is_empty(), y.is_empty()) { (false, true) => "option only in A", (true, false) => "option only in P", _ => "options differ" }.into();
    v["label"] = name.into();
    v["a"] = serde_json::json!(x);
    v["p"] = serde_json::json!(y);
    out.push(v);
}

fn one(pool: &Arc<CardPool>, p: &Pos, lead: &Lead, show: bool) -> Vec<Diff> {
    let mut out = Vec::new();
    let top = serde_json::json!({"id": p.id, "focus": p.focus});
    let fail = |what: &str, e: &str| { let mut v = top.clone(); v["what"] = what.into(); v["label"] = "position".into(); v["a"] = serde_json::json!([e]); vec![v] };
    if let Some(e) = &lead.error {
        return fail("phase error", e);
    }
    let e = match build(pool, p) {
        Ok(e) => e,
        Err(e) => return fail("aky error", &e),
    };
    let rng = e.state().rng.get_word_pos();
    let over = match e.current() { StepResult::Over(r) => Some(*r), StepResult::Decision(_) => None };
    let root = leaf(e.state(), over, rng, &p.mana);
    if root != lead.root {
        let (x, y) = (facts(&root), facts(&lead.root));
        let mut v = top.clone();
        v["what"] = "start differs".into();
        v["label"] = "position".into();
        v["a"] = serde_json::json!(minus(&x, &y));
        v["p"] = serde_json::json!(minus(&y, &x));
        return vec![v];
    }
    let uniform = p.players.iter().all(|s| s.library.windows(2).all(|w| w[0] == w[1]));
    let mut have: HashMap<(usize, usize, String), Vec<Engine>> = HashMap::new();
    let (mut later, mut lost) = (0, 0);
    for (ri, r) in lead.runs.iter().enumerate() {
        let starts = match &r.parent {
            None => vec![e.clone()],
            Some(k) => match have.get(k) {
                Some(e) => { later += 1; e.clone() }
                // Its start is an end position that differs, already told.
                None => { lost += 1; continue }
            },
        };
        let mut best: Option<(usize, Vec<Diff>, Vec<((usize, usize, String), Vec<Engine>)>)> = None;
        for start in starts {
        let mut told: Vec<Diff> = Vec::new();
        let mut ends = Vec::new();
        let StepResult::Decision(d) = start.current().clone() else { continue };
        let s = start.state();
        let rng = s.rng.get_word_pos();
        let other = 1 - s.active_player.0;
        let base = { let mut v = top.clone(); v["run"] = ri.into(); v["kind"] = r.kind.clone().into(); v };
        let none = BTreeSet::new();
        let mode = match r.kind.as_str() { "combat" => Mode::Combat, "pass" => Mode::Pass, _ => Mode::Resolve };
        macro_rules! plan {
            ($attack:expr, $block:expr, $trick:expr, $collect:expr, $wanted:expr) => {
                &Plan { mode, attack: $attack, block: $block, trick: $trick, collect: $collect, from: s.turn_number, rng, mana: &p.mana, wanted: $wanted }
            };
        }
        let mine = plays(s, &d);
        for (name, theirs) in &r.options {
            let of = |n: &str| r.edges.iter().find(|x| x.label == n);
            // A search cut short hasn't seen every option.
            let mut cut = false;
            let mut found = |w: Out| { cut = w.cut; (w.found, w.ways) };
            let (got, ways) = if name == "plays" {
                (mine.keys().cloned().collect(), 1)
            } else if name == "attackers" {
                found(explore(plan!(&[], &[], None, Collect::Attack, &none), &start, None))
            } else if let Some(n) = name.strip_prefix("blocks after ") {
                let Some(x) = of(n) else { continue };
                found(explore(plan!(&x.attack, &[], None, Collect::Block, &none), &start, None))
            } else if let Some(n) = name.strip_prefix("answers to ") {
                let Some(o) = mine.get(n) else { continue };
                found(explore(plan!(&[], &[], Some(("stack", other, None)), Collect::Trick, &none), &start, Some(o)))
            } else {
                let Some((step, who)) = &r.trick else { continue };
                let none_ = Edge::default();
                let x = match name.split_once(" after ") { Some((_, n)) => match of(n) { Some(x) => x, None => continue }, None => &none_ };
                found(explore(plan!(&x.attack, &x.block, Some((step, *who, None)), Collect::Trick, &none), &start, None))
            };
            if !cut {
                compare_options(name, &got, theirs, ways, &base, &mut told);
            }
        }
        for (ei, x) in r.edges.iter().enumerate() {
            let wanted: BTreeSet<String> = lead.runs.iter().filter_map(|r| r.parent.as_ref()).filter(|k| k.0 == ri && k.1 == ei).map(|k| k.2.clone()).collect();
            let label = x.label.split(" / ").next().unwrap_or("");
            let w = match r.kind.as_str() {
                "play" | "respond" => {
                    let Some(o) = mine.get(label) else { continue };
                    let trick = x.trick.as_deref().map(|t| ("stack", other, Some(t)));
                    explore(plan!(&[], &[], trick, Collect::No, &wanted), &start, Some(o))
                }
                _ => {
                    let trick = match (&r.trick, x.trick.as_deref()) { (Some((step, who)), Some(t)) => Some((step.as_str(), *who, Some(t))), _ => None };
                    explore(plan!(&x.attack, &x.block, trick, Collect::No, &wanted), &start, None)
                }
            };
            if show {
                println!("== run {ri} {} edge {ei}: {} (A {} nodes{}, {:?}; P{}, {:?})", r.kind, x.label, w.nodes, if w.cut { ", cut" } else { "" }, w.problems, if x.cut { " cut" } else { "" }, x.problems);
                for (l, k) in &w.leaves {
                    println!("  {} {l}  {k:?}", if x.leaves.contains_key(l) { "both" } else { "A   " });
                }
                for (l, k) in x.leaves.iter().filter(|l| !w.leaves.contains_key(l.0)) {
                    println!("  P    {l}  {k:?}");
                }
            }
            let mut b = base.clone();
            b["label"] = x.label.clone().into();
            compare_edge(x, &w, &p.mana, uniform, &b, &mut told);
            for (l, s) in w.states {
                ends.push(((ri, ei, l), s));
            }
        }
        let n = told.iter().filter(|d| !matches!(d["what"].as_str(), Some("payment only" | "random cards only" | "random, not compared"))).count();
        if best.as_ref().is_none_or(|b| n < b.0) {
            best = Some((n, told, ends));
        }
        if n == 0 { break }
        }
        if let Some((_, told, ends)) = best {
            out.extend(told);
            have.extend(ends);
        }
    }
    LATER.fetch_add(later, Ordering::Relaxed);
    LOST.fetch_add(lost, Ordering::Relaxed);
    out
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let show: Option<u64> = a.get(4).and_then(|x| x.parse().ok());
    if show.is_none() {
        std::panic::set_hook(Box::new(|_| {}));
    }
    let list: Vec<Pos> = std::fs::read_to_string(&a[0]).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let leads: HashMap<u64, Lead> = std::fs::read_to_string(&a[1]).unwrap().lines().map(|l| serde_json::from_str::<Lead>(l).unwrap()).map(|l| (l.id, l)).collect();
    let t0 = std::time::Instant::now();
    let pool = Arc::new(antikythera_dsl::builtin_pool());
    let t1 = std::time::Instant::now();
    let out = Mutex::new(std::io::BufWriter::new(std::fs::File::create(&a[2]).unwrap()));
    let next = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..a[3].parse::<usize>().unwrap() {
            std::thread::Builder::new().stack_size(512 << 20).spawn_scoped(sc, || loop {
                let Some(p) = list.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                if show.is_some_and(|i| i != p.id) {
                    continue;
                }
                let Some(lead) = leads.get(&p.id) else { continue };
                let v = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(&pool, p, lead, show.is_some()))).unwrap_or_else(|e| {
                    let m = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_string())).unwrap_or_default();
                    vec![serde_json::json!({"id": p.id, "focus": p.focus, "what": "aky panic", "label": "position", "a": [m]})]
                });
                let mut o = out.lock().unwrap();
                for v in v {
                    writeln!(o, "{v}").unwrap();
                }
            }).unwrap();
        }
    });
    eprintln!("aky: {} positions, cards {:.1} s, play {:.1} s; later stages followed {}, not {}", list.len(), (t1 - t0).as_secs_f64(), t1.elapsed().as_secs_f64(), LATER.load(Ordering::Relaxed), LOST.load(Ordering::Relaxed));
}

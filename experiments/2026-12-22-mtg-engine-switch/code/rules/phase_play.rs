//! Phase side of the differential tester (README.md beside this file). Leads: it picks what is tried, and aky-play follows it.
//! Built as an example of mtg-ai (copied to mtg/ai/examples).   phase_play POSITIONS.jsonl OUT.jsonl THREADS
use engine::ai_support::legal_actions;
use engine::game::combat::AttackTarget;
use engine::game::engine::{apply, apply_as_current_for_simulation};
use engine::game::object_reads::Reader;
use engine::types::actions::{DebugAction, GameAction, MulliganChoice};
use engine::types::card_type::CoreType;
use engine::types::counter::CounterType;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::keywords::Keyword;
use engine::types::mana::ManaColor;
use engine::types::phase::Phase;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use mtg_room::cards::{CardPool, DataPaths};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Steps of one edge (one play with all its choices) before it is cut short, and options tried at one choice.
const NODES: usize = 400;
const WIDTH: usize = 14;
/// Splits of an attacker's damage tried; if there are more, only the one phase lists.
const SPLITS: usize = 40;

#[derive(Deserialize, Clone)]
struct Perm {
    name: String,
    #[serde(default)]
    tapped: bool,
    #[serde(default)]
    counters: BTreeMap<String, i32>,
    #[serde(default)]
    attach: Option<[usize; 2]>,
}
#[derive(Deserialize, Clone)]
struct Side {
    life: i32,
    hand: Vec<String>,
    graveyard: Vec<String>,
    library: Vec<String>,
    board: Vec<Perm>,
}
#[derive(Deserialize, Clone)]
struct Stage {
    kind: String,
    /// (step, player): that player also uses each instant-speed option he has then.
    #[serde(default)]
    trick: Option<(String, u8)>,
    /// Only this edge (shrink.py: the way to one difference).
    #[serde(default)]
    only: Option<Only>,
}
#[derive(Deserialize, Clone)]
struct Only {
    #[serde(default)]
    play: String,
    #[serde(default)]
    attack: Vec<(String, String)>,
    #[serde(default)]
    block: Vec<(String, String)>,
    #[serde(default)]
    trick: Option<String>,
}
#[derive(Deserialize, Clone)]
struct Pos {
    id: u64,
    seed: u64,
    active: u8,
    turn: u32,
    players: [Side; 2],
    stages: Vec<Stage>,
    /// Cards with a mana ability, for "mana0" and "mana1".
    #[serde(default)]
    mana: Vec<String>,
    #[serde(default = "two")]
    keep: usize,
}
fn two() -> usize {
    2
}

#[derive(Serialize, Clone, Default)]
struct Edge {
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    attack: Option<Vec<(String, String)>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    block: Option<Vec<(String, String)>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trick: Option<String>,
    leaves: BTreeMap<String, BTreeSet<String>>,
    cut: bool,
    /// Of a damage split only phase's own choice was tried.
    few: bool,
    problems: BTreeSet<String>,
}
#[derive(Serialize)]
struct Run {
    stage: usize,
    kind: String,
    trick: Option<(String, u8)>,
    parent: Option<(usize, usize, String)>,
    from: String,
    options: BTreeMap<String, Vec<String>>,
    edges: Vec<Edge>,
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

fn is(o: &engine::game::game_object::GameObject, t: CoreType) -> bool {
    o.card_types.core_types.contains(&t)
}

const BASICS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// One permanent: everything both engines keep and that shows. `full` false leaves out whether a basic land is tapped (counted apart, since the engines pick lands themselves).
fn text(s: &GameState, id: ObjectId, full: bool) -> String {
    let Some(o) = s.objects.get(&id) else { return "gone".into() };
    let mut t = format!("{}{}", o.controller.0, o.name);
    if o.zone != Zone::Battlefield {
        return format!("{:?}:{}{}", o.zone, o.owner.0, o.name);
    }
    if o.owner != o.controller {
        t += " owned by other";
    }
    if o.is_token {
        t += " token";
    }
    t.push(' ');
    for (k, c) in [(CoreType::Artifact, 'A'), (CoreType::Creature, 'C'), (CoreType::Enchantment, 'E'), (CoreType::Land, 'L'), (CoreType::Planeswalker, 'P')] {
        if is(o, k) {
            t.push(c);
        }
    }
    t.push(':');
    for (k, c) in [(ManaColor::White, 'W'), (ManaColor::Blue, 'U'), (ManaColor::Black, 'B'), (ManaColor::Red, 'R'), (ManaColor::Green, 'G')] {
        if o.color.contains(&k) {
            t.push(c);
        }
    }
    if is(o, CoreType::Creature) {
        t += &format!(" {}/{}", o.power(Reader::Outside).unwrap_or(0), o.toughness(Reader::Outside).unwrap_or(0));
    }
    if o.tapped && (full || !BASICS.contains(&o.name.as_str())) {
        t += " tapped";
    }
    if o.damage_marked(Reader::Outside) > 0 {
        t += &format!(" damage={}", o.damage_marked(Reader::Outside));
    }
    let mut c: Vec<String> = o.counters(Reader::Outside).iter().filter(|(_, n)| **n > 0).map(|(k, n)| format!("{}={n}", k.as_str().to_lowercase().replace(' ', ""))).collect();
    c.sort();
    for c in c {
        t += &format!(" {c}");
    }
    if is(o, CoreType::Creature) {
        let mut k: BTreeSet<&str> = BTreeSet::new();
        for (w, n) in [(Keyword::Deathtouch, "deathtouch"), (Keyword::Defender, "defender"), (Keyword::DoubleStrike, "doublestrike"), (Keyword::FirstStrike, "firststrike"), (Keyword::Flying, "flying"), (Keyword::Haste, "haste"), (Keyword::Hexproof, "hexproof"), (Keyword::Indestructible, "indestructible"), (Keyword::Lifelink, "lifelink"), (Keyword::Menace, "menace"), (Keyword::Reach, "reach"), (Keyword::Trample, "trample"), (Keyword::Vigilance, "vigilance")] {
            if o.has_keyword(&w) {
                k.insert(n);
            }
        }
        if !k.is_empty() {
            t += &format!(" [{}]", k.into_iter().collect::<Vec<_>>().join(","));
        }
    }
    for c in &o.chosen_attributes {
        if let engine::types::ability::ChosenAttribute::Color(k) = c {
            t += &format!(" chose {k:?}");
        }
    }
    if let Some(engine::types::object_data::AttachTarget::Object(h)) = o.attached_to {
        t += &format!(" on {}", s.objects.get(&h).map_or(String::from("gone"), |h| format!("{}{}", h.controller.0, h.name)));
    }
    t
}

/// Replaces "ObjectId(7)" by what object 7 is, so that equal options have equal text.
/// `busy`: what is going on (the question, stack, combat). Two equal tokens aren't the same choice if a spell aims at one of them.
fn canon(s: &GameState, a: &GameAction, busy: &str) -> String {
    let d = format!("{a:?}");
    let mut out = String::with_capacity(d.len());
    let mut rest = d.as_str();
    while let Some(i) = rest.find("ObjectId(") {
        out += &rest[..i];
        let tail = &rest[i + 9..];
        let end = tail.find(')').unwrap_or(0);
        out += &tail[..end].parse::<u64>().map_or("?".into(), |n| {
            let mut worn: Vec<u8> = s.battlefield.iter().filter_map(|o| s.objects.get(o)).filter(|o| matches!(o.attached_to, Some(engine::types::object_data::AttachTarget::Object(h)) if h == ObjectId(n))).map(|o| o.controller.0).collect();
            worn.sort_unstable();
            // Whom it blocks: two equal blockers of different attackers aren't the same choice.
            let role = s.combat.as_ref().and_then(|c| c.blocker_to_attacker.get(&ObjectId(n))).map_or(String::new(), |a| format!(" blocks {:?}", a.iter().map(|x| x.0).collect::<Vec<_>>()));
            format!("{}{role} worn{worn:?} in{}", text(s, ObjectId(n), true), busy.matches(&format!("ObjectId({n})")).count())
        });
        rest = &tail[(end + 1).min(tail.len())..];
    }
    out + rest
}

fn names(s: &GameState, ids: impl Iterator<Item = ObjectId>) -> Vec<String> {
    ids.filter_map(|i| s.objects.get(&i)).filter(|o| !o.is_token).map(|o| o.name.clone()).collect()
}
fn sorted(mut v: Vec<String>) -> String {
    v.sort();
    v.join(",")
}

/// Permanents the engines tap for mana by themselves; how many are untapped is counted, not which.
fn mana_source(o: &engine::game::game_object::GameObject, mana: &[String]) -> bool {
    is(o, CoreType::Land) || o.name == "Treasure" || mana.contains(&o.name)
}

/// Legendary, the subtypes, prowess, protection from colours, ward and whether it is new, for the end positions only.
fn line(o: &engine::game::game_object::GameObject) -> String {
    let mut v: Vec<String> = o.card_types.subtypes.to_vec();
    if v.len() > 100 {
        v = vec!["(every creature type)".into()];
    }
    v.extend(o.card_types.supertypes.iter().map(|t| format!("{t:?}")).filter(|t| t == "Legendary"));
    if is(o, CoreType::Creature) {
        let k: BTreeSet<String> = o.keywords.iter().map(|k| format!("{k:?}")).collect();
        for (d, n) in [("Prowess", "~prowess"), ("Protection(Color(White))", "~protW"), ("Protection(Color(Blue))", "~protU"), ("Protection(Color(Black))", "~protB"), ("Protection(Color(Red))", "~protR"), ("Protection(Color(Green))", "~protG")] {
            if k.contains(d) {
                v.push(n.into());
            }
        }
        if k.iter().any(|k| k.starts_with("Ward")) {
            v.push("~ward".into());
        }
        if o.summoning_sick {
            v.push("~new".into());
        }
    }
    if v.is_empty() || BASICS.contains(&o.name.as_str()) && v == [o.name.as_str()] { String::new() } else { format!(" <{}>", sorted(v)) }
}

fn leaf(s: &GameState, rng0: u128, mana: &[String]) -> String {
    if let WaitingFor::GameOver { winner } = &s.waiting_for {
        return format!("over, winner {:?}", winner.map(|p| p.0));
    }
    let random = s.rng.get_word_pos() != rng0;
    let mut out = format!("{} active{} | life0 {} | life1 {}", format!("{:?}", s.phase).to_lowercase(), s.active_player.0, s.players[0].life, s.players[1].life);
    for p in 0..2 {
        out += &format!(" | hand{p} {} | grave{p} {}", sorted(names(s, s.players[p].hand.iter().copied())), sorted(names(s, s.players[p].graveyard.iter().copied())));
        let lib = names(s, s.players[p].library.iter().copied());
        out += &format!(" | lib{p} {} {}", if random { "~" } else { "" }, lib.len());
        let key = if random { sorted(lib.clone()) } else { lib.join(",") };
        out += &format!(" {:04x} {}", hash(0, &key) & 0xffff, if random { String::new() } else { lib.iter().take(3).cloned().collect::<Vec<_>>().join(",") });
    }
    // "*": someone may play it from there. Its counters (stash).
    let ex = s.objects.values().filter(|o| o.zone == Zone::Exile).flat_map(|o| {
        let c: String = o.counters(Reader::Outside).iter().filter(|(_, n)| **n > 0).map(|(k, n)| format!(" {}={n}", k.as_str().to_lowercase().replace(' ', ""))).collect();
        names(s, std::iter::once(o.id)).into_iter().map(move |n| format!("{n}{}{c}", if o.casting_permissions.is_empty() { "" } else { "*" }))
    });
    out += &format!(" | exile {}", sorted(ex.collect()));
    let field: Vec<&_> = s.objects.values().filter(|o| o.zone == Zone::Battlefield && !o.is_emblem).collect();
    for p in 0..2 {
        out += &format!(" | mana{p} {}", field.iter().filter(|o| o.controller.0 == p && !o.tapped && mana_source(o, mana)).count());
    }
    // What this turn's effects ask for later: life gained and lost, cards drawn, lands played, spells cast.
    for (p, x) in s.players.iter().enumerate() {
        let casts = s.spells_cast_this_turn_by_player.get(&PlayerId(p as u8)).map_or(0, |v| v.len());
        out += &format!(" | turn{p} gained={} lost={} drew={} lands={} casts={casts}", x.life_gained_this_turn, x.life_lost_this_turn, x.cards_drawn_this_turn, x.lands_played_this_turn);
    }
    let b: Vec<String> = field.iter().map(|o| text(s, o.id, false) + &line(o)).collect();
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

fn step_name(p: Phase) -> &'static str {
    match p {
        Phase::Untap => "untap",
        Phase::Upkeep => "upkeep",
        Phase::Draw => "draw",
        Phase::PreCombatMain => "main1",
        Phase::BeginCombat => "begin",
        Phase::DeclareAttackers => "attackers",
        Phase::DeclareBlockers => "blockers",
        Phase::CombatDamage => "damage",
        Phase::EndCombat => "endcombat",
        Phase::PostCombatMain => "main2",
        Phase::End => "end",
        Phase::Cleanup => "cleanup",
    }
}

/// What the player with priority can do, by label. Mana abilities are left out by legal_actions.
fn plays(s: &GameState) -> BTreeMap<String, Vec<GameAction>> {
    let mut out: BTreeMap<String, Vec<GameAction>> = BTreeMap::new();
    for a in legal_actions(s) {
        let d = format!("{a:?}");
        let verb = match &a {
            GameAction::PassPriority => continue,
            GameAction::PlayLand { .. } => "land",
            _ if d.starts_with("Cast") => "cast",
            _ => "activate",
        };
        let Some(id) = d.find("ObjectId(").and_then(|i| d[i + 9..].split(')').next()).and_then(|n| n.parse::<u64>().ok()) else { continue };
        let Some(o) = s.objects.get(&ObjectId(id)) else { continue };
        let zone = if o.zone == Zone::Hand || o.zone == Zone::Battlefield { String::new() } else { format!(" from {:?}", o.zone) };
        out.entry(format!("{verb} {}{zone}", o.name)).or_default().push(a);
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
    seed: u64,
    mana: &'a [String],
}
#[derive(Default)]
struct Out {
    nodes: usize,
    cut: bool,
    few: bool,
    leaves: BTreeMap<String, BTreeSet<String>>,
    states: HashMap<String, GameState>,
    problems: BTreeSet<String>,
    found: BTreeSet<String>,
    /// What was found on the first way there; another way may have changed the creatures.
    first: Option<BTreeSet<String>>,
    reached: bool,
}
impl Out {
    fn reach(&mut self) {
        self.reached = true;
    }
    fn end(&mut self) {
        self.first.get_or_insert(self.found.clone());
    }
}

/// The object meant by this text: exact, or one of that name if an effect has changed it since.
fn pick(s: &GameState, ids: &[ObjectId], used: &BTreeSet<ObjectId>, who: &str) -> Option<ObjectId> {
    let name = |t: &str| t.split(':').next().unwrap_or(t).to_string();
    let free = || ids.iter().copied().filter(|i| !used.contains(i));
    // The most words in common (P/T, keywords; counters count for more, against it if only one side has them): a trick or trigger changed one of two of a name. The first of equals.
    let words = |t: &str| t.split([' ', ',', '[', ']']).map(str::to_string).collect::<BTreeSet<String>>();
    let alike = |i: &ObjectId| {
        let (a, b) = (words(&text(s, *i, false)), words(who));
        let n = |w: &String| if w.contains('=') { 3 } else { 1 };
        a.intersection(&b).map(n).sum::<i32>() - a.symmetric_difference(&b).filter(|w| w.contains('=')).map(n).sum::<i32>()
    };
    free().find(|i| text(s, *i, false) == who).or_else(|| {
        let mut v: Vec<ObjectId> = free().filter(|i| name(&text(s, *i, false)) == name(who)).collect();
        v.sort_by_key(|i| std::cmp::Reverse(alike(i)));
        v.first().copied()
    })
}

fn declare(s: &GameState, want: &[(String, String)], ids: &[ObjectId], targets: impl Fn(ObjectId) -> Vec<(String, AttackTarget)>) -> Vec<(ObjectId, AttackTarget)> {
    let mut used = BTreeSet::new();
    let mut out = Vec::new();
    for (who, at) in want {
        let Some(id) = pick(s, ids, &used, who) else { continue };
        used.insert(id);
        let Some(t) = targets(id).into_iter().find(|(l, _)| l == at) else { continue };
        out.push((id, t.1));
    }
    out
}

fn attack_targets(s: &GameState, id: ObjectId) -> Vec<(String, AttackTarget)> {
    let WaitingFor::DeclareAttackers { valid_attack_targets, valid_attack_targets_by_attacker, .. } = &s.waiting_for else { return vec![] };
    let v = match valid_attack_targets_by_attacker {
        Some(m) => m.get(&id).cloned().unwrap_or_default(),
        None => valid_attack_targets.clone(),
    };
    v.into_iter()
        .map(|t| {
            let l = match &t {
                AttackTarget::Player(p) => format!("player{}", p.0),
                AttackTarget::Planeswalker(o) | AttackTarget::Battle(o) => s.objects.get(o).map_or("gone".into(), |o| o.name.clone()),
            };
            (l, t)
        })
        .collect()
}

/// Every split of an attacker's combat damage (phase lists only "lethal first", but takes any legal one). CR 510.1c, 702.19b.
/// None: too many, or attacking a planeswalker with trample over it.
fn splits(s: &GameState) -> Option<Vec<GameAction>> {
    let WaitingFor::AssignCombatDamage { attacker_id, total_damage, blockers, assignment_modes, trample, .. } = &s.waiting_for else { return None };
    let there = s.combat.as_ref().and_then(|c| c.attackers.iter().find(|i| i.object_id == *attacker_id)).is_some_and(|i| i.resolve_damage_target(s, false).is_some());
    if assignment_modes.len() > 1 || matches!(trample, Some(engine::game::combat::TrampleKind::OverPlaneswalkers)) {
        return None;
    }
    let slots = blockers.len() + usize::from(trample.is_some() && there);
    let mut all: Vec<Vec<u32>> = vec![vec![]];
    for i in 0..slots {
        let mut next = Vec::new();
        for v in &all {
            let left = total_damage - v.iter().sum::<u32>();
            for n in if i + 1 == slots { left..=left } else { 0..=left } {
                next.push(v.iter().copied().chain([n]).collect());
            }
        }
        all = next;
        if all.len() > 2000 {
            return None;
        }
    }
    all.retain(|v| v.len() == blockers.len() || v[blockers.len()] == 0 || blockers.iter().zip(v).all(|(b, n)| *n >= b.lethal_minimum));
    if all.is_empty() || all.len() > SPLITS {
        return None;
    }
    Some(all.into_iter().map(|v| GameAction::AssignCombatDamage {
        mode: engine::types::game_state::CombatDamageAssignmentMode::Normal,
        assignments: blockers.iter().zip(&v).map(|(b, n)| (b.blocker_id, *n)).collect(),
        trample_damage: v.get(blockers.len()).copied().unwrap_or(0),
        controller_damage: 0,
    }).collect())
}

fn walk(p: &Plan, w: &mut Out, mut s: GameState, mut done: bool, kinds: &BTreeSet<String>, depth: usize) {
    let mut kinds = kinds.clone();
    loop {
        w.nodes += 1;
        if w.nodes > NODES || depth > 24 {
            w.cut = true;
            return;
        }
        let empty = s.stack.is_empty();
        let next: Vec<GameAction> = match &s.waiting_for {
            WaitingFor::GameOver { .. } => {
                w.leaves.entry(leaf(&s, p.rng, p.mana)).or_default().extend(kinds);
                return;
            }
            WaitingFor::Priority { player } => {
                if let Some((step, who, label)) = p.trick {
                    if !done && player.0 == who && if step == "stack" { !empty } else { empty && step_name(s.phase) == step } {
                        // In a later turn after a shuffle: what was drawn differs between the engines.
                        if p.mode == Mode::Pass && s.rng.get_word_pos() != p.rng {
                            return;
                        }
                        let mut options = plays(&s);
                        let Some(label) = label else {
                            w.reach();
                            w.found.extend(options.into_keys());
                            w.end();
                            return;
                        };
                        done = true;
                        let Some(a) = options.remove(label) else {
                            w.problems.insert(format!("not offered: {label}"));
                            return;
                        };
                        kinds.insert("trick".into());
                        for a in a {
                            branch(p, w, &s, a, done, &kinds, depth);
                        }
                        return;
                    }
                }
                let end = s.phase != Phase::Cleanup && match p.mode {
                    Mode::Resolve => empty,
                    Mode::Combat => empty && (s.turn_number != p.from || matches!(s.phase, Phase::PostCombatMain | Phase::End)),
                    Mode::Pass => empty && s.turn_number != p.from && s.phase == Phase::PreCombatMain,
                };
                if end {
                    let l = leaf(&s, p.rng, p.mana);
                    w.leaves.entry(l.clone()).or_default().extend(kinds);
                    w.states.entry(l).or_insert(s);
                    return;
                }
                vec![GameAction::PassPriority]
            }
            WaitingFor::DeclareAttackers { valid_attacker_ids, .. } => {
                if p.collect == Collect::Attack {
                    w.reach();
                    for id in valid_attacker_ids {
                        for (t, _) in attack_targets(&s, *id) {
                            w.found.insert(format!("{} > {t}", text(&s, *id, false)));
                        }
                    }
                    // How many of each, for equal creatures.
                    let mut n: BTreeMap<String, usize> = BTreeMap::new();
                    for id in valid_attacker_ids {
                        *n.entry(text(&s, *id, false)).or_default() += 1;
                    }
                    w.found.extend(n.into_iter().filter(|(_, k)| *k > 1).map(|(t, k)| format!("{k} times {t}")));
                    w.end();
                    return;
                }
                let want = if p.mode == Mode::Combat { p.attack } else { &[] };
                let attacks = declare(&s, want, valid_attacker_ids, |id| attack_targets(&s, id));
                let mut t = s.clone();
                match apply_as_current_for_simulation(&mut t, GameAction::DeclareAttackers { attacks, bands: vec![] }) {
                    Ok(_) => {
                        s = t;
                        continue;
                    }
                    Err(_) if p.mode == Mode::Combat => {
                        w.leaves.entry("attack refused".into()).or_default().extend(kinds);
                        return;
                    }
                    // Something must attack: everything attacks the player.
                    Err(_) => {
                        let attacks = valid_attacker_ids.iter().filter_map(|id| attack_targets(&s, *id).into_iter().find(|(l, _)| l.starts_with("player")).map(|t| (*id, t.1))).collect();
                        vec![GameAction::DeclareAttackers { attacks, bands: vec![] }]
                    }
                }
            }
            WaitingFor::DeclareBlockers { valid_blocker_ids, valid_block_targets, block_requirements, .. } => {
                // Not a pair if the attacker needs more blockers than there are.
                let enough = |a: &ObjectId| block_requirements.get(a).is_none_or(|r| valid_blocker_ids.iter().filter(|b| valid_block_targets.get(b).is_some_and(|v| v.contains(a))).count() >= r.count as usize);
                let targets = |b: &ObjectId| -> Vec<ObjectId> { valid_block_targets.get(b).into_iter().flatten().copied().filter(|a| enough(a)).collect() };
                if p.collect == Collect::Block {
                    w.reach();
                    for b in valid_blocker_ids {
                        for a in targets(b) {
                            w.found.insert(format!("{} blocks {}", text(&s, *b, false), text(&s, a, false)));
                        }
                    }
                    let mut n: BTreeMap<String, usize> = BTreeMap::new();
                    for id in valid_blocker_ids {
                        *n.entry(text(&s, *id, false)).or_default() += 1;
                    }
                    w.found.extend(n.into_iter().filter(|(_, k)| *k > 1).map(|(t, k)| format!("{k} times {t}")));
                    w.end();
                    return;
                }
                let mut used = BTreeSet::new();
                let mut assignments = Vec::new();
                if p.mode == Mode::Combat {
                    for (b, a) in p.block {
                        let got = pick(&s, valid_blocker_ids, &used, b).and_then(|b| pick(&s, &targets(&b), &BTreeSet::new(), a).map(|a| (b, a)));
                        // Gone meanwhile (an effect on the way): the rest still blocks.
                        let Some(got) = got else { continue };
                        used.insert(got.0);
                        assignments.push(got);
                    }
                }
                let mut t = s.clone();
                match apply_as_current_for_simulation(&mut t, GameAction::DeclareBlockers { assignments }) {
                    Ok(_) => {
                        s = t;
                        continue;
                    }
                    Err(_) => {
                        w.leaves.entry("block refused".into()).or_default().extend(kinds);
                        return;
                    }
                }
            }
            x => {
                let d = format!("{x:?}");
                kinds.insert(d.chars().take_while(|c| c.is_alphanumeric()).collect());
                let mut seen = BTreeSet::new();
                let mut a: Vec<(u64, GameAction)> = Vec::new();
                let all = splits(&s);
                let busy = format!("{d}{:?}{:?}", s.stack, s.combat);
                let width = if all.is_some() { SPLITS } else { WIDTH };
                w.few |= all.is_none() && matches!(s.waiting_for, WaitingFor::AssignCombatDamage { .. });
                for x in all.unwrap_or_else(|| legal_actions(&s)) {
                    if matches!(x, GameAction::CancelCast) {
                        continue;
                    }
                    let c = canon(&s, &x, &busy);
                    let h = hash(p.seed, &c);
                    if seen.insert(c) {
                        a.push((h, x));
                    }
                }
                if a.is_empty() {
                    w.problems.insert(format!("no answer at {:.60}", d));
                    return;
                }
                if matches!(s.waiting_for, WaitingFor::ManaPayment { .. }) {
                    a.truncate(1);
                }
                if a.len() > width {
                    a.sort_by_key(|x| x.0);
                    a.truncate(width);
                    w.cut = true;
                }
                a.into_iter().map(|x| x.1).collect()
            }
        };
        if next.len() == 1 {
            let a = next.into_iter().next().unwrap();
            if let Err(e) = apply_as_current_for_simulation(&mut s, a) {
                w.problems.insert(format!("refused: {e:?}").chars().take(140).collect());
                return;
            }
        } else {
            for a in next {
                branch(p, w, &s, a, done, &kinds, depth);
            }
            return;
        }
    }
}

fn branch(p: &Plan, w: &mut Out, s: &GameState, a: GameAction, done: bool, kinds: &BTreeSet<String>, depth: usize) {
    if w.nodes > NODES {
        w.cut = true;
        return;
    }
    let mut t = s.clone();
    match apply_as_current_for_simulation(&mut t, a) {
        Ok(_) => walk(p, w, t, done, kinds, depth + 1),
        Err(e) => {
            w.problems.insert(format!("refused: {e:?}").chars().take(140).collect());
        }
    }
}

fn debug(s: &mut GameState, a: DebugAction) -> Result<(), String> {
    s.debug_mode = true;
    let r = apply(s, PlayerId(0), GameAction::Debug(a));
    s.debug_mode = false;
    r.map(|_| ()).map_err(|e| format!("setup: {e:?}"))
}

fn build(cards: &CardPool, p: &Pos) -> Result<GameState, String> {
    let deck = |x: &Side| -> Vec<String> { x.hand.iter().chain(x.board.iter().map(|b| &b.name)).chain(&x.graveyard).chain(&x.library).cloned().collect() };
    let decks = [deck(&p.players[0]), deck(&p.players[1])];
    let mut s = mtg_room::game::start(cards, [&decks[0][..], &decks[1][..]], p.seed);
    for _ in 0..100 {
        if matches!(s.waiting_for, WaitingFor::Priority { .. }) && s.phase == Phase::PreCombatMain {
            break;
        }
        let acts = legal_actions(&s);
        let pick = acts
            .iter()
            .find(|a| matches!(a, GameAction::ChooseStartingPlayer { player } if player.0 == p.active))
            .or_else(|| acts.iter().find(|a| matches!(a, GameAction::MulliganDecision { choice: MulliganChoice::Keep })))
            .or_else(|| acts.iter().find(|a| matches!(a, GameAction::PassPriority)))
            .or(acts.first())
            .cloned();
        let Some(pick) = pick else {
            let players = std::collections::HashSet::from([PlayerId(0), PlayerId(1)]);
            let mut rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(p.seed);
            if phase_ai::contest::settle_headless_contest(&mut s, &players, &mut rng) {
                continue;
            }
            return Err("setup: stuck".into());
        };
        apply_as_current_for_simulation(&mut s, pick).map_err(|e| format!("setup: {e:?}"))?;
    }
    if !matches!(s.waiting_for, WaitingFor::Priority { .. }) {
        return Err("setup: no main phase".into());
    }
    s.active_player = PlayerId(p.active);
    s.priority_player = PlayerId(p.active);
    s.waiting_for = WaitingFor::Priority { player: PlayerId(p.active) };
    s.turn_number = p.turn;
    let mut placed: [Vec<ObjectId>; 2] = [vec![], vec![]];
    for k in 0..2 {
        let me = PlayerId(k as u8);
        let side = &p.players[k];
        let mut free: Vec<ObjectId> = s.objects.values().filter(|o| o.owner == me && matches!(o.zone, Zone::Hand | Zone::Library)).map(|o| o.id).collect();
        free.sort();
        // "Front // Back" is kept under its front name.
        let mut take = |s: &GameState, n: &str| -> Result<ObjectId, String> {
            let i = free.iter().position(|i| { let o = &s.objects[i].name; o == n || n.starts_with(&format!("{o} //")) }).ok_or(format!("setup: no {n}"))?;
            Ok(free.remove(i))
        };
        let mut to = Vec::new();
        for b in &side.board {
            let id = take(&s, &b.name)?;
            to.push((id, Zone::Battlefield));
            placed[k].push(id);
        }
        for n in &side.hand {
            to.push((take(&s, n)?, Zone::Hand));
        }
        for n in &side.graveyard {
            to.push((take(&s, n)?, Zone::Graveyard));
        }
        let mut lib = Vec::new();
        for n in &side.library {
            lib.push(take(&s, n)?);
        }
        for id in &lib {
            if s.objects[id].zone != Zone::Library {
                debug(&mut s, DebugAction::MoveToZone { object_id: *id, to_zone: Zone::Library, library_position: None, simulate: false })?;
            }
        }
        for (id, zone) in to {
            if s.objects[&id].zone != zone {
                debug(&mut s, DebugAction::MoveToZone { object_id: id, to_zone: zone, library_position: None, simulate: false })?;
            }
        }
        s.players[k].library = lib.into_iter().collect();
        s.players[k].life = side.life;
    }
    for k in 0..2 {
        for (i, b) in p.players[k].board.iter().enumerate() {
            let id = placed[k][i];
            for (c, n) in &b.counters {
                let counter_type = match c.as_str() {
                    "+1/+1" => CounterType::Plus1Plus1,
                    "stun" => CounterType::Stun,
                    "loyalty" => CounterType::Loyalty,
                    c => CounterType::Generic(c.into()),
                };
                let now = s.objects[&id].counters(Reader::Outside).get(&counter_type).copied().unwrap_or(0) as i32;
                if *n != now {
                    debug(&mut s, DebugAction::ModifyCounters { object_id: id, counter_type, delta: n - now })?;
                }
            }
            if let Some([side, i]) = b.attach {
                // It keeps the timestamp of its place on the board, as in Antikythera.
                let t = s.objects[&id].timestamp;
                debug(&mut s, DebugAction::Attach { object_id: id, target: engine::types::object_data::AttachTarget::Object(placed[side][i]) })?;
                s.objects.get_mut(&id).unwrap().timestamp = t;
            }
            let turn = p.turn;
            let o = s.objects.get_mut(&id).unwrap();
            o.summoning_sick = false;
            o.has_summoning_sickness = false;
            o.tapped = b.tapped;
            o.entered_battlefield_turn = Some(turn.saturating_sub(3));
        }
    }
    // Nothing of the setup happened this turn.
    s.zone_changes_this_turn = Default::default();
    s.battlefield_entries_this_turn = Default::default();
    s.counter_added_this_turn = Default::default();
    s.cards_drawn_this_turn = Default::default();
    s.first_card_drawn_this_turn = Default::default();
    s.object_counter_placement_count_this_turn = Default::default();
    s.object_tap_count_this_turn = Default::default();
    s.lands_played_this_turn = 0;
    s.lands_played_this_turn_by_player = Default::default();
    s.last_zone_changed_ids = Default::default();
    for x in s.players.iter_mut() {
        x.lands_played_this_turn = 0;
        x.descended_this_turn = false;
        x.cards_drawn_this_turn = 0;
        x.cards_drawn_last_turn = 0;
        x.cards_drawn_this_step = 0;
        x.has_drawn_this_turn = false;
        x.life_gained_this_turn = 0;
        x.life_lost_this_turn = 0;
        x.life_lost_last_turn = 0;
        x.turns_taken = p.turn / 2;
    }
    engine::game::layers::mark_layers_full(&mut s);
    engine::game::layers::flush_layers(&mut s);
    Ok(s)
}

struct Work<'a> {
    p: &'a Pos,
    runs: Vec<Run>,
}

fn explore(plan: &Plan, s: &GameState, first: Option<&[GameAction]>) -> Out {
    let mut w = Out::default();
    match first {
        None => walk(plan, &mut w, s.clone(), false, &BTreeSet::new(), 0),
        Some(a) => {
            for a in a {
                branch(plan, &mut w, s, a.clone(), false, &BTreeSet::new(), 0);
            }
        }
    }
    w
}

impl Work<'_> {
    /// One stage from one state. Returns the end states by (edge, text).
    fn run(&mut self, stage: usize, s: &GameState, parent: Option<(usize, usize, String)>) -> Vec<(usize, String, GameState)> {
        let st = self.p.stages[stage].clone();
        let seed = self.p.seed ^ (stage as u64 * 7919);
        let rng = s.rng.get_word_pos();
        let from = leaf(s, rng, &self.p.mana);
        let mut options: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut edges: Vec<Edge> = Vec::new();
        let mut ends = Vec::new();
        let other = 1 - s.active_player.0;
        macro_rules! plan {
            ($mode:expr, $attack:expr, $block:expr, $trick:expr, $collect:expr) => {
                &Plan { mode: $mode, attack: $attack, block: $block, trick: $trick, collect: $collect, from: s.turn_number, rng, seed, mana: &self.p.mana }
            };
        }
        let mut add = |e: Edge, w: Out, edges: &mut Vec<Edge>| {
            let k = edges.len();
            for (l, x) in w.states {
                ends.push((k, l, x));
            }
            edges.push(Edge { leaves: w.leaves, cut: w.cut, few: w.few, problems: w.problems, ..e });
        };
        match st.kind.as_str() {
            "play" => {
                let mut all = plays(s);
                options.insert("plays".into(), all.keys().cloned().collect());
                if let Some(o) = &st.only {
                    all.retain(|k, _| *k == o.play);
                }
                for (label, a) in &all {
                    let w = explore(plan!(Mode::Resolve, &[], &[], None, Collect::No), s, Some(a));
                    add(Edge { label: label.clone(), ..Default::default() }, w, &mut edges);
                }
            }
            "respond" => {
                let all = plays(s);
                options.insert("plays".into(), all.keys().cloned().collect());
                let mut pick: Vec<&String> = all.keys().filter(|k| !k.starts_with("land") && st.only.as_ref().is_none_or(|o| o.play == **k)).collect();
                pick.sort_by_key(|k| hash(seed, k));
                for label in pick.into_iter().take(3) {
                    let w = explore(plan!(Mode::Resolve, &[], &[], Some(("stack", other, None)), Collect::Trick), s, Some(&all[label]));
                    if !w.cut {
                        options.insert(format!("answers to {label}"), w.found.iter().cloned().collect());
                    }
                    let mut t: Vec<String> = w.found.into_iter().filter(|t| st.only.as_ref().is_none_or(|o| o.trick.as_ref() == Some(t))).collect();
                    t.sort_by_key(|k| hash(seed, k));
                    for t in t.into_iter().take(3) {
                        let w = explore(plan!(Mode::Resolve, &[], &[], Some(("stack", other, Some(&t))), Collect::No), s, Some(&all[label]));
                        add(Edge { label: format!("{label} / {t}"), trick: Some(t.clone()), ..Default::default() }, w, &mut edges);
                    }
                }
            }
            "combat" => {
                let w = explore(plan!(Mode::Combat, &[], &[], None, Collect::Attack), s, None);
                options.insert("attackers".into(), w.found.iter().cloned().collect());
                let mut sets: Vec<Vec<(String, String)>> = Vec::new();
                let who = expand(w.first.as_ref().unwrap_or(&w.found), " > ");
                for v in 0..2u64 {
                    let mut set = Vec::new();
                    for (i, (a, ts)) in who.iter().enumerate() {
                        if hash(seed + v, &format!("{a}{i}")) % 100 < if v == 0 { 85 } else { 45 } {
                            set.push((a.clone(), ts[hash(seed + v + 9, &format!("{a}{i}")) as usize % ts.len()].clone()));
                        }
                    }
                    if !set.is_empty() && !sets.contains(&set) {
                        sets.push(set);
                    }
                }
                let short = |t: &str| t.split(':').next().unwrap_or(t).to_string();
                if let Some(o) = &st.only {
                    sets = vec![o.attack.iter().filter(|(a, t)| who.iter().any(|(x, ts)| short(x) == short(a) && ts.contains(t))).cloned().collect()];
                }
                if sets.is_empty() {
                    sets.push(vec![]);
                }
                for (ai, attack) in sets.iter().enumerate() {
                    let name = format!("attack with {}", attack.iter().map(|(a, t)| format!("{a} > {t}")).collect::<Vec<_>>().join(" + "));
                    let w = explore(plan!(Mode::Combat, attack, &[], None, Collect::Block), s, None);
                    if w.reached {
                        options.insert(format!("blocks after {name}"), w.found.iter().cloned().collect());
                    }
                    let who = expand(w.first.as_ref().unwrap_or(&w.found), " blocks ");
                    let mut blocks: Vec<Vec<(String, String)>> = vec![vec![]];
                    for v in 1..3u64 {
                        let mut set = Vec::new();
                        for (i, (b, ts)) in who.iter().enumerate() {
                            if hash(seed + v, &format!("{b}{i}")) % 100 < 80 {
                                let t = if v == 1 { ts.iter().min_by_key(|t| hash(seed, t)).unwrap() } else { &ts[hash(seed + 5, &format!("{b}{i}")) as usize % ts.len()] };
                                set.push((b.clone(), t.clone()));
                            }
                        }
                        if !blocks.contains(&set) {
                            blocks.push(set);
                        }
                    }
                    if let Some(o) = &st.only {
                        blocks = vec![o.block.iter().filter(|(b, a)| who.iter().any(|(x, ts)| short(x) == short(b) && ts.iter().any(|t| short(t) == short(a)))).cloned().collect()];
                    }
                    for (bi, block) in blocks.iter().enumerate() {
                        let name = if block.is_empty() { name.clone() } else { format!("{name} , {}", block.iter().map(|(b, a)| format!("{b} blocks {a}")).collect::<Vec<_>>().join(" + ")) };
                        let e = Edge { label: name.clone(), attack: Some(attack.clone()), block: Some(block.clone()), ..Default::default() };
                        if st.only.as_ref().is_none_or(|o| o.trick.is_none()) {
                            let w = explore(plan!(Mode::Combat, attack, block, None, Collect::No), s, None);
                            add(e.clone(), w, &mut edges);
                        }
                        if let (Some((step, who)), true) = (&st.trick, ai == 0 && bi == blocks.len() - 1) {
                            let w = explore(plan!(Mode::Combat, attack, block, Some((step, *who, None)), Collect::Trick), s, None);
                            if w.reached && !w.cut {
                                options.insert(format!("at {step} after {name}"), w.found.iter().cloned().collect());
                            }
                            let mut t: Vec<String> = w.found.into_iter().filter(|t| st.only.as_ref().is_none_or(|o| o.trick.as_ref() == Some(t))).collect();
                            t.sort_by_key(|k| hash(seed, k));
                            for t in t.into_iter().take(5) {
                                let w = explore(plan!(Mode::Combat, attack, block, Some((step, *who, Some(&t))), Collect::No), s, None);
                                add(Edge { label: format!("{name} , at {step} {t}"), trick: Some(t.clone()), ..e.clone() }, w, &mut edges);
                            }
                        }
                    }
                }
            }
            _ => {
                if st.only.as_ref().is_none_or(|o| o.trick.is_none()) {
                    let w = explore(plan!(Mode::Pass, &[], &[], None, Collect::No), s, None);
                    add(Edge { label: "to the next turn".into(), ..Default::default() }, w, &mut edges);
                }
                if let Some((step, who)) = &st.trick {
                    let w = explore(plan!(Mode::Pass, &[], &[], Some((step, *who, None)), Collect::Trick), s, None);
                    if w.reached && !w.cut {
                        options.insert(format!("at {step}"), w.found.iter().cloned().collect());
                    }
                    let mut t: Vec<String> = w.found.into_iter().filter(|t| st.only.as_ref().is_none_or(|o| o.trick.as_ref() == Some(t))).collect();
                    t.sort_by_key(|k| hash(seed, k));
                    for t in t.into_iter().take(6) {
                        let w = explore(plan!(Mode::Pass, &[], &[], Some((step, *who, Some(&t))), Collect::No), s, None);
                        add(Edge { label: format!("to the next turn, at {step} {t}"), trick: Some(t.clone()), ..Default::default() }, w, &mut edges);
                    }
                }
            }
        }
        self.runs.push(Run { stage, kind: st.kind, trick: st.trick, parent, from, options, edges });
        ends
    }

    fn all(&mut self, s: GameState) {
        let mut states: Vec<(Option<(usize, usize, String)>, GameState)> = vec![(None, s)];
        for stage in 0..self.p.stages.len() {
            let mut ends: Vec<(u64, usize, usize, String, GameState)> = Vec::new();
            for (parent, s) in states {
                let got = self.run(stage, &s, parent);
                let run = self.runs.len() - 1;
                if stage + 1 < self.p.stages.len() {
                    // Not from a shuffled library: the two engines' orders differ.
                    ends.extend(got.into_iter().filter(|(_, l, _)| !l.contains(" ~ ")).map(|(e, l, x)| (hash(self.p.seed + stage as u64, &l), run, e, l, x)));
                }
            }
            ends.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
            ends.dedup_by(|a, b| a.3 == b.3);
            states = ends.into_iter().take(self.p.keep).map(|(_, r, e, l, x)| (Some((r, e, l)), x)).collect();
        }
    }
}

/// From the found "WHO sep TARGET" lines and "N times WHO": each creature with its targets, equal ones repeated.
fn expand(found: &BTreeSet<String>, sep: &str) -> Vec<(String, Vec<String>)> {
    let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut n: BTreeMap<String, usize> = BTreeMap::new();
    for f in found {
        if let Some((a, t)) = f.split_once(sep) {
            m.entry(a.into()).or_default().push(t.into());
        } else if let Some((k, a)) = f.split_once(" times ") {
            n.insert(a.into(), k.parse().unwrap_or(1));
        }
    }
    m.into_iter().flat_map(|(a, t)| { let k = n.get(&a).copied().unwrap_or(1); std::iter::repeat_n((a, t), k) }).collect()
}

fn one(cards: &CardPool, p: &Pos) -> serde_json::Value {
    let s = match build(cards, p) {
        Ok(s) => s,
        Err(e) => return serde_json::json!({"id": p.id, "error": e}),
    };
    let mut w = Work { p, runs: Vec::new() };
    let root = leaf(&s, s.rng.get_word_pos(), &p.mana);
    w.all(s);
    serde_json::json!({"id": p.id, "root": root, "runs": w.runs})
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let a: Vec<String> = std::env::args().skip(1).collect();
    let list: Vec<Pos> = std::fs::read_to_string(&a[0]).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let root = std::path::PathBuf::from(std::env::var("PHASE_ROOT").unwrap_or_else(|_| "mtg/phase.nosync".into()));
    let t0 = std::time::Instant::now();
    let cards = CardPool::load(&DataPaths::under(&root)).unwrap();
    let t1 = std::time::Instant::now();
    let out = Mutex::new(std::io::BufWriter::new(std::fs::File::create(&a[1]).unwrap()));
    let next = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..a[2].parse::<usize>().unwrap() {
            std::thread::Builder::new().stack_size(512 << 20).spawn_scoped(sc, || loop {
                let Some(p) = list.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                let t = std::time::Instant::now();
                let mut v = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(&cards, p))).unwrap_or_else(|e| {
                    let m = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                    serde_json::json!({"id": p.id, "error": format!("panic: {m}")})
                });
                v["ms"] = (t.elapsed().as_micros() as f64 / 1000.0).into();
                writeln!(out.lock().unwrap(), "{v}").unwrap();
            }).unwrap();
        }
    });
    eprintln!("phase: {} positions, cards {:.1} s, play {:.1} s", list.len(), (t1 - t0).as_secs_f64(), t1.elapsed().as_secs_f64());
}

//! `aky-play check truth`: whether what the floor calls certain is so. Every play it forces
//! and every option it bans, in games and on boards made for it, is played out: by chance
//! and, for blocks, in every way there is, in worlds with other hidden cards.
//!
//! - **A win played by force**: the seat goes on as its floor says, the opponent by chance.
//!   It has to win before the turn is over.
//! - **A lethal attack played by force**: every way to block (up to a limit), the damage
//!   split so that most goes through. It has to kill.
//! - **A sure loss, a block or no block that dies**: the seat goes on by chance, the opponent
//!   only passes. If it ever lives the ban is false.
//! - **What does nothing**: the engine's state before and after are compared field by field.
//!   What is another besides the cost is counted by the field's name.
//! - **A choice that does nothing** beside others that do something: which is better hangs on
//!   more than a look-ahead can say (an Equipment stays where it is or goes to a creature
//!   that is tapped), so any such ban is false. What the others do is told (`--tell yes`).
//!
//! It knows nothing of how the floor comes to its verdict: it only plays.

use std::collections::BTreeMap;

use antikythera_core::card::CardType;
use antikythera_core::state::{GameState, ObjKind, Zone as EngineZone};
use mtg_ai::floor::{Verdict, Why};
use mtg_room::puzzle::{Card, Side};
use rand08::rngs::SmallRng;
use rand08::seq::SliceRandom as _;
use rand08::{Rng as _, SeedableRng as _};
use selfplay::game::Game as _;

use super::{against, lookahead, spent, Trouble};
use crate::act::Act;
use crate::cards::cards;
use crate::eng;
use crate::game::AkyGame;
use crate::layer::{Layer, Status};
use crate::support::Position;
use crate::view::{Step, View};
use crate::waiting::Waiting;
use crate::words;

/// Games played on by chance per ban, and worlds per win played by force.
const TRIES: u32 = 60;
const WORLDS: u32 = 12;
/// Ways to block looked at per lethal attack.
const BLOCKS: u32 = 3_000;

/// What was looked at.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Tally {
    pub games: u64,
    pub decisions: u64,
    /// By list and reason: how many were played out, and how many came out false.
    pub tried: BTreeMap<String, (u64, u64)>,
    /// The fields that a play called nothing changed.
    pub changed: BTreeMap<String, u64>,
    /// Wins, attacks or blocks that couldn't be played to the end.
    pub open: BTreeMap<String, u64>,
    pub trouble: BTreeMap<String, u32>,
    #[serde(skip)]
    pub words: Vec<String>,
}

impl Tally {
    pub fn add(&mut self, o: Tally) {
        self.games += o.games;
        self.decisions += o.decisions;
        for (k, (n, bad)) in o.tried {
            let e = self.tried.entry(k).or_default();
            *e = (e.0 + n, e.1 + bad);
        }
        for (mine, theirs) in [(&mut self.changed, o.changed), (&mut self.open, o.open)] {
            theirs.into_iter().for_each(|(k, n)| *mine.entry(k).or_default() += n);
        }
        o.trouble.into_iter().for_each(|(k, n)| *self.trouble.entry(k).or_default() += n);
        self.words.extend(o.words);
    }

    pub fn false_ones(&self) -> u64 {
        self.tried.values().map(|x| x.1).sum()
    }

    fn note(&mut self, what: String, bad: Option<String>) {
        let e = self.tried.entry(what.clone()).or_default();
        *e = (e.0 + 1, e.1 + u64::from(bad.is_some()));
        self.words.extend(bad.map(|b| format!("FALSE {what}: {b}")));
    }
}

/// Something of the opponent's on the stack, or an attack on `me` whose damage may come.
fn danger(v: &View, me: u8) -> bool {
    let fight = matches!(v.step, Step::DeclareAttackers | Step::DeclareBlockers | Step::CombatDamage);
    fight && v.active != me && v.attackers().iter().any(|a| a.at.is_none()) || v.stack.iter().any(|e| e.controller != me)
}

fn apply(g: &mut AkyGame, i: usize) -> bool {
    let id = g.decision().ids[i];
    if id == u16::MAX {
        return false;
    }
    g.apply(id);
    true
}

fn offered(g: &AkyGame) -> Vec<usize> {
    (0..g.decision().ids.len()).filter(|&i| g.decision().ids[i] != u16::MAX).collect()
}

/// The winner, once the game is over.
fn winner(g: &AkyGame) -> Option<u8> {
    let s = g.scores();
    (0..2).find(|&k| s[k as usize] > 0.0)
}

/// Whether `me` is alive after option `i` when it goes on by chance and the opponent only
/// passes. None: the option isn't offered.
fn lives(g: &AkyGame, i: usize, rng: &mut SmallRng) -> Option<bool> {
    let me = g.mover()?;
    let mut w = g.determinize(me, rng);
    w.mover()?;
    let turn = g.decision().view.turn;
    if !apply(&mut w, i) {
        return None;
    }
    let eager = rng.gen_bool(0.7);
    for _ in 0..400 {
        let Some(seat) = w.to_move() else {
            // A game stopped at a limit isn't lost.
            return Some(winner(&w) != Some(1 - me));
        };
        let d = w.decision();
        let v = &d.view;
        if v.turn > turn || v.ask.waiting == Waiting::Priority && v.stack.is_empty() && !danger(v, me) || matches!(v.ask.waiting, Waiting::DeclareAttackers) {
            return Some(true);
        }
        let all = offered(&w);
        let pass = v.options.iter().position(|a| *a == Act::Pass);
        let k = match pass {
            Some(p) if seat != me => p,
            Some(p) if !eager && rng.gen_bool(0.5) => p,
            _ if seat != me && matches!(v.ask.waiting, Waiting::AssignCombatDamage | Waiting::AssignBlockerDamage) => through(v),
            _ => *all.choose(rng).expect("an option"),
        };
        if !apply(&mut w, k) {
            return Some(false);
        }
    }
    Some(true)
}

/// The split that sends most to the player.
fn through(v: &View) -> usize {
    let most = |a: &Act| match a {
        Act::Damage { unblocked: true, .. } => u32::MAX,
        Act::Damage { trample, .. } => *trample,
        _ => 0,
    };
    (0..v.options.len()).rev().max_by_key(|&k| most(&v.options[k])).unwrap_or(0)
}

/// A win played by force: `me` follows its floor, the opponent does anything. `Some`: how it
/// went where it wasn't won.
fn win_holds(g: &AkyGame, i: usize, rng: &mut SmallRng) -> Result<Option<String>, String> {
    let me = g.mover().expect("a decision");
    let mut w = g.determinize(me, rng);
    if w.mover().is_none() {
        return Err("no world".into());
    }
    let turn = g.decision().view.turn;
    let mut said = words::option(w.decision(), i);
    apply(&mut w, i);
    for _ in 0..200 {
        let Some(seat) = w.to_move() else { return Ok((winner(&w) != Some(me)).then_some(said)) };
        if w.decision().view.turn > turn {
            return Ok(Some(said));
        }
        let all = offered(&w);
        let k = if seat == me {
            let v = w.verdict();
            let left: Vec<usize> = v.follow(w.decision().ids.len()).into_iter().filter(|k| all.contains(k)).collect();
            let h = &w.decision().heuristic;
            let pass = w.decision().view.options.iter().position(|a| *a == Act::Pass);
            match (v.forced, pass) {
                (Some(f), _) => f.0,
                // Nothing said: let what is on the stack do its work.
                (None, Some(p)) if left.len() > 1 => p,
                _ => left.iter().copied().max_by(|&a, &b| h[a].total_cmp(&h[b])).unwrap_or(all[0]),
            }
        } else {
            *all.choose(rng).expect("an option")
        };
        said += &format!("; {seat}: {} (life {:?})", words::option(w.decision(), k), w.decision().view.players.iter().map(|p| p.life).collect::<Vec<_>>());
        apply(&mut w, k);
    }
    Err("200 decisions".into())
}

/// Every block against the attack of `g`, in which `me` attacks as its floor plays: the
/// blocks that don't kill, up to one, and how many were looked at.
fn attack_holds(g: &AkyGame, me: u8, left: &mut u32) -> Option<String> {
    let turn = g.decision().view.turn;
    let mut open = vec![(g.clone(), String::new())];
    while let Some((mut w, said)) = open.pop() {
        let mut said = said;
        loop {
            let Some(seat) = w.to_move() else {
                if winner(&w) == Some(me) {
                    break;
                }
                return Some(format!("{said}: not won"));
            };
            let v = w.decision().view.clone();
            if v.turn > turn || matches!(v.step, Step::EndCombat | Step::PostCombatMain | Step::End) {
                return Some(format!("{said}: alive at {}", v.players[1 - me as usize].life));
            }
            let block = w.decision().step.as_ref().is_some_and(|d| d.is_block());
            if block && seat != me {
                if *left == 0 {
                    return None;
                }
                *left -= 1;
                let all = offered(&w);
                for &k in &all[1..] {
                    let mut o = w.clone();
                    let name = words::option(o.decision(), k);
                    apply(&mut o, k);
                    open.push((o, format!("{said}; {name}")));
                }
                apply(&mut w, all[0]);
                continue;
            }
            let step = w.decision().step.is_some();
            let k = match v.options.iter().position(|a| *a == Act::Pass) {
                Some(p) => p,
                None if step => w.verdict().forced.map_or(0, |f| f.0),
                None => through(&v),
            };
            said += &format!(" ({})", words::option(w.decision(), k));
            if !apply(&mut w, k) {
                return Some(format!("{said}: refused"));
            }
        }
    }
    None
}

/// The engine's state in words by field; the objects one by one.
fn fields(s: &GameState) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut split = |at: &str, text: String, skip: &[&str]| {
        let mut name = String::new();
        for l in text.lines() {
            if let Some((n, rest)) = l.strip_prefix("    ").filter(|x| x.starts_with(|c: char| c.is_ascii_lowercase())).and_then(|x| x.split_once(':')) {
                name = n.into();
                if !skip.contains(&n) {
                    out.insert(format!("{at}{n}"), rest.to_string());
                }
            } else if !skip.contains(&name.as_str()) {
                out.entry(format!("{at}{name}")).or_default().push_str(l);
            }
        }
    };
    for (id, o) in s.objects.iter().filter(|(_, o)| o.kind != ObjKind::Ability) {
        let seen = if o.zone == EngineZone::Battlefield { s.characteristics(id) } else { None };
        split(&format!("object {} ", o.serial), format!("{o:#?}"), &["timestamp", "targets"]);
        split(&format!("object {} is ", o.serial), format!("{seen:#?}").replace("Some(\n", "").lines().map(|l| l.strip_prefix("    ").unwrap_or(l)).collect::<Vec<_>>().join("\n"), &[]);
    }
    for (k, p) in s.players.iter().enumerate() {
        split(&format!("player {k} "), format!("{p:#?}"), &["library", "first_spell"]);
    }
    for (k, by) in s.turn_log.tally.iter().enumerate() {
        (0..2).for_each(|p| drop(out.insert(format!("player {p} event {k}"), by[p].to_string())));
    }
    // By serial: a card put back in its place has another number.
    for (k, p) in s.players.iter().enumerate() {
        out.insert(format!("player {k} library"), format!("{:?}", p.library.iter().map(|o| s.objects[*o].serial).collect::<Vec<_>>()));
    }
    // All that is more than bookkeeping (`lookahead/fields.rs`), and what happened this turn.
    macro_rules! list {
        ($($f:ident)*) => { $(out.insert(stringify!($f).to_string(), format!("{:?}", s.$f));)* };
    }
    list! {
        effects delayed_triggers rules player_rules player_grants cast_bans cast_caps name_rules hand_only_casts player_control
        attack_bans block_demands block_bans untargetable no_regen no_combat_damage untap_locks goads exerted pairs saddled crewed encoded phased_out last_phased
        next_spell_less next_spell_free next_uncounterable turn_spell_changes top_grants grave_turn_grants outside_plays search_ban_ignored
        granted_flashback granted_flashback_free granted_graveyard_cast granted_graveyard_play granted_harmonize granted_embalm
        loyalty_any_time loyalty_twice loyalty_again exile_abilities linked_exiles temp_copies emblems epics paradigms trigger_again_links
        extra_turns extra_after_next extra_phases extra_steps unpreventable_extra unpreventable_turn pending_combat_attackers combat_attackers combat
        eot_mana_triggers remembered_exiles chosen_links prepared_spells melded merged turned_face_down restarts end_turn entered_this_turn creatures_entered
        restricted_pool replacements replacing_draw
        attackers_this_turn blockers_this_turn dealt_damage_this_turn damaged_players_this_turn combat_damaged_players_this_turn counters_put_this_turn
        lore_put_this_turn dealt_damage_ever damaged_by_this_turn damaged_by_player_this_turn combat_damaged_creature_this_turn damage_to_players_this_turn
        died_this_turn sacrificed_this_turn prowl_damage mayhem_discarded attacked_this_turn coins_heads battlefield
    }
    out
}

/// The words of a field's name without the numbers.
fn words_of(k: &str) -> Vec<&str> {
    k.split(' ').filter(|w| w.parse::<u64>().is_err()).collect()
}

/// The numbers of a list, sorted.
fn ordered(l: Option<&String>) -> Vec<&str> {
    let mut l: Vec<&str> = l.map_or(Vec::new(), |l| l.split(|c: char| !c.is_ascii_digit()).collect());
    l.sort_unstable();
    l
}

/// What option `i`, which is said to do nothing, changes besides its cost.
fn nothing_holds(g: &AkyGame, i: usize, rng: &mut SmallRng, tally: &mut Tally) -> Option<String> {
    let me = g.mover()?;
    let (world, mv, card) = g.with_layer(|l| {
        let w = l.deal(me, rng.gen()).ok()?;
        let mv = w.options()[i].mv.clone();
        let card = w.options()[i].act.primary().and_then(|id| w.object(eng::shown(&w.engine), id)).and_then(|o| eng::serial(eng::shown(&w.engine), o));
        Some((w, mv, card))
    })?;
    let before = eng::shown(&world.engine).clone();
    let mut l: Layer = world.look_ahead();
    l.take(&mv).ok()?;
    for _ in 0..200 {
        match l.settle(20_000) {
            Status::Ask(_) => {}
            other => return Some(format!("{other:?}")),
        }
        if l.waiting() == Waiting::Priority && l.engine.state().stack.is_empty() {
            break;
        }
        let moves = l.moves();
        let mv = match l.waiting() {
            Waiting::Priority => moves.last()?.clone(),
            Waiting::DeclareAttackers | Waiting::DeclareBlockers => l.complete(&[], &[]).ok()?,
            _ => moves.choose(rng)?.clone(),
        };
        // At priority passing isn't always the last: look for it.
        let mv = if l.waiting() == Waiting::Priority {
            let d = l.engine.current().decision()?;
            let k = d.options.iter().position(|c| *c == antikythera_core::decision::Choice::Pass)?;
            crate::layer::Move::Engine(k as u32)
        } else {
            mv
        };
        l.take(&mv).ok()?;
    }
    let after = l.engine.state();
    let (a, b) = (fields(&before), fields(after));
    let spent = card.map_or("none".to_string(), |c| format!("object {c} "));
    let source = |s: &GameState, serial: &str| {
        let o = s.objects.iter().find(|(_, o)| o.serial.to_string() == serial && o.kind != ObjKind::Ability);
        o.is_some_and(|(id, o)| o.controller.0 == me && o.zone == EngineZone::Battlefield && s.characteristics(id).is_some_and(|c| c.types.contains(CardType::Land) || c.abilities.iter().any(|a| cards().ability(*a).mana_source)))
    };
    // What happened is false only if a card may ask for it, and my own card's end is its cost.
    let cast = g.decision().view.options[i].subject().is_some_and(|s| s.1);
    let at = |s: &GameState| card.and_then(|c| s.objects.iter().find(|(_, o)| o.serial == c)).map(|(_, o)| o.zone);
    let gone = at(&before) != at(after) && matches!(at(after), Some(EngineZone::Graveyard | EngineZone::Exile));
    let used = spent::of_use(&g.decision().view, cast || gone, spent::traces(&before, after, me));
    let mut said = if used { vec!["a card may ask for it".to_string()] } else { Vec::new() };
    for k in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
        let (x, y) = (a.get(k), b.get(k));
        // Put in an order by chance, the same cards are no better known than before.
        let by_chance = words_of(k)[..] == ["player", "library"] && before.rng != after.rng && ordered(x) == ordered(y);
        if x == y || by_chance || k.starts_with(&spent) {
            continue;
        }
        // My mana, and the card gone from my hand to my graveyard.
        let words: Vec<&str> = k.split(' ').collect();
        if words[0] == "object" && words[2] == "tapped" && y.is_some_and(|y| y.contains("true")) && source(&before, words[1]) {
            continue;
        }
        let pool = |s: &GameState| s.players[me as usize].mana_pool.total();
        if *k == format!("player {me} hand") || *k == format!("player {me} graveyard") || *k == format!("player {me} mana_pool") && pool(after) <= pool(&before) {
            continue;
        }
        let name = match words[0] {
            "object" => format!("object {}", words[2..].join(" ")),
            "player" => format!("{} {}", if words[1] == me.to_string() { "my" } else { "their" }, words[2..].join(" ")),
            _ => k.clone(),
        };
        *tally.changed.entry(name.clone()).or_default() += 1;
        // What the engine keeps for itself, and the card used, gone to exile. ("Gain control of
        // it for as long as it is enchanted" of one that isn't does nothing, but the engine
        // takes it for new under its controller: engine-requests.md.)
        if name == "my flashback_in_graveyard" || name == "object controlled_since_turn_start" || name == "my exile" && gone {
            continue;
        }
        if name.contains(" event ") || name.contains("_this_turn") || matches!(name.as_str(), "battlefield" | "dealt_damage_ever") {
            continue;
        }
        let short = |t: Option<&String>| t.map_or("-".into(), |t| t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect::<String>());
        said.push(format!("{name}: {} -> {}", short(x), short(y)));
    }
    (!said.is_empty()).then(|| said.join(" | "))
}

/// Everything certain of verdict `v` at the open decision of `g`.
pub fn examine(g: &AkyGame, v: &Verdict, at: &str, rng: &mut SmallRng, tally: &mut Tally) {
    let d = g.decision();
    let me = g.mover().expect("a decision");
    let name = |i: usize| words::option(d, i);
    let here = |i: usize| {
        let s = &d.view;
        format!("{at}, turn {}, seat {me}, {:?} {}, life {} to {}, their hand {}: {}", s.turn, s.step, s.ask.waiting.name(), s.players[me as usize].life, s.players[1 - me as usize].life, s.players[1 - me as usize].hand, name(i))
    };
    if let Some((i, why)) = v.forced {
        let what = format!("forced {}", why.name());
        let bad = match why {
            Why::Lethal => {
                let mut left = BLOCKS;
                let bad = attack_holds(g, me, &mut left);
                if left == 0 {
                    *tally.open.entry("more blocks than looked at".into()).or_default() += 1;
                }
                bad
            }
            _ => (0..WORLDS).find_map(|_| match win_holds(g, i, rng) {
                Ok(None) => None,
                Ok(Some(how)) => Some(format!("not won: {how}")),
                Err(e) => {
                    *tally.open.entry(e).or_default() += 1;
                    None
                }
            }),
        };
        tally.note(what, bad.map(|b| format!("{}: {b}", here(i))));
        return;
    }
    for &(i, why) in &v.struck {
        let what = format!("struck {}", why.name());
        match why {
            Why::Loses | Why::Survive => {
                let alive = (0..TRIES).any(|_| lives(g, i, rng) == Some(true));
                tally.note(what, alive.then(|| here(i)));
            }
            Why::Nothing if d.view.ask.waiting == Waiting::Priority => {
                let bad = nothing_holds(g, i, rng, tally);
                tally.note(what, bad.map(|b| format!("{}: {b}", here(i))));
            }
            _ => {
                // Which of two choices is better is never certain.
                tally.note(format!("{what} of a choice"), Some(here(i)));
                let mut t = Trouble::default();
                let outs = g.with_layer(|l| {
                    let w = l.deal(me, 1).ok()?;
                    Some((0..d.view.options.len()).map(|k| lookahead::explore(&w, me, &w.options()[k].mv, None, &mut t)).collect::<Vec<_>>())
                });
                let list: Vec<String> = outs.into_iter().flatten().enumerate().map(|(k, o)| format!("{} {}", name(k), o.map_or("?".into(), |o| format!("[{:?} best {:.1} gains {} paid {}]", o.effect, o.best, o.gains, o.paid)))).collect();
                let on = d.view.stack.last().and_then(|e| e.name).map_or("?", |n| n.text);
                tally.words.push(format!("CHOICE {}; on the stack {on}; board {:.1}; {}", here(i), super::rules::board(&d.view), list.join(", ")));
            }
        }
    }
}

/// Plays `g` to its end or for `most` decisions, everything certain examined.
fn play(mut g: AkyGame, at: &str, seed: u64, most: u64) -> Tally {
    let mut rng = SmallRng::seed_from_u64(seed ^ 0x7A07);
    let mut tally = Tally { games: 1, ..Tally::default() };
    let mut trouble = Trouble::default();
    // One seat may play as its floor advises, the other by chance.
    let wise = [rng.gen_bool(0.5), rng.gen_bool(0.5)];
    while let Some(seat) = g.to_move() {
        if tally.decisions >= most {
            break;
        }
        tally.decisions += 1;
        let v = g.verdict_noting(&mut trouble);
        examine(&g, &v, at, &mut rng, &mut tally);
        let all = offered(&g);
        let n = g.decision().ids.len();
        let from = if wise[seat as usize] { v.follow(n) } else { v.allowed(n) };
        let from: Vec<usize> = from.into_iter().filter(|k| all.contains(k)).collect();
        let k = *from.choose(&mut rng).unwrap_or(&all[0]);
        apply(&mut g, k);
    }
    tally.trouble = trouble.seen;
    // A game cut short for a fault elsewhere: told, for whoever mends it.
    for n in g.take_notes().iter().filter(|n| n.contains("\"panic\"") || n.contains("\"refused\"")) {
        *tally.open.entry("games that ended in a panic or a refusal".into()).or_default() += 1;
        tally.words.push(format!("NOTE {at}: {n}"));
    }
    tally
}

/// Creatures of the whole pool with keywords and no rule or ability of their own.
fn plain() -> &'static Vec<String> {
    static PLAIN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    PLAIN.get_or_init(|| {
        let table = cards();
        let creature = |d: &antikythera_core::card::CardDef| {
            let Some(c) = d.printed.as_ref() else { return false };
            c.types.contains(CardType::Creature) && c.toughness > 0 && c.power >= 0 && d.faces.is_empty() && !d.token && c.abilities.iter().all(|a| table.ability(*a) == Default::default()) && !c.keywords.iter().next().is_none()
        };
        let mut all: Vec<String> = table.pool.iter().filter(|(_, d)| creature(d)).map(|(_, d)| d.name.to_string()).collect();
        all.sort();
        all
    })
}

/// A board on which combat goes by the numbers: creatures with keywords alone, nobody with a
/// card in hand, little life.
pub fn bare(seed: u64) -> Position {
    let r = &mut SmallRng::seed_from_u64(seed);
    let mut sides = [Side::default(), Side::default()];
    let mut more = [crate::support::More::default(), crate::support::More::default()];
    for (side, more) in sides.iter_mut().zip(&mut more) {
        side.life = Some(r.gen_range(1..16));
        let creatures: Vec<String> = (0..r.gen_range(1..6)).map(|_| plain().choose(r).expect("cards").clone()).collect();
        for c in &creatures {
            if r.gen_bool(0.15) {
                more.counters.push((c.clone(), "+1/+1".into(), r.gen_range(1..4)));
            }
        }
        side.battlefield = std::iter::once("Plains".to_string()).chain(creatures).map(|name| Card::Full { name, tapped: r.gen_bool(0.1) }).collect();
    }
    let [a, b] = sides;
    let mut p = Position::new(a, b, vec![]);
    (p.name, p.more, p.theirs) = (format!("bare {seed}"), more, r.gen_bool(0.5));
    p
}

/// A crowded board of any cards the engine has, of every set: what the rules read off a card
/// has to hold for those that no format here holds, too.
pub fn wild(seed: u64) -> Position {
    static KINDS: std::sync::OnceLock<[Vec<String>; 3]> = std::sync::OnceLock::new();
    let [creatures, others, all] = KINDS.get_or_init(|| {
        let mut k = [Vec::new(), Vec::new(), Vec::new()];
        for (_, d) in cards().pool.iter().filter(|(_, d)| !d.token) {
            let Some(c) = d.printed.as_ref() else { continue };
            let has = |t| c.types.contains(t);
            if has(CardType::Creature) {
                k[0].push(d.name.to_string());
            } else if has(CardType::Artifact) || has(CardType::Enchantment) || has(CardType::Planeswalker) || has(CardType::Land) {
                k[1].push(d.name.to_string());
            }
            if has(CardType::Creature) || has(CardType::Instant) || has(CardType::Sorcery) || has(CardType::Artifact) || has(CardType::Enchantment) {
                k[2].push(d.name.to_string());
            }
        }
        k.iter_mut().for_each(|l| l.sort());
        k
    });
    let r = &mut SmallRng::seed_from_u64(seed ^ 0x3117D);
    let mut sides = [Side::default(), Side::default()];
    for side in &mut sides {
        let mut some = |from: &[String], n: usize| (0..r.gen_range(0..n)).map(|_| from.choose(r).expect("cards").clone()).collect::<Vec<_>>();
        let (on, more) = (some(creatures, 5), some(others, 5));
        (side.hand, side.graveyard) = (some(all, 6), some(all, 4));
        let lands = ["Plains", "Island", "Swamp", "Mountain", "Forest"].iter().flat_map(|l| [l.to_string(), l.to_string()]);
        side.life = Some(if r.gen_bool(0.7) { r.gen_range(1..9) } else { 20 });
        side.battlefield = lands.chain(on).chain(more).map(|name| Card::Full { name, tapped: r.gen_bool(0.15) }).collect();
        if r.gen_bool(0.3) {
            side.hand.clear();
        }
    }
    let [a, b] = sides;
    let mut p = Position::new(a, b, vec![]);
    (p.name, p.turn, p.theirs) = (format!("wild {seed}"), r.gen_range(5..12), r.gen_bool(0.4));
    p
}

/// Board `p`, played on for `most` decisions.
pub fn board(p: &Position, seed: u64, most: u64) -> Result<Tally, String> {
    let layer = p.to_aky(None)?;
    let mut g = AkyGame::from_layer(layer, [&p.names(0), &p.names(1)], seed);
    (0..2).for_each(|s| g.set_mode(s, mtg_ai::combat::STEPS));
    let mut t = play(g, &p.name, seed, most);
    // To set it up again.
    if let Some(w) = t.words.iter().find_map(|w| ["FALSE", "NOTE"].into_iter().find(|x| w.starts_with(x))) {
        t.words.push(format!("{w} of {}", serde_json::to_string(p).expect("JSON")));
    }
    Ok(t)
}

/// Game `deal`.
pub fn game(deal: u64) -> Tally {
    let mut g = AkyGame::new(2, deal);
    (0..2).for_each(|s| g.set_mode(s, mtg_ai::combat::STEPS));
    play(g, &format!("deal {deal}"), deal, u64::MAX)
}

/// Board `seed` of one of the three kinds.
pub fn boards(kind: &str, seed: u64) -> Result<Tally, String> {
    match kind {
        "bare" => board(&bare(seed), seed, 40),
        "wild" => board(&wild(seed), seed, 40),
        _ => board(&against::crowded(seed), seed, 60),
    }
}

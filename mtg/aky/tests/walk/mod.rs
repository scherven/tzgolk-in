//! Positions played on the bare engine, for `positions.rs` and `reader.rs`.
//! The walk is told apart from `support::play`, which goes through the layer,
//! on purpose: it knows the engine's options only, and does by hand the little of
//! the layer's work it needs (mana abilities dropped, single options taken, silent
//! windows passed).
#![allow(dead_code, reason = "each of the two uses a part")]

use std::sync::{Arc, OnceLock};

use antikythera_core::card::{AbilityDef, CardPool};
use antikythera_core::decision::{Choice, Decision, DecisionKind, StepResult};
use antikythera_core::engine::Engine;
use antikythera_core::ids::ObjId;
use antikythera_core::state::{GameState, Target};
use mtg_aky::act::Act;
use mtg_aky::layer::Layer;
use mtg_aky::support::{Do, Position};
use mtg_aky::view::{Id, View, Zone};
use mtg_aky::{eng, from_aky};

pub fn pool() -> &'static Arc<CardPool> {
    static POOL: OnceLock<Arc<CardPool>> = OnceLock::new();
    POOL.get_or_init(|| Arc::new(antikythera_dsl::builtin_pool()))
}

pub fn open(e: &Engine) -> Result<&Decision, String> {
    match e.current() {
        StepResult::Decision(d) => Ok(d),
        StepResult::Over(r) => Err(format!("the game is over: {r:?}")),
    }
}

/// "ChooseTarget" of `ChooseTarget { spell: .., index: 0 }`.
pub fn kind(d: &Decision) -> String {
    let text = format!("{:?}", d.kind);
    text.split([' ', '{']).next().expect("a name").to_string()
}

fn makes_mana(s: &GameState, c: &Choice) -> bool {
    let Choice::Activate { ability, .. } = c else { return false };
    match s.pool.ability(*ability) {
        AbilityDef::Activated(a) => a.is_mana_ability(),
        AbilityDef::TapForMana(..) | AbilityDef::SacForMana(..) => true,
        _ => false,
    }
}

/// Goes on to a question with a choice, as the layer does.
pub fn settle(e: &mut Engine) -> Result<(), String> {
    for _ in 0..5_000 {
        open(e)?;
        e.list_options();
        let d = open(e)?;
        let s = eng::shown(e);
        let declares = matches!(d.kind, DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers);
        let real: Vec<usize> = (0..d.options.len()).filter(|&i| !makes_mana(s, &d.options[i])).collect();
        let nobody = s.step == antikythera_core::turn::Step::DeclareAttackers && s.combat.as_ref().is_none_or(|c| c.attackers.is_empty());
        let silent = d.kind == DecisionKind::PriorityAction && s.stack.is_empty() && nobody;
        // Too many ways to list: the engine lists one, or a few.
        let split = matches!(d.kind, DecisionKind::AssignCombatDamage { .. }) && eng::damage_question(s).is_some_and(|q| q.slots.len() > 1);
        if (real.len() > 1 || split) && !silent {
            return Ok(());
        }
        let k = if silent { real.iter().copied().find(|&i| d.options[i] == Choice::Pass).ok_or("no pass")? } else { real[0] };
        if declares {
            assert_eq!(d.options.len(), 1);
        }
        e.step(k as u32).map_err(|x| x.to_string())?;
    }
    Err("no question in 5,000 steps".into())
}

fn on_field(s: &GameState, name: &str, mine: bool) -> Result<ObjId, String> {
    let wanted = |id: &&ObjId| s.name_of(**id) == name && (s.objects[**id].controller == s.active_player) == mine;
    s.battlefield.iter().find(wanted).copied().ok_or_else(|| format!("no {name} on the battlefield"))
}

fn fits(m: &Do, c: &Choice, d: &Decision, s: &GameState) -> bool {
    let is = |id: &ObjId, n: &str| s.name_of_or_lki(*id) == n;
    let mode = |n: usize| match c {
        Choice::Mode(k) => *k == n,
        Choice::X(k) => *k as usize == n,
        Choice::Trigger(k) => *k == n,
        Choice::Replacement { index, .. } => *index == n,
        _ => false,
    };
    match (m, c) {
        (Do::Pass, Choice::Pass) | (Do::Keep, Choice::Keep) | (Do::Mulligan, Choice::Mulligan) | (Do::Yes, Choice::Accept) | (Do::No, Choice::Decline) => true,
        (Do::Play(n), Choice::PlayLand(id)) | (Do::Cast(n), Choice::Cast(id)) => is(id, n),
        (Do::Activate(n) | Do::ActivateNth(n, _), Choice::Activate { source, .. }) => is(source, n) && !makes_mana(s, c),
        (Do::Target(n), Choice::Target(Target::Player(p))) => n == ["me", "opp"][p.index()],
        (Do::Target(n), Choice::Target(Target::Object(id))) => is(id, n),
        (Do::Target(n) | Do::Select(n), Choice::Done) => n == "none",
        (Do::Select(n), Choice::Decline) => n == "none",
        (Do::Select(n), Choice::Discard { def, .. } | Choice::KeepLegend { def, .. } | Choice::CopyOf { def, .. }) => s.pool.get(*def).name == *n,
        (Do::Select(n), Choice::Bottom(id) | Choice::Sacrifice(id) | Choice::Target(Target::Object(id))) => is(id, n),
        // Named is what stays on top.
        (Do::Select(n), Choice::SurveilGraveyard(leave) | Choice::ScryBottom(leave)) => {
            let (DecisionKind::Surveil { count } | DecisionKind::Scry { count }) = d.kind else { return false };
            let top = s.players[d.player.index()].library.iter().rev().take(count as usize);
            let stay: Vec<&ObjId> = top.filter(|id| !leave.contains(id)).collect();
            if n == "none" { stay.is_empty() } else { stay.len() == 1 && is(stay[0], n) }
        }
        (Do::Number(n), _) => mode(*n as usize),
        (Do::Named(n), Choice::Color(k)) => format!("{k:?}") == *n,
        (Do::Named(n), Choice::Subtype(t)) => s.pool.subtype_name(*t) == n,
        (Do::Split(list), Choice::Division(parts)) => list.iter().all(|(n, k)| parts.iter().any(|(t, j)| j == k && matches!(t, Target::Object(id) if is(id, n)))),
        _ => false,
    }
}

pub fn play(e: &mut Engine, m: &Do) -> Result<(), String> {
    loop {
        settle(e)?;
        let s = eng::shown(e);
        let you = Target::Player(s.players.iter().enumerate().map(|(i, _)| antikythera_core::ids::PlayerId(i as u8)).find(|p| *p != s.active_player).expect("two players"));
        let declares = |k| open(e).is_ok_and(|d| d.kind == k);
        match m {
            Do::PassTo(step) => {
                if format!("{:?}", from_aky::step(s.step)) == *step {
                    return Ok(());
                }
                if declares(DecisionKind::DeclareAttackers) {
                    eng::declare_attackers(e, &[]).map_err(|x| x.to_string())?;
                    continue;
                }
                if declares(DecisionKind::DeclareBlockers) {
                    eng::declare_blockers(e, &[]).map_err(|x| x.to_string())?;
                    continue;
                }
            }
            Do::Resolve if s.stack.is_empty() || !declares(DecisionKind::PriorityAction) => return Ok(()),
            Do::Attack(names) => {
                let list = names.iter().map(|n| Ok((on_field(s, n, true)?, you))).collect::<Result<Vec<_>, String>>()?;
                return eng::declare_attackers(e, &list).map_err(|x| x.to_string());
            }
            Do::AttackAt(list) => {
                let at = |t: &String| if t == "player" { Ok(you) } else { on_field(s, t, false).map(Target::Object) };
                let list = list.iter().map(|(n, t)| Ok((on_field(s, n, true)?, at(t)?))).collect::<Result<Vec<_>, String>>()?;
                return eng::declare_attackers(e, &list).map_err(|x| x.to_string());
            }
            Do::Block(list) => {
                let list = list.iter().map(|(b, a)| Ok((on_field(s, b, false)?, on_field(s, a, true)?))).collect::<Result<Vec<_>, String>>()?;
                return eng::declare_blockers(e, &list).map_err(|x| x.to_string());
            }
            _ => {}
        }
        let to = matches!(m, Do::PassTo(_) | Do::Resolve);
        let want = if to { &Do::Pass } else { m };
        let d = open(e)?;
        let mut found = Vec::new();
        for (k, c) in d.options.iter().enumerate().filter(|(_, c)| fits(want, c, d, s)) {
            // The same ability with another payment is no other option.
            let what = match c {
                Choice::Activate { source, ability, .. } => format!("{source:?} {ability:?}"),
                _ => k.to_string(),
            };
            if !found.iter().any(|(w, _)| *w == what) {
                found.push((what, k));
            }
        }
        let nth = if let Do::ActivateNth(_, n) = m { *n } else { 0 };
        let Some((_, k)) = found.get(nth) else {
            return Err(format!("{:?} asks seat {}: {:?}", d.kind, d.player.0, d.options.iter().map(|c| c.describe(s)).collect::<Vec<_>>()));
        };
        e.step(*k as u32).map_err(|x| x.to_string())?;
        if !to {
            return Ok(());
        }
    }
}

/// The position's question, on the bare engine.
pub fn walk(p: &Position) -> Result<Engine, String> {
    let mut e = p.engine(pool())?;
    go(p, &mut e)?;
    Ok(e)
}

/// How many threads a test with many games may use: what the test runner was told
/// (`RUST_TEST_THREADS`, set by `mtg/tools/slots.py`), else 2.
pub fn threads() -> u64 {
    std::env::var("RUST_TEST_THREADS").map_or(2, |n| n.parse().expect("RUST_TEST_THREADS: a number"))
}

/// From its beginning to its question.
pub fn go(p: &Position, e: &mut Engine) -> Result<(), String> {
    for (k, m) in p.moves.iter().enumerate() {
        play(e, m).map_err(|x| format!("move {k} {m:?}: {x}"))?;
    }
    settle(e)
}

/// phase's options with the numbers our cards have: the cards seen without the options go by
/// their place (later ones, and all after a shuffle, have other numbers here), those
/// that only an option shows by the numbers they were paired by.
pub fn renumbered(options: &[Act], theirs: &View, ours: &View) -> Vec<Act> {
    let seen = |v: &View| v.objs.iter().filter(|o| o.zone != Zone::Library && (o.zone != Zone::Hand || o.owner == v.me)).map(|o| o.id).collect::<Vec<_>>();
    let (a, b) = (seen(theirs), seen(ours));
    // Cards on their way out of a library while the options name them: no other numbers.
    let map: Vec<(Id, Id)> = if a.len() == b.len() { a.into_iter().zip(b).collect() } else { Vec::new() };
    let mut options = options.to_vec();
    options.iter_mut().for_each(|a| a.each_id(&mut |id| *id = map.iter().find(|m| m.0 == *id).map_or(*id, |m| m.1)));
    options
}

/// phase's options with our numbers: [`renumbered`], and a token that lies in a library named
/// as ours is. Put there it stays until state-based actions are looked at next, so a surveil
/// of the same spell shows it (Uncharted Voyage). No view has it without the options, so it
/// goes by its depth. `Err`: ours can't be told.
pub fn named_here(options: &[Act], theirs: &View, bare: &View, there: &engine::types::game_state::GameState, here: &Layer) -> Result<Vec<Act>, String> {
    let shown = eng::shown(&here.engine);
    let mut out = renumbered(options, theirs, bare);
    for (from, to) in options.iter().zip(&mut out) {
        let mut wrong = None;
        // `each_id` goes through both in one order.
        let mut from = from.clone();
        let mut theirs = Vec::new();
        from.each_id(&mut |id| theirs.push(*id));
        let mut theirs = theirs.into_iter();
        to.each_id(&mut |id| {
            let object = engine::types::identifiers::ObjectId(theirs.next().expect("as many").0.into());
            let token = there.objects.get(&object).is_some_and(|o| o.is_token && o.zone == engine::types::zones::Zone::Library);
            if token {
                // The top is first there, last here.
                let place = there.players.iter().enumerate().find_map(|(k, p)| Some((k, p.library.iter().position(|o| *o == object)?)));
                let ours = place.and_then(|(k, n)| {
                    let l = &shown.players[k].library;
                    (l.len() == there.players[k].library.len()).then(|| here.id(shown, l[l.len() - 1 - n])).flatten()
                });
                match ours {
                    Some(o) => *id = o,
                    None => wrong = Some("a token in a library that isn't as deep here"),
                }
            } else if here.object(shown, *id).is_none() {
                wrong = Some("phase's options name a card that ours can't be told from");
            }
        });
        if let Some(w) = wrong {
            return Err(w.into());
        }
    }
    Ok(out)
}

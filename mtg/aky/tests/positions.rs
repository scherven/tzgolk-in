//! The positions of `positions.json` on the bare engine: each comes to the question
//! it says, and together they cover every kind of question. This needs no other
//! part of the crate and no data, so it holds from the first day: what the
//! reader's and the layer's tests start from is known to be there.
//!
//! The walk is told apart from `support::play`, which goes through the layer,
//! on purpose: it knows the engine's options only, and does by hand the little of
//! the layer's work it needs (mana abilities dropped, single options taken, silent
//! windows passed).
#![recursion_limit = "1024"]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use antikythera_core::card::{AbilityDef, CardPool};
use antikythera_core::decision::{Choice, Decision, DecisionKind, StepResult};
use antikythera_core::engine::Engine;
use antikythera_core::ids::ObjId;
use antikythera_core::state::{GameState, Target};
use mtg_aky::support::{positions, Do, Position};
use mtg_aky::waiting::Waiting;
use mtg_aky::{eng, from_aky};

fn pool() -> &'static Arc<CardPool> {
    static POOL: OnceLock<Arc<CardPool>> = OnceLock::new();
    POOL.get_or_init(|| Arc::new(antikythera_dsl::builtin_pool()))
}

fn open(e: &Engine) -> Result<&Decision, String> {
    match e.current() {
        StepResult::Decision(d) => Ok(d),
        StepResult::Over(r) => Err(format!("the game is over: {r:?}")),
    }
}

/// "ChooseTarget" of `ChooseTarget { spell: .., index: 0 }`.
fn kind(d: &Decision) -> String {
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
fn settle(e: &mut Engine) -> Result<(), String> {
    for _ in 0..5_000 {
        open(e)?;
        e.list_options();
        let d = open(e)?;
        let s = eng::shown(e);
        let declares = matches!(d.kind, DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers);
        let real: Vec<usize> = (0..d.options.len()).filter(|&i| !makes_mana(s, &d.options[i])).collect();
        let nobody = s.step == antikythera_core::turn::Step::DeclareAttackers && s.combat.as_ref().is_none_or(|c| c.attackers.is_empty());
        let silent = d.kind == DecisionKind::PriorityAction && s.stack.is_empty() && nobody;
        if real.len() > 1 && !silent {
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

fn play(e: &mut Engine, m: &Do) -> Result<(), String> {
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

fn walk(p: &Position) -> Result<Engine, String> {
    let mut e = p.engine(pool())?;
    for (k, m) in p.moves.iter().enumerate() {
        play(&mut e, m).map_err(|x| format!("move {k} {m:?}: {x}"))?;
    }
    settle(&mut e)?;
    Ok(e)
}

/// The question of each position, and a real choice at it: what the engine asks is
/// what `kind` says.
#[test]
fn every_position_comes_to_its_question() {
    let mut wrong = Vec::new();
    for p in positions() {
        match walk(&p) {
            Ok(e) => {
                let d = open(&e).expect("settled");
                if kind(d) != p.kind {
                    let s = eng::shown(&e);
                    let list: Vec<String> = d.options.iter().take(12).map(|c| c.describe(s)).collect();
                    wrong.push(format!("{}: asks {} of seat {} in {:?}, not {}: {list:?}", p.name, kind(d), d.player.0, s.step, p.kind));
                }
                assert_eq!(*eng::unforeseen(&e), eng::Unforeseen::default(), "{}", p.name);
            }
            Err(x) => wrong.push(format!("{}: {x}", p.name)),
        }
    }
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}

/// Kinds of questions no FDN card asks (engine-decisions.md 10.2), and the two that
/// don't come up when combat is declared whole.
const NOT_IN_FDN: [&str; 19] = [
    "Buyback", "Bargain", "Casualty", "ChooseAttackTarget", "ChooseCopy", "ChooseReplacement", "Conspire", "CopyTarget", "FormBand", "Gift", "Multikicker", "Offspring",
    "OptionalCost", "PhyrexianLife", "PutFromHand", "Replicate", "RevealHandOrTop", "Scry", "Splice",
];

/// Every kind of question of the engine, and every name phase has for them with
/// FDN's cards, is some position's.
#[test]
fn every_kind_of_question_has_a_position() {
    let list = positions();
    let kinds: BTreeSet<&str> = list.iter().map(|p| p.kind.as_str()).collect();
    // All of `DecisionKind`, from its source: a new one shows here.
    let source = include_str!("../../antikythera-layer.nosync/crates/antikythera-core/src/decision.rs");
    let body = source.split_once("pub enum DecisionKind {").expect("the enum").1.split_once("\n}").expect("its end").0;
    let all: BTreeSet<&str> = body.lines().filter(|l| l.starts_with("    ") && l[4..].starts_with(char::is_uppercase)).map(|l| l.trim().split([' ', ',', '{']).next().expect("a name")).collect();
    assert!(all.len() > 40, "{all:?}");
    let rare: BTreeSet<&str> = NOT_IN_FDN.into_iter().chain(["Teamwork"]).collect();
    let missing: Vec<_> = all.iter().filter(|k| !kinds.contains(*k) && !rare.contains(*k)).collect();
    assert!(missing.is_empty(), "without a position: {missing:?}");
    let wrong: Vec<_> = rare.iter().filter(|k| kinds.contains(*k) || !all.contains(*k)).collect();
    assert!(wrong.is_empty(), "has a position, or isn't a kind: {wrong:?}");

    let asked: BTreeMap<Waiting, usize> = list.iter().filter_map(|p| p.asks).fold(BTreeMap::new(), |mut m, w| {
        *m.entry(w).or_default() += 1;
        m
    });
    use Waiting::*;
    let names = [
        Priority, MulliganDecision, TargetSelection, TriggerTargetSelection, DeclareAttackers, DeclareBlockers, AssignCombatDamage, DiscardToHandSize, DiscardChoice, RevealChoice,
        WardDiscardChoice, OrderTriggers, SurveilChoice, ModeChoice, AbilityModeChoice, SearchChoice, DigChoice, OptionalEffectChoice, PayCost, OptionalCostChoice, TopOrBottomChoice,
        EffectZoneChoice, ChooseXValue, ChooseFromZoneChoice, UnlessPayment, UnlessPaymentChooseCost, CastOffer, ChooseLegend, NamedChoice,
    ];
    let missing: Vec<_> = names.iter().filter(|w| !asked.contains_key(w)).collect();
    assert!(missing.is_empty(), "names of phase without a position: {missing:?}");
    assert!(list.iter().all(|p| p.asks.is_some() || p.only_here.is_some()), "a position says what phase asks, or why it doesn't");
}

/// What the critic missed in the first list is there.
#[test]
fn what_is_rare_has_a_position() {
    let list = positions();
    let has = |what: &str, f: &dyn Fn(&Position) -> bool| assert!(list.iter().any(f), "no position with {what}");
    has("a real start", &|p| p.opening.is_some());
    has("cards in exile", &|p| p.more.iter().any(|m| !m.exile.is_empty()));
    has("counters", &|p| p.more.iter().any(|m| !m.counters.is_empty()));
    has("an attachment", &|p| p.more.iter().any(|m| !m.attached.is_empty()));
    has("a planeswalker attacked", &|p| p.moves.iter().any(|m| matches!(m, Do::AttackAt(_))));
    has("moves in another order on phase", &|p| p.there.is_some());
    for d in mtg_aky::differences::Difference::ALL {
        // An X above 30 needs 32 lands: `differences.rs` tests it by itself.
        if !matches!(d, mtg_aky::differences::Difference::XUpTo30) {
            has(&format!("{d:?}"), &|p| p.differs.contains(&d));
        }
    }
}

//! The positions of `positions.json` on the bare engine: each comes to the question
//! it says, and together they cover every kind of question. This needs no other
//! part of the crate and no data, so it holds from the first day: what the
//! reader's and the layer's tests start from is known to be there.
//! How they get there is in `walk/mod.rs`.
#![recursion_limit = "1024"]

use std::collections::{BTreeMap, BTreeSet};

use mtg_aky::eng;
use mtg_aky::support::{positions, Do, Position};
use mtg_aky::waiting::Waiting;
use walk::{kind, open, walk};

mod walk;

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

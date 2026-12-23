//! What a question on phase would be here: the deliberate differences between the
//! two lists of options (ENGINE_SWITCH.md, "What stays the same"), applied to a view
//! made from phase. The reader's test compares the result with our own view, so
//! that every difference it lets pass is one of these, by name, and any other is
//! a fault. Nothing in a game uses it.
//!
//! Differences of other kinds aren't here: questions asked in another order are
//! the test position's (`Position::there`), questions phase doesn't have are
//! `Position::only_here`, and the row bytes of a number equal to an id are
//! `support::dropped_numbers`.

use serde::{Deserialize, Serialize};

use crate::act::Act;
use crate::view::{creature_order, Entry, Id, Obj, View, Zone};
use crate::waiting::Waiting;

/// One row of ENGINE_SWITCH.md's table that changes the options of a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Difference {
    /// phase offers to take the cast back; we don't.
    CancelCast,
    /// phase lists sets of cards; we ask for one card at a time.
    OneAtATime,
    /// Scry, surveil: phase lists none, each one and all to keep; we list every subset.
    EverySubset,
    /// A search: phase lists every copy; we list one per different card, the one
    /// with the lowest number.
    OneCopy,
    /// phase's X goes on above 30.
    XUpTo30,
    /// A creature type to name: phase lists all; we list those that can matter.
    CreatureTypes,
    /// A creature type asked for as something enters, if its counters are counted by
    /// it (Banner of Kinship): phase has it on the battlefield already; here it is on the
    /// stack still, or in the library it is put in from, as whatever else asks as it
    /// enters is in both engines.
    Entering,
    /// What an Aura that isn't cast enters attached to: phase has it on the battlefield
    /// already, attached to nothing; here it lies where it comes from still.
    AuraEntering,
    /// Triggers of both players at once: phase asks each for an order before any is on the
    /// stack; here those of the player whose turn it is are there when the other is asked.
    TriggersBelow,
    /// Cards to be cast for free (Etali): phase asks for none or one of them, again after
    /// each; here each is a question of its own.
    CardByCard,
}

impl Difference {
    pub const ALL: [Difference; 10] = [
        Difference::CancelCast, Difference::OneAtATime, Difference::EverySubset, Difference::OneCopy, Difference::XUpTo30, Difference::CreatureTypes,
        Difference::Entering, Difference::AuraEntering, Difference::TriggersBelow, Difference::CardByCard,
    ];

    /// How its row in ENGINE_SWITCH.md begins.
    pub fn row(self) -> &'static str {
        match self {
            Difference::CancelCast => "| Backing out of a cast (`CancelCast`) |",
            Difference::OneAtATime => "| Several cards to pick (discard 2, bottom, sacrifice 2) |",
            Difference::EverySubset => "| Scry, surveil |",
            Difference::OneCopy => "| Copies of a card in a library search |",
            Difference::XUpTo30 => "| X |",
            Difference::CreatureTypes => "| A creature type to name (",
            Difference::Entering => "| Banner of Kinship while its creature type is asked |",
            Difference::AuraEntering => "| An Aura that isn't cast, while what it enters attached to is asked |",
            Difference::TriggersBelow => "| The other player's triggers while I order mine |",
            Difference::CardByCard => "| Etali's free casts |",
        }
    }
}

/// The largest X offered.
pub const MOST_X: u32 = 30;

/// The view our side should have, made from phase's: every difference that applies
/// is applied, and named in the list (in the order of [`Difference::ALL`]). `ours` is
/// asked for five things only: which of the creature types it offers, which card it offers
/// to cast for free, what is on the stack or in a library still as it enters, where an
/// Aura lies that is about to, and the
/// triggers of the player whose turn it is that came with those to be ordered.
pub fn agreed(theirs: &View, ours: &View) -> (View, Vec<Difference>) {
    let mut v = theirs.clone();
    let mut used = Vec::new();
    let mut now = |d: Difference, options: Vec<Act>, v: &mut View| {
        if v.options != options {
            v.options = options;
            used.push(d);
        }
    };

    let kept: Vec<Act> = v.options.iter().filter(|a| **a != Act::Cancel).cloned().collect();
    now(Difference::CancelCast, kept, &mut v);

    let sets: Vec<&Vec<Id>> = v.options.iter().filter_map(|a| if let Act::Select(c) = a { Some(c) } else { None }).collect();
    let arranges = matches!(v.ask.waiting, Waiting::ScryChoice | Waiting::SurveilChoice);
    if !sets.is_empty() && sets.len() == v.options.len() {
        let all = sets.iter().max_by_key(|s| s.len()).expect("not empty");
        if arranges {
            // The largest set is all of them, the top card first.
            let mut every: Vec<Act> = (0..1u32 << all.len()).map(|m| Act::Select(all.iter().enumerate().filter(|(k, _)| m >> k & 1 == 1).map(|(_, c)| *c).collect())).collect();
            every.sort();
            now(Difference::EverySubset, every, &mut v);
        } else if all.len() > 1 {
            let mut cards: Vec<Id> = sets.iter().flat_map(|s| s.iter().copied()).collect();
            cards.sort();
            cards.dedup();
            let none = sets.iter().any(|s| s.is_empty()).then(|| Act::Select(Vec::new()));
            let single = none.into_iter().chain(cards.into_iter().map(|c| Act::Select(vec![c]))).collect();
            now(Difference::OneAtATime, single, &mut v);
        }
    }

    if matches!(v.ask.waiting, Waiting::SearchChoice | Waiting::DigChoice) {
        let card = |a: &Act| match a {
            Act::Select(c) if c.len() == 1 => v.obj(c[0]).filter(|o| o.zone == Zone::Library),
            _ => None,
        };
        // The options are sorted, so the first copy has the lowest number.
        let mut seen = Vec::new();
        let kept: Vec<Act> = v.options.iter().filter(|a| card(a).is_none_or(|o| !seen.contains(&(o.owner, o.name)) && { seen.push((o.owner, o.name)); true })).cloned().collect();
        now(Difference::OneCopy, kept, &mut v);
    }

    let kept: Vec<Act> = v.options.iter().filter(|a| !matches!(a, Act::X(n) if *n > MOST_X)).cloned().collect();
    now(Difference::XUpTo30, kept, &mut v);

    // More names than places: only creature types come in such numbers.
    if v.ask.waiting == Waiting::NamedChoice && v.options.len() > mtg_ai::play::N_POS - 1 {
        // Ours must be some of theirs: those are taken, so one of ours that phase
        // doesn't have stays a difference, and so does an empty list of ours.
        let kept: Vec<Act> = v.options.iter().filter(|a| ours.options.contains(a)).cloned().collect();
        now(Difference::CreatureTypes, kept, &mut v);
    }

    let free = |v: &View| v.options.iter().filter(|a| matches!(a, Act::FreeCast(Some(_)))).count();
    if v.ask.waiting == Waiting::CastOffer && free(&v) > 1 && free(ours) == 1 {
        // One of theirs: a card phase doesn't offer stays a difference.
        let kept: Vec<Act> = v.options.iter().filter(|a| **a == Act::FreeCast(None) || ours.options.contains(a)).cloned().collect();
        now(Difference::CardByCard, kept, &mut v);
    }

    if v.ask.waiting == Waiting::NamedChoice {
        // Ours has the card on the stack, but no entry for it: it resolves.
        let enters = |id: Id| ours.obj(id).is_some_and(|o| o.zone == Zone::Stack && ours.stack.iter().all(|e| e.source != Some(id)));
        for o in v.objs.iter_mut().filter(|o| o.zone == Zone::Battlefield && enters(o.id)) {
            // What is said of permanents alone.
            (o.zone, o.sick, o.rule, o.activates, o.pinned) = (Zone::Stack, false, false, false, false);
            used.push(Difference::Entering);
        }
        if back_to_the_library(&mut v, ours, theirs) {
            used.push(Difference::Entering);
        }
    }

    if v.ask.waiting == Waiting::ReturnAsAuraTarget {
        let comes_from = |o: &Obj| ours.obj(o.id).map(|x| x.zone).filter(|z| o.zone == Zone::Battlefield && matches!(z, Zone::Exile | Zone::Graveyard));
        if let Some((k, zone)) = v.objs.iter().enumerate().find_map(|(k, o)| Some((k, comes_from(o)?))) {
            let o = &mut v.objs[k];
            (o.zone, o.sick, o.rule, o.activates, o.pinned) = (zone, false, false, false, false);
            v.players[usize::from(o.owner)].graveyard += u32::from(zone == Zone::Graveyard);
            used.push(Difference::AuraEntering);
        } else if back_to_the_library(&mut v, ours, theirs) {
            used.push(Difference::AuraEntering);
        }
    }

    if v.ask.waiting == Waiting::OrderTriggers && v.active != v.me && ours.stack.len() > v.stack.len() {
        let (old, new) = ours.stack.split_at(v.stack.len());
        // Abilities of theirs alone, and above what was there: anything else stays a difference.
        let ability = |e: &Entry| e.controller == v.active && e.source.is_none_or(|id| ours.obj(id).is_none_or(|o| o.zone != Zone::Stack));
        if old == v.stack && new.iter().all(ability) {
            v.stack.clone_from(&ours.stack);
            used.push(Difference::TriggersBelow);
        }
    }

    // Library cards are in a view only as far as an option names them.
    let named: Vec<Id> = v.options.iter().flat_map(|a| a.named()).collect();
    v.objs.retain(|o| o.zone != Zone::Library || named.contains(&o.id));
    v.order = creature_order(&v.objs);
    (v, used)
}

/// A card put in from a library (Genesis Wave) that phase has on the battlefield: here it
/// is in the library still, and as hidden as the rest of it. Whether there was one.
fn back_to_the_library(v: &mut View, ours: &View, theirs: &View) -> bool {
    let below = |o: &Obj| o.zone == Zone::Battlefield && !o.token && ours.obj(o.id).is_none() && {
        let k = usize::from(o.owner);
        ours.players[k].library == theirs.players[k].library + 1
    };
    let Some(k) = v.objs.iter().position(below) else { return false };
    v.players[usize::from(v.objs.remove(k).owner)].library += 1;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::tests::plain;
    use crate::view::tests::empty;

    fn view(waiting: Waiting, options: Vec<Act>) -> View {
        let mut v = empty();
        v.ask.waiting = waiting;
        v.options = options;
        v
    }

    fn pick(ids: &[u32]) -> Act {
        Act::Select(ids.iter().map(|&i| Id(i)).collect())
    }

    fn agreed_options(v: &View) -> (Vec<Act>, Vec<Difference>) {
        let (w, used) = agreed(v, v);
        (w.options, used)
    }

    #[test]
    fn every_difference_is_a_row_of_the_design() {
        let table = include_str!("../../ENGINE_SWITCH.md");
        for d in Difference::ALL {
            assert_eq!(table.lines().filter(|l| l.starts_with(d.row())).count(), 1, "{d:?}: {}", d.row());
        }
    }

    #[test]
    fn one_card_at_a_time_is_offered_for_free() {
        let free = |ids: &[u32]| view(Waiting::CastOffer, std::iter::once(None).chain(ids.iter().map(|&i| Some(Id(i)))).map(Act::FreeCast).collect());
        let (v, used) = agreed(&free(&[2, 4]), &free(&[4]));
        assert_eq!((v.options, used), (free(&[4]).options, vec![Difference::CardByCard]));
        // Another card stays a difference, and so do two at once.
        assert_ne!(agreed(&free(&[2, 4]), &free(&[5])).0.options, free(&[5]).options);
        assert_eq!(agreed(&free(&[2, 4]), &free(&[2, 4])).1, []);
    }

    #[test]
    fn a_question_without_differences_stays_as_it_is() {
        for v in [view(Waiting::Priority, vec![Act::Pass, Act::Cast(Id(3))]), view(Waiting::DiscardChoice, vec![pick(&[1]), pick(&[2])]), view(Waiting::DeclareAttackers, vec![])] {
            assert_eq!(agreed(&v, &v), (v.clone(), vec![]));
        }
    }

    #[test]
    fn casts_are_not_taken_back_and_x_ends_at_30() {
        assert_eq!(agreed_options(&view(Waiting::TargetSelection, vec![Act::Target(None), Act::Cancel])), (vec![Act::Target(None)], vec![Difference::CancelCast]));
        let (o, used) = agreed_options(&view(Waiting::ChooseXValue, (0..40).map(Act::X).collect()));
        assert_eq!((o.len(), used), (31, vec![Difference::XUpTo30]));
    }

    #[test]
    fn sets_become_single_cards() {
        let v = view(Waiting::DiscardChoice, vec![pick(&[1, 2]), pick(&[1, 3]), pick(&[2, 3])]);
        assert_eq!(agreed_options(&v), (vec![pick(&[1]), pick(&[2]), pick(&[3])], vec![Difference::OneAtATime]));
        let v = view(Waiting::EffectZoneChoice, vec![pick(&[]), pick(&[1]), pick(&[1, 3]), pick(&[3])]);
        assert_eq!(agreed_options(&v).0, [pick(&[]), pick(&[1]), pick(&[3])]);
    }

    #[test]
    fn surveil_keeps_every_subset_the_top_card_first() {
        // Card 5 lies on top of 2 and 9.
        let v = view(Waiting::SurveilChoice, vec![pick(&[]), pick(&[2]), pick(&[5]), pick(&[5, 2, 9]), pick(&[9])]);
        let (o, used) = agreed_options(&v);
        assert_eq!(used, [Difference::EverySubset]);
        assert_eq!(o, [pick(&[]), pick(&[2]), pick(&[2, 9]), pick(&[5]), pick(&[5, 2]), pick(&[5, 2, 9]), pick(&[5, 9]), pick(&[9])]);
        // One card: phase lists both.
        assert_eq!(agreed_options(&view(Waiting::SurveilChoice, vec![pick(&[]), pick(&[2])])).1, []);
    }

    #[test]
    fn a_search_names_one_copy_and_only_that_is_seen() {
        let mut v = view(Waiting::SearchChoice, vec![pick(&[]), pick(&[1]), pick(&[2]), pick(&[3]), pick(&[4])]);
        let (elf, bear) = (plain("Elf"), plain("Bear"));
        v.objs = [(1, elf), (2, bear), (3, elf), (4, bear)].map(|(i, n)| Obj::plain(Id(i), n, Zone::Library, 0)).to_vec();
        let (w, used) = agreed(&v, &v);
        assert_eq!((w.options, used), (vec![pick(&[]), pick(&[1]), pick(&[2])], vec![Difference::OneCopy]));
        assert_eq!(w.objs.iter().map(|o| o.id.0).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn only_the_other_players_triggers_may_be_there_already() {
        let entry = |who: u8, source: u32| Entry { controller: who, source: Some(Id(source)), name: Some(plain("Elf")) };
        let mut theirs = view(Waiting::OrderTriggers, vec![]);
        (theirs.me, theirs.active, theirs.stack) = (1, 0, vec![entry(1, 5)]);
        let mut ours = theirs.clone();
        ours.stack.push(entry(0, 7));
        assert_eq!(agreed(&theirs, &ours), (ours.clone(), vec![Difference::TriggersBelow]));
        let mut mine = theirs.clone();
        mine.stack.push(entry(1, 7));
        assert_eq!(agreed(&theirs, &mine), (theirs.clone(), vec![]));
        let mut below = theirs.clone();
        below.stack.insert(0, entry(0, 7));
        assert_eq!(agreed(&theirs, &below), (theirs, vec![]));
    }

    /// What isn't in the table stays different.
    #[test]
    fn an_option_of_ours_that_phase_lacks_is_not_forgiven() {
        let named = |t: &str| Act::Named(crate::names::text(t));
        let many: Vec<Act> = (10..99).map(|k| named(&format!("Type {k}"))).collect();
        let theirs = view(Waiting::NamedChoice, many.clone());
        let ours = view(Waiting::NamedChoice, vec![many[3].clone(), named("Unknown")]);
        let (w, used) = agreed(&theirs, &ours);
        assert_eq!((w.options.as_slice(), used), (&many[3..4], vec![Difference::CreatureTypes]));
        assert_ne!(w.options, ours.options);
        let colours = view(Waiting::NamedChoice, vec![named("Black"), named("Blue")]);
        assert_eq!(agreed(&colours, &ours).1, []);
    }
}

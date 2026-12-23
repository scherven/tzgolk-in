//! W3's acceptance: which questions come, and with which options. Positions are
//! made on our engine alone; no phase, but for the vocabulary MTG_FORMAT is needed.
#![recursion_limit = "1024"]

use mtg_aky::act::{Act, Tgt};
use mtg_aky::layer::{Layer, Move, Status};
use mtg_aky::support::{positions, Do, Position};
use mtg_aky::view::Step;
use mtg_aky::waiting::Waiting;
use mtg_room::puzzle::{Card, Side};

fn side(hand: &[&str], battlefield: &[&str]) -> Side {
    let own = |c: &[&str]| c.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    Side { hand: own(hand), battlefield: own(battlefield).into_iter().map(Card::Name).collect(), ..Side::default() }
}

/// At the question the moves lead to.
fn at(me: Side, opp: Side, moves: Vec<Do>) -> Layer {
    Position::new(me, opp, moves).to_aky(None).unwrap_or_else(|e| panic!("{e}"))
}

fn acts(l: &Layer) -> Vec<Act> {
    l.options().iter().map(|o| o.act.clone()).collect()
}

fn step(l: &Layer) -> Step {
    mtg_aky::from_aky::step(mtg_aky::eng::shown(&l.engine).step)
}

fn name(l: &Layer, id: mtg_aky::view::Id) -> String {
    let s = mtg_aky::eng::shown(&l.engine);
    s.name_of(l.object(s, id).expect("a card")).to_string()
}

fn attack() -> Do {
    Do::PassTo("DeclareAttackers".into())
}

/// Shock can't be taken back, and every target is there: both creatures by
/// number, then the players.
#[test]
fn targets_are_sorted_and_there_is_no_way_back() {
    let l = at(side(&["Shock"], &["Mountain", "Llanowar Elves"]), side(&[], &["Runeclaw Bear"]), vec![Do::Cast("Shock".into())]);
    assert_eq!(l.waiting(), Waiting::TargetSelection);
    let acts = acts(&l);
    assert_eq!(acts.len(), 4);
    assert!(acts.windows(2).all(|w| w[0] < w[1]) && !acts.contains(&Act::Cancel));
    assert_eq!(&acts[2..], [Act::Target(Some(Tgt::Player(0))), Act::Target(Some(Tgt::Player(1)))]);
}

/// After an empty attack nobody is asked anything before the end of combat, as on phase
/// (engine-decisions.md 4.3), though both hold an instant and could cast it.
#[test]
fn an_empty_attack_asks_nothing_more() {
    let mut l = at(side(&["Shock"], &["Mountain", "Llanowar Elves"]), side(&["Shock"], &["Mountain", "Runeclaw Bear"]), vec![attack()]);
    assert_eq!(l.waiting(), Waiting::DeclareAttackers);
    assert!(l.options().is_empty());
    let silent = l.counts.silent;
    assert_eq!(l.declare(&[], &[]), Ok(Move::Attack(vec![])));
    assert_eq!(l.settle(1000), Status::Ask(0));
    assert_eq!((l.waiting(), step(&l)), (Waiting::Priority, Step::EndCombat));
    assert!(l.counts.silent > silent, "windows passed without a word are counted");
}

/// An attack whose only creature died is no empty attack: both still have priority in
/// that step and in the two that follow (rules 508.2 and 508.8, and phase alike).
#[test]
fn an_attack_that_died_is_not_an_empty_one() {
    let mut l = at(side(&["Shock"], &["Mountain", "Llanowar Elves"]), side(&["Shock", "Shock"], &["Mountain", "Mountain"]),
        vec![attack(), Do::Attack(vec!["Llanowar Elves".into()]), Do::Pass, Do::Cast("Shock".into()), Do::Target("Llanowar Elves".into()), Do::Resolve]);
    let mut asked = Vec::new();
    while step(&l) < Step::EndCombat {
        assert_eq!(l.waiting(), Waiting::Priority);
        assert!(l.engine.state().combat.as_ref().is_some_and(|c| c.attackers.is_empty()), "nobody attacks any more");
        asked.push((l.settle(1000), step(&l)));
        l.take(&l.options()[0].mv.clone()).expect("pass");
        l.settle(1000);
    }
    let both = |s: Step| [(Status::Ask(0), s), (Status::Ask(1), s)];
    assert_eq!(asked, [both(Step::DeclareAttackers), both(Step::DeclareBlockers), both(Step::CombatDamage)].concat());
}

/// A single creature that must attack, with one thing to attack: phase asks
/// nothing, and neither do we. The attack is counted.
#[test]
fn a_lone_juggernaut_attacks_without_a_question() {
    let mut l = at(side(&["Shock"], &["Mountain", "Juggernaut"]), side(&["Shock"], &["Mountain"]), vec![Do::PassTo("BeginCombat".into())]);
    while l.settle(1000) != Status::Over(None) && step(&l) == Step::BeginCombat {
        l.take(&l.options()[0].mv.clone()).expect("pass");
    }
    assert_eq!((l.waiting(), step(&l)), (Waiting::Priority, Step::DeclareAttackers));
    assert_eq!((l.counts.attackers, l.counts.repaired), ([1, 0], 0));
}

/// An attack that costs mana is never declared, though the lands are there to pay for it:
/// beside a planeswalker, which costs nothing to attack, the player isn't attacked.
#[test]
fn an_attack_that_costs_mana_is_not_made() {
    let field = ["Mountain", "Mountain", "Mountain", "Runeclaw Bear"];
    let mut l = at(side(&["Shock"], &field), side(&["Shock"], &["Mountain", "Ghostly Prison"]), vec![Do::PassTo("BeginCombat".into())]);
    while l.settle(1000) != Status::Over(None) && l.waiting() == Waiting::Priority && step(&l) == Step::BeginCombat {
        l.take(&l.options()[0].mv.clone()).expect("pass");
    }
    assert_ne!(l.waiting(), Waiting::DeclareAttackers, "nothing is free to attack");
    assert_eq!(l.counts.attackers, [0, 0]);
    let l = at(side(&["Shock"], &field), side(&["Shock"], &["Mountain", "Ghostly Prison", "Kaito, Cunning Infiltrator"]), vec![attack()]);
    assert_eq!(l.waiting(), Waiting::DeclareAttackers);
    let asks = mtg_aky::from_aky::declare(&l).asks;
    let (bear, kaito) = (asks[0].0, asks[0].1.iter().flatten().next().copied());
    assert_eq!(l.complete(&[(bear, None)], &[]), Ok(Move::Attack(vec![])));
    assert!(kaito.is_some() && matches!(l.complete(&[(bear, kaito)], &[]), Ok(Move::Attack(a)) if a.len() == 1), "{asks:?}");
}

/// With another creature beside it there is a choice; one that leaves the
/// Juggernaut at home is put right, and counted, and that is all.
#[test]
fn who_must_attack_is_added() {
    let mut l = at(side(&[], &["Mountain", "Juggernaut", "Runeclaw Bear"]), side(&[], &["Mountain"]), vec![attack()]);
    assert_eq!(l.waiting(), Waiting::DeclareAttackers);
    let Ok(Move::Attack(sent)) = l.declare(&[], &[]) else { panic!("an attack") };
    assert_eq!((sent.len(), l.counts.repaired, l.counts.unknown.len()), (1, 1, 0));
}

/// Marvin has the crew abilities of two Vehicles that are creatures, crew 1 and crew 3: two
/// options that must not look the same.
#[test]
fn two_ways_to_crew_the_same_thing_are_told_apart() {
    let l = at(side(&[], &["Marvin, Murderous Mimic", "March of the Machines", "Smuggler's Copter", "Ballista Charger", "Craw Wurm"]), side(&[], &[]), vec![]);
    assert_eq!(l.waiting(), Waiting::Priority);
    let of = |a: &Act| match a {
        Act::Activate { source, .. } | Act::Crew { of: source, with: None } => name(&l, *source),
        _ => String::new(),
    };
    let marvin: Vec<Act> = acts(&l).into_iter().filter(|a| of(a).starts_with("Marvin")).collect();
    assert!(matches!(marvin[..], [Act::Activate { .. }, Act::Crew { with: None, .. }] | [Act::Crew { with: None, .. }, Act::Activate { .. }]), "{marvin:?}");
    assert!(l.counts.unknown.is_empty(), "{:?}", l.counts.unknown);
}

/// Two creatures that can't attack or block alone can do it together: that is a choice,
/// though neither has one by itself. One of them has none.
#[test]
fn two_that_do_nothing_alone_are_asked_together() {
    let two = ["Jackal Familiar", "Jackal Familiar"];
    let mut l = at(side(&["Shock"], &["Mountain", "Runeclaw Bear"]), side(&["Shock"], &["Mountain", two[0], two[1]]), vec![attack(), Do::Attack(vec!["Runeclaw Bear".into()])]);
    while l.waiting() == Waiting::Priority {
        l.take(&l.options()[0].mv.clone()).expect("pass");
        l.settle(1000);
    }
    assert_eq!((l.waiting(), step(&l)), (Waiting::DeclareBlockers, Step::DeclareBlockers));
    let asks = mtg_aky::from_aky::declare(&l).asks;
    assert_eq!((asks.len(), asks[0].1.len(), &asks[0].1), (2, 1, &asks[1].1));
    let bear = asks[0].1[0];
    let blocks = asks.iter().map(|a| (a.0, bear.expect("the attacker"))).collect::<Vec<_>>();
    assert_eq!(l.complete(&[], &blocks[..1]), Ok(Move::Block(vec![])), "one alone stays out");
    assert!(matches!(l.declare(&[], &blocks), Ok(Move::Block(b)) if b.len() == 2));
    assert_eq!(l.counts.repaired, 0);

    let l = at(side(&[], &two), side(&[], &[]), vec![attack()]);
    assert_eq!(l.waiting(), Waiting::DeclareAttackers);
    let l = at(side(&[], &two[..1]), side(&["Shock"], &["Mountain"]), vec![Do::PassTo("EndCombat".into())]);
    assert_eq!(l.counts.attackers, [0, 0], "nothing to ask");
}

/// One creature can't block a menace attacker alone. The layer asks (the question
/// of steps is `Declaration`'s), and the caller declares nothing.
#[test]
fn a_lone_blocker_and_menace() {
    let mut l = at(side(&[], &["Swamp", "Crypt Feaster"]), side(&["Shock"], &["Mountain", "Runeclaw Bear"]), vec![attack(), Do::Attack(vec!["Crypt Feaster".into()])]);
    while l.waiting() == Waiting::Priority {
        l.take(&l.options()[0].mv.clone()).expect("pass");
        l.settle(1000);
    }
    assert_eq!(l.waiting(), Waiting::DeclareBlockers);
    assert_eq!((l.declare_nothing(), l.counts.repaired), (Ok(Move::Block(vec![])), 0));
}

/// Omniscience: one option to cast the card, then for free or not, in phase's order
/// (`tests/reader.rs` compares it).
#[test]
fn the_way_to_cast_is_asked_after_the_card() {
    let mut l = at(side(&["Shock"], &["Mountain", "Omniscience"]), side(&[], &["Forest"]), vec![]);
    let casts: Vec<_> = l.options().iter().filter(|o| matches!(o.act, Act::Cast(_))).cloned().collect();
    assert_eq!(casts.len(), 1);
    assert!(matches!(&casts[0].mv, Move::Way(w) if w.len() == 2));
    l.take(&casts[0].mv).expect("a cast");
    assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::CastingVariantChoice));
    assert_eq!(acts(&l), [Act::CastVariant(0), Act::CastVariant(1)]);
    for (way, tapped) in [(0, false), (1, true)] {
        let mut l = l.clone();
        l.take(&l.options()[way].mv.clone()).expect("a way");
        assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::TargetSelection));
        let at_me = l.options().iter().find(|o| o.act == Act::Target(Some(Tgt::Player(0)))).expect("me").mv.clone();
        l.take(&at_me).expect("a target");
        let s = l.engine.state();
        let mountain = s.battlefield.iter().find(|o| s.name_of(**o) == "Mountain").expect("the land");
        assert_eq!(s.objects[*mountain].tapped, tapped, "way {way}");
    }
}

/// Two Forests and two Islands in the library: one option each and none, sorted,
/// naming the copy with the lowest number wherever it lies.
#[test]
fn a_search_does_not_tell_where_a_card_lies() {
    let search = |library: &[&str]| {
        let me = Side { library: library.iter().map(|x| x.to_string()).collect(), ..side(&["Campus Guide"], &["Forest", "Forest"]) };
        at(me, side(&[], &["Forest"]), vec![Do::Cast("Campus Guide".into()), Do::Yes])
    };
    for library in [["Forest", "Island", "Island", "Forest"], ["Island", "Forest", "Forest", "Island"]] {
        let l = search(&library);
        assert_eq!(l.waiting(), Waiting::SearchChoice);
        let acts = acts(&l);
        assert_eq!((acts.len(), &acts[0]), (3, &Act::Select(vec![])));
        assert!(acts.windows(2).all(|w| w[0] < w[1]));
        let s = mtg_aky::eng::shown(&l.engine);
        for a in &acts[1..] {
            let Act::Select(c) = a else { panic!("{a:?}") };
            let (id, n) = (c[0], name(&l, c[0]));
            let lowest = s.players[0].library.iter().filter(|&&o| s.name_of(o) == n).filter_map(|&o| l.id(s, o)).min();
            assert_eq!(lowest, Some(id), "{n}");
        }
    }
}

/// The same in a library that was shuffled since the cards were numbered: before that the
/// copy nearest the top has the lowest number anyway, and naming it would go unseen.
#[test]
fn a_shuffled_library_does_not_tell_either() {
    let mut hidden = 0;
    for first in ["Forest", "Island", "Swamp"] {
        let library = ["Forest", "Island", "Swamp"].iter().cycle().take(18).map(|x| x.to_string()).collect();
        let me = Side { library, ..side(&["Campus Guide", "Campus Guide"], &["Forest", "Forest", "Forest", "Forest"]) };
        let guide = || [Do::Cast("Campus Guide".into()), Do::Yes];
        let l = at(me, side(&[], &["Forest"]), guide().into_iter().chain([Do::Select(first.into()), Do::Resolve]).chain(guide()).collect());
        assert_eq!((l.waiting(), l.options().len()), (Waiting::SearchChoice, 4), "{first}");
        let s = mtg_aky::eng::shown(&l.engine);
        for a in &acts(&l)[1..] {
            let Act::Select(c) = a else { panic!("{a:?}") };
            let n = name(&l, c[0]);
            // The top of the library is its end.
            let copies: Vec<_> = s.players[0].library.iter().rev().filter(|&&o| s.name_of(o) == n).map(|&o| l.id(s, o).expect("a number")).collect();
            assert_eq!(copies.iter().min(), Some(&c[0]), "{n}");
            hidden += u32::from(copies[0] != c[0]);
        }
    }
    assert!(hidden >= 3, "only {hidden} of 9 would show it");
}

/// "Tap ten untapped Elves you control": one at a time, as every cost of several cards,
/// each under the name phase has for the whole set; what needs no choice isn't asked.
#[test]
fn ten_elves_are_tapped_one_by_one() {
    let board: Vec<&str> = ["Llanowar Elves"; 5].into_iter().chain(["Dwynen's Elite"; 4]).chain(["Elvish Archdruid"; 3]).chain(["Lathril, Blade of the Elves", "Forest"]).collect();
    let mut l = at(side(&["Giant Growth"], &board), side(&[], &["Forest"]), vec![Do::Activate("Lathril, Blade of the Elves".into())]);
    let mut asked = 0;
    while l.waiting() == Waiting::PayCost {
        let one = |a: &Act| matches!(a, Act::Select(c) if c.len() == 1);
        assert!(acts(&l).iter().all(one) && l.options().len() == 12 - asked, "{:?}", acts(&l));
        l.take(&l.options()[0].mv.clone()).expect("taken");
        assert_eq!(l.settle(1000), Status::Ask(0));
        asked += 1;
    }
    assert!((2..=10).contains(&asked), "{asked} questions");
    assert!(l.counts.unknown.is_empty(), "{:?}", l.counts.unknown);
    let s = mtg_aky::eng::shown(&l.engine);
    assert_eq!(s.battlefield.iter().filter(|&&o| s.objects[o].tapped).count(), 11, "ten and Lathril");
}

/// The types of my deck and of the board, no others; the rest are counted.
#[test]
fn creature_types_that_matter_are_offered() {
    let l = at(side(&["Banner of Kinship"], &["Forest", "Forest", "Forest", "Forest", "Forest", "Llanowar Elves"]), side(&[], &["Healer's Hawk"]),
        vec![Do::Cast("Banner of Kinship".into())]);
    assert_eq!(l.waiting(), Waiting::NamedChoice);
    let names: Vec<_> = acts(&l).into_iter().map(|a| if let Act::Named(t) = a { t.0 } else { panic!("{a:?}") }).collect();
    assert_eq!(names, ["Bird", "Druid", "Elf"], "by text, as every list");
    assert!(l.counts.cut.values().sum::<u32>() > 300);
}

/// The first of two copies kills the token that the second copy, too, is aimed at: its
/// target may be kept, but there is nothing left to name. The view must do without.
#[test]
fn a_copy_may_keep_a_target_that_is_no_more() {
    let field = ["Mountain", "Mountain", "Mountain", "Thousand-Year Storm", "Thousand-Year Storm", "Runeclaw Bear"];
    let mut l = at(side(&["Dragon Fodder", "Shock"], &field), side(&[], &[]), vec![Do::Cast("Dragon Fodder".into()), Do::Number(0), Do::Resolve, Do::Cast("Shock".into()), Do::Target("Goblin".into())]);
    let mut asked = Vec::new();
    while !l.engine.state().stack.is_empty() {
        let (w, options) = (l.waiting(), l.options().to_vec());
        if w == Waiting::CopyRetarget {
            asked.push(options.iter().filter(|o| o.act == Act::Target(None)).count());
            let view = mtg_aky::from_aky::view(&l, &std::sync::Arc::new(Vec::new()));
            assert_eq!(view.options.len(), options.len());
        }
        // The first option of the engine keeps the target.
        let keep = options.iter().find(|o| o.mv == Move::Engine(0)).unwrap_or(&options[0]);
        l.take(&keep.mv).expect("it was offered");
        assert!(matches!(l.settle(1000), Status::Ask(_)));
    }
    assert_eq!(asked, [0, 1], "the first copy has its Goblin, the second none");
}

/// Two faces that are both lands: the card first, then the face.
#[test]
fn a_card_with_two_lands_is_played_by_either_face() {
    for (back, played) in [(false, "Barkchannel Pathway"), (true, "Tidechannel Pathway")] {
        let mut l = at(side(&["Barkchannel Pathway"], &[]), side(&[], &[]), vec![Do::Play("Barkchannel Pathway".into())]);
        assert_eq!((l.waiting(), acts(&l)), (Waiting::ModalFaceChoice, vec![Act::ModalFace(false), Act::ModalFace(true)]));
        let mv = l.options().iter().find(|o| o.act == Act::ModalFace(back)).expect("listed").mv.clone();
        l.take(&mv).expect("it was offered");
        let s = l.engine.state();
        assert_eq!(s.battlefield.iter().map(|o| s.name_of(*o)).collect::<Vec<_>>(), [played]);
    }
}

/// "Put one onto the battlefield and the other into your hand": which of two equal Forests
/// is no question.
#[test]
fn which_of_two_equal_cards_found_is_not_asked() {
    let l = at(Side { library: vec!["Forest".into(); 7], ..side(&["Nissa's Pilgrimage"], &["Forest"; 3]) }, side(&[], &[]),
        vec![Do::Cast("Nissa's Pilgrimage".into()), Do::Resolve, Do::Select("Forest".into()), Do::Select("Forest".into())]);
    assert_ne!(l.waiting(), Waiting::SearchChoice, "{:?}", l.options());
    let s = l.engine.state();
    assert_eq!((s.players[0].hand.len(), s.battlefield.len()), (1, 4));
}

/// "Choose a card name" has names for options, not cards.
#[test]
fn a_card_name_is_a_name() {
    let l = at(side(&["Pithing Needle"], &["Plains"]), side(&[], &["Bomat Courier"]), vec![Do::Cast("Pithing Needle".into()), Do::Resolve]);
    assert_eq!(l.waiting(), Waiting::NamedChoice);
    assert!(acts(&l).iter().any(|a| matches!(a, Act::Named(t) if t.0 == "Bomat Courier")) && acts(&l).iter().all(|a| matches!(a, Act::Named(_))), "{:?}", acts(&l));
    assert!(l.counts.unknown.is_empty(), "{:?}", l.counts.unknown);
}

/// An ability a card in the hand is given is offered, though the card doesn't list it.
#[test]
fn an_ability_given_to_a_card_in_the_hand() {
    let l = at(side(&["Forest"], &["Tectonic Reformation", "Mountain", "Mountain", "Mountain"]), side(&[], &[]), vec![]);
    assert!(acts(&l).iter().any(|a| matches!(a, Act::Activate { source, .. } if name(&l, *source) == "Forest")), "{:?}", acts(&l));
}

/// Every type of either side is there, a token's too; a changeling, which has them all,
/// counts for the one it is printed with.
#[test]
fn creature_types_of_both_sides_and_of_tokens() {
    let mine = ["Mountain", "Mountain", "Mountain", "Mountain", "Mountain", "Mountain", "Mountain", "Llanowar Elves", "Healer's Hawk", "Walking Corpse"];
    let l = at(side(&["Dragon Fodder", "Banner of Kinship"], &mine), side(&[], &["Woodland Changeling", "Runeclaw Bear"]),
        vec![Do::Cast("Dragon Fodder".into()), Do::Resolve, Do::Cast("Banner of Kinship".into()), Do::Resolve]);
    let names: Vec<_> = acts(&l).into_iter().map(|a| if let Act::Named(t) = a { t.0 } else { panic!("{a:?}") }).collect();
    assert_eq!(names, ["Bear", "Bird", "Druid", "Elf", "Goblin", "Shapeshifter", "Zombie"]);
}

/// Who chooses for another chooses from the other's types: "my deck" is the deck of the
/// player whose card it is.
#[test]
fn creature_types_of_a_player_who_is_controlled() {
    let forests = ["Forest"; 5];
    let opp = Side { library: vec!["Llanowar Elves".into(); 9], ..side(&["Banner of Kinship"], &forests) };
    let l = at(Side { library: vec!["Runeclaw Bear".into(); 7], ..side(&[], &["Mindslaver", "Plains", "Plains", "Plains", "Plains"]) }, opp,
        vec![Do::Activate("Mindslaver".into()), Do::Target("opp".into()), Do::Resolve, Do::Cast("Banner of Kinship".into()), Do::Resolve]);
    assert_eq!((l.waiting(), mtg_aky::eng::seat(&l.engine)), (Waiting::NamedChoice, Some(0)));
    let names: Vec<_> = acts(&l).into_iter().map(|a| if let Act::Named(t) = a { t.0 } else { panic!("{a:?}") }).collect();
    assert_eq!(names, ["Druid", "Elf"]);
}

/// With one type to choose from, or none that matters, nothing is asked; what is left out
/// is counted all the same.
#[test]
fn a_creature_type_chosen_without_a_question_is_counted() {
    for (creatures, chosen) in [(&["Healer's Hawk"][..], "Bird"), (&[], "Advisor")] {
        let field: Vec<&str> = ["Forest"; 5].into_iter().chain(creatures.iter().copied()).collect();
        let l = at(side(&["Banner of Kinship"], &field), side(&[], &[]), vec![Do::Cast("Banner of Kinship".into()), Do::Resolve]);
        let s = l.engine.state();
        let banner = s.battlefield.iter().find(|x| s.name_of(**x) == "Banner of Kinship").expect("it is there");
        assert!(matches!(s.objects[*banner].chosen, antikythera_core::state::Chosen::Subtype(t) if s.pool.subtype_name(t) == chosen), "{:?}", s.objects[*banner].chosen);
        assert!(l.counts.cut.values().sum::<u32>() > 300, "{:?}", l.counts.cut);
    }
}

/// A dealt world asks the same: the options are listed from the world itself.
#[test]
fn a_world_asks_the_same_question() {
    for p in positions() {
        let l = p.to_aky(None).unwrap_or_else(|e| panic!("{}: {e}", p.name));
        let Some(seat) = mtg_aky::eng::seat(&l.engine) else { panic!("{}", p.name) };
        for seed in 0..5 {
            let w = l.deal(seat, seed).unwrap_or_else(|e| panic!("{}: {e}", p.name));
            assert_eq!((w.waiting(), w.options()), (l.waiting(), l.options()), "{} seed {seed}", p.name);
        }
    }
}

/// The opponent's face-down creature is dealt another card, but it is the creature that is
/// there to be seen: the options name it by the same number, in the same order, and that
/// number leads to it.
#[test]
fn a_face_down_creature_keeps_its_number_in_a_dealt_world() {
    let l = at(side(&["Soul Summons"], &["Plains", "Plains", "Llanowar Elves"]), side(&["Shock"], &["Mountain", "Runeclaw Bear"]),
        vec![Do::Cast("Soul Summons".into()), Do::Resolve, Do::PassTo("Upkeep".into()), Do::Cast("Shock".into())]);
    assert_eq!((l.waiting(), l.options().len()), (Waiting::TargetSelection, 5));
    let down = |l: &Layer| {
        let s = mtg_aky::eng::shown(&l.engine);
        let id = *s.battlefield.iter().find(|x| s.pool.is_face_down(s.objects[**x].def)).expect("a face-down creature");
        (l.id(s, id).expect("a number"), l.object(s, l.id(s, id).unwrap()) == Some(id), s.objects[id].serial)
    };
    let mut other_cards = 0;
    for seed in 0..40 {
        let world = l.deal(1, seed).expect("a world");
        assert_eq!(world.options(), l.options(), "seed {seed}");
        assert_eq!((down(&world).0, down(&world).1), (down(&l).0, true));
        other_cards += u32::from(down(&world).2 != down(&l).2);
        // A world of a world, and every card has a number of its own still.
        let again = world.deal(1, seed + 1).expect("a world");
        assert_eq!(again.options(), l.options());
        let s = again.engine.state();
        let numbers: std::collections::BTreeSet<_> = s.objects.iter().map(|(id, _)| again.id(s, id).expect("a number")).collect();
        assert_eq!(numbers.len(), s.objects.len());
        assert!(numbers.iter().all(|n| again.object(s, *n).and_then(|o| again.id(s, o)) == Some(*n)));
    }
    assert!(other_cards > 30, "{other_cards}");
}

/// What a world holds follows from what the seat knows and the seed. Two worlds
/// of one game know the same, so dealing either with a seed gives one world: were
/// the unknown cards shuffled from where they really lie, it would not.
#[test]
fn a_world_tells_nothing_of_the_true_one() {
    let hidden = |l: &Layer| {
        let s = mtg_aky::eng::shown(&l.engine);
        s.players.iter().map(|p| (p.hand.iter().map(|&o| s.name_of(o).to_string()).collect::<Vec<_>>(), p.library.iter().map(|&o| s.name_of(o).to_string()).collect::<Vec<_>>())).collect::<Vec<_>>()
    };
    let library = ["Shock", "Forest", "Runeclaw Bear", "Craw Wurm", "Healer's Hawk", "Pacifism", "Island", "Swamp"].map(String::from).to_vec();
    let opp = Side { library, ..side(&["Giant Growth", "Serra Angel", "Abrade"], &["Forest"]) };
    let l = at(side(&["Shock"], &["Mountain"]), opp, vec![]);
    let deal = |l: &Layer, seed| l.deal(0, seed).expect("a world");
    let (a, b) = (deal(&l, 1), deal(&l, 2));
    assert_ne!(hidden(&a), hidden(&b), "the seed counts");
    assert_ne!(hidden(&a), hidden(&l), "and something is dealt");
    for seed in 3..20 {
        assert_eq!(hidden(&deal(&a, seed)), hidden(&deal(&b, seed)), "seed {seed}");
        assert_eq!(hidden(&deal(&a, seed)), hidden(&deal(&l, seed)), "seed {seed}");
    }
}

/// A look-ahead copy lists no options, but its moves are the same ones.
#[test]
fn looking_ahead_sees_the_same_moves() {
    for p in positions() {
        let l = p.to_aky(None).unwrap_or_else(|e| panic!("{}: {e}", p.name));
        let mut a = l.look_ahead();
        assert_eq!(a.settle(1000), Status::Ask(mtg_aky::eng::seat(&l.engine).expect("a question")), "{}", p.name);
        let (mut ours, theirs) = (l.options().iter().map(|o| o.mv.clone()).collect::<Vec<_>>(), a.moves());
        ours.retain(|m| !theirs.contains(m));
        assert_eq!((ours, l.options().len()), (vec![], theirs.len()), "{}", p.name);
    }
}

/// Takes the option that names this card.
fn select(l: &mut Layer, card: &str) {
    let of = |a: &Act| matches!(a, Act::Select(c) if c.len() == 1 && name(l, c[0]) == card);
    let mv = l.options().iter().find(|o| of(&o.act)).unwrap_or_else(|| panic!("no {card} in {:?}", l.options())).mv.clone();
    l.take(&mv).expect("taken");
    assert!(matches!(l.settle(1000), Status::Ask(_)));
}

fn named(l: &Layer) -> Vec<Vec<String>> {
    let mut v: Vec<Vec<String>> = acts(l).iter().map(|a| if let Act::Select(c) = a { c.iter().map(|c| name(l, *c)).collect() } else { panic!("{a:?}") }).collect();
    v.sort();
    v
}

fn position(name: &str) -> Layer {
    let p = positions().into_iter().find(|p| p.name == name).unwrap_or_else(|| panic!("no position {name}"));
    p.to_aky(None).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Three creatures could be sacrificed: one option to use the ability, then which.
#[test]
fn an_ability_is_one_option_and_then_its_payment() {
    let board = ["Forest", "Ravenous Amulet", "Llanowar Elves", "Runeclaw Bear", "Craw Wurm"];
    let mut l = at(side(&[], &board), side(&[], &["Forest"]), vec![]);
    let amulet: Vec<_> = l.options().iter().filter(|o| matches!(o.act, Act::Activate { source, .. } if name(&l, source) == "Ravenous Amulet")).cloned().collect();
    assert_eq!(amulet.len(), 1, "{:?}", l.options());
    l.take(&amulet[0].mv).expect("an ability");
    assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::PayCost));
    assert_eq!(named(&l), [["Craw Wurm"], ["Llanowar Elves"], ["Runeclaw Bear"]]);
    select(&mut l, "Craw Wurm");
    let s = mtg_aky::eng::shown(&l.engine);
    assert!(s.players[0].graveyard.iter().any(|&o| s.name_of(o) == "Craw Wurm"));
}

/// Two to discard: one question each, the second without the first card.
#[test]
fn two_cards_are_discarded_one_at_a_time() {
    let mut l = position("they discard two, one by one");
    assert_eq!((l.waiting(), named(&l)), (Waiting::DiscardChoice, vec![vec!["Forest".to_string()], vec!["Runeclaw Bear".into()], vec!["Shock".into()]]));
    select(&mut l, "Shock");
    assert_eq!((l.waiting(), named(&l)), (Waiting::DiscardChoice, vec![vec!["Forest".to_string()], vec!["Runeclaw Bear".into()]]));
    select(&mut l, "Forest");
    assert_eq!(l.waiting(), Waiting::Priority);
}

/// Every subset can stay on top; an option names the cards that stay, not those that go.
#[test]
fn surveil_two_keeps_any_of_them() {
    let mut l = position("surveil two");
    assert_eq!(l.waiting(), Waiting::SurveilChoice);
    let all = named(&l);
    assert_eq!(all.len(), 4, "{all:?}");
    assert!(all.contains(&vec![]) && all.contains(&vec!["Shock".into()]) && all.contains(&vec!["Runeclaw Bear".into()]));
    select(&mut l, "Shock");
    let s = mtg_aky::eng::shown(&l.engine);
    let names = |v: &[antikythera_core::ids::ObjId]| v.iter().map(|&o| s.name_of(o).to_string()).collect::<Vec<_>>();
    assert_eq!(names(&s.players[0].library).last().map(String::as_str), Some("Shock"));
    let grave: Vec<_> = s.players[0].graveyard.iter().map(|&o| s.name_of(o).to_string()).collect();
    assert_eq!(grave, ["Runeclaw Bear"]);
}

/// Three triggers at once: three options, then two, and each names the whole order as far
/// as it is made.
#[test]
fn three_triggers_are_ordered_one_by_one() {
    let board = ["Mountain", "Tatyova, Benthic Druid", "Spitfire Lagac", "Spitfire Lagac"];
    let mut l = at(side(&["Forest", "Shock"], &board), side(&[], &["Forest"]), vec![Do::Play("Forest".into())]);
    assert_eq!(l.waiting(), Waiting::OrderTriggers);
    assert_eq!(acts(&l), [vec![0], vec![1], vec![2]].map(Act::OrderTriggers));
    l.take(&l.options()[1].mv.clone()).expect("the second first");
    assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::OrderTriggers));
    assert_eq!(acts(&l), [vec![1, 0, 2], vec![1, 2, 0]].map(Act::OrderTriggers));
    l.take(&l.options()[0].mv.clone()).expect("an order");
    l.settle(1000);
    assert_eq!((l.waiting(), l.engine.state().stack.len()), (Waiting::Priority, 3));
}

/// The target of the first trigger makes another one trigger (Heartfire Hero), which joins
/// those still to be ordered: the order is named anew, from the triggers that are left.
#[test]
fn a_trigger_that_comes_while_the_others_are_ordered() {
    let board = ["Mountain", "Training Regimen", "Siege Veteran", "Luminarch Aspirant", "Heartfire Hero"];
    let mut l = at(side(&["Shock"], &board), side(&[], &["Forest"]), vec![Do::PassTo("BeginCombat".into())]);
    let mut asked = Vec::new();
    while l.waiting() != Waiting::Priority {
        let (w, options) = (l.waiting(), l.options().to_vec());
        let pick = match w {
            Waiting::OrderTriggers => {
                asked.push(acts(&l).into_iter().map(|a| if let Act::OrderTriggers(o) = a { o } else { panic!("{a:?}") }).collect::<Vec<_>>());
                0
            }
            Waiting::TriggerTargetSelection => options.iter().position(|o| matches!(o.act, Act::Target(Some(Tgt::Card(c))) if name(&l, c) == "Heartfire Hero")).expect("mine"),
            w => panic!("{w:?}"),
        };
        l.take(&options[pick].mv).expect("it was offered");
        l.settle(1000);
    }
    // Three; two and the Hero's, begun anew; then what is left.
    assert_eq!(asked, [vec![vec![0], vec![1], vec![2]], vec![vec![0], vec![1], vec![2]], vec![vec![0, 1, 2], vec![0, 2, 1]]]);
    assert_eq!(l.engine.state().stack.len(), 4);
}

/// "Search ... for a card" has to find one: no option to take none.
#[test]
fn a_search_for_any_card_has_no_way_out() {
    let me = Side { library: ["Forest", "Island", "Forest"].map(String::from).to_vec(), ..side(&["Grim Tutor"], &["Swamp", "Swamp", "Swamp"]) };
    let l = at(me, side(&[], &["Forest"]), vec![Do::Cast("Grim Tutor".into()), Do::Resolve]);
    assert_eq!((l.waiting(), named(&l)), (Waiting::SearchChoice, vec![vec!["Forest".to_string()], vec!["Island".into()]]));
}

/// "Unless that player sacrifices a creature or pays 3 life": the branches by phase's
/// numbers, and each does what it says.
#[test]
fn an_unless_with_a_sacrifice_or_life_does_what_it_says() {
    for (k, act) in [Act::UnlessBranch(None), Act::UnlessBranch(Some(0)), Act::UnlessBranch(Some(2))].into_iter().enumerate() {
        let mut l = at(side(&["Shock"], &["Mountain", "Runeclaw Bear"]), side(&[], &["Swamp", "Indulgent Tormentor"]), vec![Do::PassTo("Upkeep".into()), Do::Resolve]);
        assert_eq!((l.waiting(), acts(&l).len(), &acts(&l)[k]), (Waiting::UnlessPaymentChooseCost, 3, &act));
        let hand = l.engine.state().players[1].hand.len();
        l.take(&l.options()[k].mv.clone()).expect("it was offered");
        // (Which creature: there is one.)
        while l.engine.mid_decision() {
            l.take(&Move::Engine(0)).expect("the bear");
        }
        let s = l.engine.state();
        let bear = s.battlefield.iter().any(|o| s.name_of(*o) == "Runeclaw Bear");
        assert_eq!((s.players[1].hand.len() - hand, bear, s.players[0].life), [(1, true, 20), (0, false, 20), (0, true, 17)][k], "{act:?}");
    }
}

/// Ward: pay or not. Paying lets the spell go on.
#[test]
fn ward_asks_whether_to_pay() {
    // The second Shock keeps the turn from running on without a question.
    let mut l = at(side(&["Shock", "Shock"], &["Mountain", "Mountain", "Mountain", "Mountain"]), side(&[], &["Island", "Tolarian Terror"]),
        vec![Do::Cast("Shock".into()), Do::Target("Tolarian Terror".into()), Do::Resolve]);
    assert_eq!((l.waiting(), acts(&l)), (Waiting::UnlessPayment, vec![Act::PayUnless(false), Act::PayUnless(true)]));
    let pay = l.options().iter().find(|o| o.act == Act::PayUnless(true)).expect("paying").mv.clone();
    l.take(&pay).expect("paid");
    while !l.engine.state().stack.is_empty() {
        assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::Priority));
        l.take(&l.options().iter().find(|o| o.act == Act::Pass).expect("a pass").mv.clone()).expect("passed");
    }
    let s = l.engine.state();
    let terror = s.battlefield.iter().find(|&&o| s.name_of(o) == "Tolarian Terror").expect("the creature");
    assert_eq!(s.objects[*terror].damage, 2, "Shock has resolved");
}

/// Flamewake Phoenix comes back for {R}: whoever can't pay isn't asked.
#[test]
fn what_cannot_be_paid_is_not_asked() {
    for (land, asked) in [("Mountain", true), ("Forest", false)] {
        let me = Side { graveyard: vec!["Flamewake Phoenix".into()], ..side(&["Shock", "Giant Growth"], &[land, "Craw Wurm"]) };
        let mut l = at(me, side(&[], &["Forest"]), vec![]);
        let mut seen = false;
        while l.settle(1000) == Status::Ask(0) && matches!(step(&l), Step::PreCombatMain | Step::BeginCombat) {
            seen |= matches!(l.waiting(), Waiting::OptionalEffectChoice | Waiting::UnlessPayment);
            let mv = l.options().iter().find(|o| o.act == Act::Pass).unwrap_or(&l.options()[0]).mv.clone();
            l.take(&mv).expect("taken");
        }
        assert_eq!(seen, asked, "{land}");
    }
}

/// "Choose two": each two is one option, naming the printed modes.
#[test]
fn two_modes_are_one_option() {
    let l = at(side(&["Kolaghan's Command", "Shock"], &["Swamp", "Mountain", "Mountain"]), side(&["Shock"], &["Forest", "Runeclaw Bear", "Swiftfoot Boots"]), vec![Do::Cast("Kolaghan's Command".into())]);
    assert_eq!(l.waiting(), Waiting::ModeChoice);
    let acts = acts(&l);
    assert!(acts.iter().all(|a| matches!(a, Act::Modes(m) if m.len() == 2 && m[0] < m[1] && m[1] < 4)), "{acts:?}");
    // No creature card lies in the graveyard, so its first mode has no target.
    assert_eq!(acts, [vec![1, 2], vec![1, 3], vec![2, 3]].map(Act::Modes));
}

/// Two can block a menace attacker together, and one alone is put right.
#[test]
fn two_block_a_menace_attacker() {
    let there = || {
        let mut l = at(side(&[], &["Swamp", "Crypt Feaster"]), side(&[], &["Mountain", "Runeclaw Bear", "Llanowar Elves"]), vec![attack(), Do::Attack(vec!["Crypt Feaster".into()])]);
        while l.waiting() == Waiting::Priority {
            l.take(&l.options()[0].mv.clone()).expect("pass");
            l.settle(1000);
        }
        assert_eq!(l.waiting(), Waiting::DeclareBlockers);
        let d = mtg_aky::from_aky::declare(&l);
        let asks: Vec<_> = d.asks.iter().map(|(b, at)| (*b, at[0].expect("the attacker"))).collect();
        assert_eq!(asks.len(), 2);
        (l, asks)
    };
    let (mut l, asks) = there();
    let Ok(Move::Block(sent)) = l.declare(&[], &asks) else { panic!("a block") };
    assert_eq!((sent.len(), l.counts.repaired), (2, 0));
    let (mut l, asks) = there();
    let Ok(Move::Block(sent)) = l.declare(&[], &asks[..1]) else { panic!("a block") };
    assert_eq!((sent.len() != 1, l.counts.repaired), (true, 1));
}

/// Turn 1's draw step isn't there on phase: nobody is asked in it.
#[test]
fn the_first_draw_step_is_silent() {
    let (mut l, _) = games::start(1, false);
    while l.settle(1000) != Status::Over(None) && l.engine.state().turn_number <= 1 {
        assert!(l.waiting() == Waiting::MulliganDecision || step(&l) != Step::Draw, "asked in {:?}", step(&l));
        let mv = l.options().iter().find(|o| matches!(o.act, Act::Pass | Act::Mulligan { again: false })).map(|o| o.mv.clone());
        match mv {
            Some(mv) => drop(l.take(&mv).expect("taken")),
            None => {
                let mv = l.options()[0].mv.clone();
                l.take(&mv).expect("taken");
            }
        }
    }
    assert!(l.counts.silent >= 2);
}

/// Thirteen creatures: the cheap way is a question after the card, as phase's
/// optional cost, and each player sacrifices one at a time.
#[test]
fn the_edict_is_cheap_at_a_full_table() {
    let mut l = position("the cheap way for a full table");
    let casts: Vec<_> = l.options().iter().filter(|o| matches!(o.act, Act::Cast(_))).cloned().collect();
    assert_eq!(casts.len(), 1);
    l.take(&casts[0].mv).expect("a cast");
    assert_eq!((l.settle(1000), l.waiting(), acts(&l)), (Status::Ask(0), Waiting::OptionalCostChoice, vec![Act::OptionalCost(0), Act::OptionalCost(1)]));
    let untapped = |l: &Layer| { let s = l.engine.state(); s.battlefield.iter().filter(|&&o| s.objects[o].controller.0 == 0 && s.name_of(o) == "Swamp" && !s.objects[o].tapped).count() };
    let mut dear = l.clone();
    l.take(&l.options()[0].mv.clone()).expect("the cheap way");
    dear.take(&dear.options()[1].mv.clone()).expect("the printed cost");
    assert_eq!((untapped(&l), untapped(&dear)), (4, 0));
}

/// Vehicles, mounts and stations aren't in FDN; their questions have names all the same.
#[test]
fn crew_and_station_name_the_creature() {
    for (card, w) in [("Smuggler's Copter", Waiting::CrewVehicle), ("The Seriema", Waiting::StationTarget)] {
        let mut l = at(side(&[], &["Forest", card, "Runeclaw Bear", "Craw Wurm"]), side(&[], &["Forest"]), vec![]);
        let ways: Vec<_> = l.options().iter().filter(|o| matches!(o.act, Act::Crew { with: None, .. } | Act::Station { with: None, .. })).cloned().collect();
        assert_eq!(ways.len(), 1, "{card}: {:?}", l.options());
        l.take(&ways[0].mv).expect("an ability");
        assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), w), "{card}: {:?}", l.options());
        assert!(l.options().iter().all(|o| matches!(o.act, Act::Crew { with: Some(_), .. } | Act::Station { with: Some(_), .. })), "{:?}", l.options());
        assert!(l.counts.unknown.is_empty(), "{:?}", l.counts.unknown);
    }
}

/// Liliana's last ability: the opponent keeps one permanent of each type, asked type by
/// type, and only where there is a choice.
#[test]
fn what_to_keep_is_asked_type_by_type() {
    let lili = "Liliana, Dreadhorde General";
    let their = side(&[], &["Forest", "Island", "Heraldic Banner", "Runeclaw Bear", "Craw Wurm"]);
    let mut p = Position::new(side(&[], &["Swamp", lili]), their, vec![Do::ActivateNth(lili.into(), 2), Do::Resolve]);
    p.more[0].counters = vec![(lili.into(), "loyalty".into(), 9)];
    let mut l = p.to_aky(None).unwrap_or_else(|e| panic!("{e}"));
    for (both, kept) in [(["Craw Wurm", "Runeclaw Bear"], "Runeclaw Bear"), (["Forest", "Island"], "Island")] {
        assert_eq!((mtg_aky::eng::seat(&l.engine), l.waiting()), (Some(1), Waiting::CategoryChoice));
        assert_eq!(named(&l), both.map(|n| vec![n.to_string()]));
        select(&mut l, kept);
    }
    let s = l.engine.state();
    let mut left: Vec<_> = s.battlefield.iter().filter(|&&o| s.objects[o].controller.0 == 1).map(|&o| s.name_of(o)).collect();
    left.sort_unstable();
    assert_eq!((left, l.counts.unknown.len()), (vec!["Heraldic Banner", "Island", "Runeclaw Bear"], 0));
}

/// Questions the rules branch adds (engine-api-changes.md 2, 6, 8, 16, 19), made by hand
/// as it makes them: each has a name, and its options are told apart.
#[test]
fn questions_of_the_rules_branch_have_names() {
    use antikythera_core::decision::{Choice, Decision, DecisionKind};
    let l = at(side(&["Shock"], &["Mountain", "Runeclaw Bear"]), side(&[], &["Forest"]), vec![]);
    let card = |n: &str| mtg_aky::cards::cards().pool.lookup(n).unwrap_or_else(|| panic!("no {n}"));
    let ask = |def: &str, labels: &[&str]| {
        let d = Decision {
            player: antikythera_core::ids::PlayerId(0), kind: DecisionKind::ChooseOption { def: card(def) },
            options: (0..labels.len()).map(Choice::Mode).collect(), labels: labels.iter().map(|l| l.to_string()).collect(),
        };
        let w = mtg_aky::layer::waiting(&l, &d);
        (w, d.options.iter().map(|c| mtg_aky::layer::act(&l, &d, c, w.unwrap_or_else(|w| w))).collect::<Vec<_>>())
    };
    assert_eq!(ask("Think Twice", &["flashback given to it", "flashback its own, {2}{U}"]), (Ok(Waiting::CastingVariantChoice), vec![Act::CastVariant(0), Act::CastVariant(1)]));
    assert_eq!(ask("Quilled Greatwurm", &["remove a stun counter", "remove a +1/+1 counter"]), (Ok(Waiting::RemoveCountersChoice), vec![Act::Branch(0), Act::Branch(1)]));
    let (w, slots) = ask("Muldrotha, the Gravetide", &["cast it as the artifact", "cast it as the creature"]);
    assert_eq!(w, Ok(Waiting::ChoosePermanentTypeSlot));
    let told = |a: &Act| format!("{a:?}");
    assert!(told(&slots[0]).contains("Artifact") && told(&slots[1]).contains("Creature"), "{slots:?}");
    // What nobody foresaw is said, not guessed.
    assert_eq!(ask("Shock", &["this", "that"]).0, Err(Waiting::ChooseOneOfBranch));
}

/// The cards the layer's table names are in the pool under those names.
#[test]
fn the_table_names_real_cards() {
    for n in mtg_aky::layer::cards_named() {
        assert!(mtg_aky::cards::cards().pool.lookup(n).is_some(), "no {n}");
    }
}

/// An Aura put into play without being cast: what it enters attached to, whatever card
/// brought it (a token's copy, a card from the graveyard, one from the library).
#[test]
fn an_aura_that_enters_asks_for_its_host() {
    let swamps = ["Plains"; 6];
    let board: Vec<&str> = swamps.iter().copied().chain(["Runeclaw Bear"]).collect();
    let me = Side { graveyard: vec!["Pacifism".into()], ..side(&["Sun-Blessed Healer"], &board) };
    let mut l = at(me, side(&[], &["Forest", "Craw Wurm"]), vec![Do::Cast("Sun-Blessed Healer".into()), Do::Yes, Do::Resolve]);
    if l.waiting() == Waiting::TriggerTargetSelection {
        l.take(&l.options()[0].mv.clone()).expect("a target");
        while l.settle(1000) == Status::Ask(0) && l.waiting() == Waiting::Priority && !l.engine.state().stack.is_empty() {
            l.take(&l.options().iter().find(|o| o.act == Act::Pass).expect("a pass").mv.clone()).expect("passed");
        }
    }
    assert_eq!(l.waiting(), Waiting::ReturnAsAuraTarget);
    assert!(l.options().iter().all(|o| matches!(o.act, Act::Target(Some(Tgt::Card(_))))) && l.options().len() == 3, "{:?}", l.options());
    assert!(l.counts.unknown.is_empty(), "{:?}", l.counts.unknown);
    let me = Side { library: vec!["Pacifism".into(), "Pacifism".into(), "Pacifism".into()], ..side(&["Genesis Wave"], &["Forest", "Forest", "Forest", "Forest", "Forest", "Runeclaw Bear"]) };
    let mut l = at(me, side(&[], &["Forest", "Craw Wurm"]), vec![Do::Cast("Genesis Wave".into())]);
    while l.waiting() != Waiting::ReturnAsAuraTarget {
        l.take(&l.options().last().expect("options").mv.clone()).expect("taken");
        assert_eq!(l.settle(1000), Status::Ask(0));
    }
    assert_eq!(l.options().len(), 2);
    assert!(l.counts.unknown.is_empty(), "{:?}", l.counts.unknown);
}

/// What DSK asks that FDN doesn't: which card manifests dread, which door, what an Aura put
/// down from the hand enchants. The table names the rest, card by card.
#[test]
fn questions_of_dsk_have_names() {
    let forests = ["Forest"; 6];
    let library = || ["Craw Wurm", "Llanowar Elves", "Forest"].map(String::from).to_vec();
    let me = Side { library: library(), ..side(&["Under the Skin"], &forests) };
    let mut l = at(Side { graveyard: vec!["Runeclaw Bear".into(), "Serra Angel".into()], ..me }, side(&[], &[]), vec![Do::Cast("Under the Skin".into()), Do::Resolve]);
    assert_eq!((l.waiting(), l.options().len()), (Waiting::ManifestDreadChoice, 2));
    l.take(&l.options()[0].mv.clone()).expect("taken");
    assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::OptionalEffectChoice));
    l.take(&l.options().iter().find(|o| o.act == Act::Optional(true)).expect("yes").mv.clone()).expect("taken");
    assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::EffectZoneChoice));
    assert_eq!(l.options().len(), 3, "both, and the card dread was manifested past");
    assert!(l.counts.unknown.is_empty(), "{:?}", l.counts.unknown);

    let l = at(side(&[], &["Marina Vendrell", "Greenhouse // Rickety Gazebo"]), side(&[], &[]), vec![Do::Activate("Marina Vendrell".into()), Do::Resolve]);
    assert_eq!(l.waiting(), Waiting::ChooseRoomDoor);
    assert!(matches!(acts(&l)[..], [Act::Unlock { right: false, .. }, Act::Unlock { right: true, .. }]), "{:?}", acts(&l));
    assert!(l.counts.unknown.is_empty(), "{:?}", l.counts.unknown);
}

/// The same when "exile ... until this leaves" ends, whatever ends it: destroyed, or taken
/// back to the hand. The Aura's owner is asked; another card that comes back asks nothing.
#[test]
fn an_aura_that_comes_back_from_exile_asks_for_its_host() {
    let board = ["Plains", "Plains", "Plains", "Plains", "Plains", "Island", "Island", "Cathar Commando", "Runeclaw Bear", "Craw Wurm"];
    let ends = [
        ("Cathar Commando", vec![Do::Activate("Cathar Commando".into())]),
        ("Boomerang Basics", vec![Do::Cast("Boomerang Basics".into())]),
    ];
    for (how, end) in ends {
        for (exiled, asked) in [("Pacifism", true), ("Serra Angel", false)] {
            let me = side(&["Banishing Light", "Boomerang Basics"], &board);
            let mut moves = vec![Do::Cast("Banishing Light".into()), Do::Resolve, Do::Target(exiled.into()), Do::Resolve];
            moves.extend(end.iter().cloned());
            moves.extend([Do::Target("Banishing Light".into()), Do::Resolve]);
            let mut p = Position::new(me, side(&[], &["Forest", "Pacifism", "Serra Angel", "Swiftfoot Boots"]), moves);
            p.more[1].attached = vec![("Pacifism".into(), "Craw Wurm".into())];
            let l = p.to_aky(None).expect("a question");
            assert!(l.counts.unknown.is_empty(), "{how}, {exiled}: {:?}", l.counts.unknown);
            assert_eq!(l.waiting() == Waiting::ReturnAsAuraTarget, asked, "{how}, {exiled}: {:?}", l.waiting());
            assert_eq!(mtg_aky::eng::seat(&l.engine), Some(u8::from(asked)), "{how}, {exiled}");
        }
    }
}

/// Every question kind of whole random games is known, every move is accepted, the
/// options are in order and none twice, a look-ahead copy has the same moves, and the
/// view can be made. Decks as people build them, and decks of any cards of the format.
/// MTG_GAMES: how many (1,000). MTG_GAME: this one alone. MTG_HUMAN_ONLY: only decks as
/// people build them, for the counts of engine-decisions.md 12.
#[test]
fn random_games_ask_only_what_is_known() {
    if let Ok(seed) = std::env::var("MTG_GAME") {
        // One alone, to look into.
        let seed: u64 = seed.parse().expect("a number");
        return println!("{}", games::play(seed, seed % 2 == 1));
    }
    let games: u64 = std::env::var("MTG_GAMES").map_or(1000, |n| n.parse().expect("a number"));
    let threads = 2;
    let any = std::env::var("MTG_HUMAN_ONLY").is_err();
    let all = std::thread::scope(|s| {
        let runs: Vec<_> = (0..threads).map(|t| s.spawn(move || (t..games).step_by(threads as usize).map(|seed| games::play(seed, any && seed % 2 == 1)).fold(games::Seen::default(), games::Seen::and))).collect();
        runs.into_iter().map(|r| r.join().expect("a game panicked")).fold(games::Seen::default(), games::Seen::and)
    });
    println!("{all}");
    assert!(all.unknown.is_empty(), "{:?}", all.unknown);
    assert_eq!(all.unended, 0);
    assert!(all.crowded <= 1 + all.games / 50, "{} of {} games met the limit on objects", all.crowded, all.games);
}

mod games {
    use std::collections::BTreeMap;
    use std::fmt;
    use std::sync::{Arc, OnceLock};

    use antikythera_core::card::CardRef;
    use antikythera_core::engine::GameConfig;
    use antikythera_core::ids::PlayerId;
    use mtg_aky::cards::cards;
    use mtg_aky::layer::{Counts, Layer, Status};
    use mtg_aky::view::Id;
    use mtg_aky::waiting::Waiting;
    use mtg_aky::{eng, from_aky};
    use rand::seq::{IndexedRandom, SliceRandom};
    use rand::{Rng, SeedableRng};
    use rand_chacha::ChaCha8Rng;

    #[derive(Default)]
    pub struct Seen {
        pub games: u32,
        pub unended: u32,
        /// Ended by the limit on objects.
        pub crowded: u32,
        pub turns: u32,
        pub asked: BTreeMap<String, u32>,
        /// By the engine's kind, forced and silent ones too, and the card where the name
        /// depends on it.
        pub unknown: BTreeMap<String, u32>,
        pub counts: Counts,
        pub by_card: BTreeMap<String, u32>,
        /// The longest list of options.
        pub most: (usize, String),
    }

    impl Seen {
        pub fn and(mut self, o: Seen) -> Seen {
            self.games += o.games;
            self.unended += o.unended;
            self.crowded += o.crowded;
            self.turns += o.turns;
            for (a, b) in [(&mut self.asked, o.asked), (&mut self.unknown, o.unknown), (&mut self.by_card, o.by_card)] {
                b.into_iter().for_each(|(k, n)| *a.entry(k).or_default() += n);
            }
            self.most = self.most.max(o.most);
            let (a, b) = (&mut self.counts, o.counts);
            (a.steps, a.silent, a.forced, a.repaired) = (a.steps + b.steps, a.silent + b.silent, a.forced + b.forced, a.repaired + b.repaired);
            self
        }
    }

    impl fmt::Display for Seen {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let per = |n: u32| f64::from(n) / f64::from(self.games);
            writeln!(f, "{} games, {:.1} turns; per game {:.1} steps of the engine, {:.1} silent, {:.1} forced, {:.3} repaired", self.games, per(self.turns), per(self.counts.steps), per(self.counts.silent), per(self.counts.forced), per(self.counts.repaired))?;
            writeln!(f, "most options: {:?}", self.most)?;
            self.asked.iter().try_for_each(|(k, n)| writeln!(f, "  {k}: {:.3}", per(*n)))?;
            self.by_card.iter().try_for_each(|(k, n)| writeln!(f, "  {k}: {n}"))
        }
    }

    /// 40 cards: a deck of the file of human decks, or any 24 of the format and lands.
    fn deck(r: &mut ChaCha8Rng, any: bool) -> Vec<CardRef> {
        static DECKS: OnceLock<Vec<Vec<CardRef>>> = OnceLock::new();
        static ALL: OnceLock<Vec<CardRef>> = OnceLock::new();
        let table = cards();
        if any {
            let all = ALL.get_or_init(|| mtg_ai::ctx::ctx().vocab.names.iter().filter_map(|n| table.deck(&[n.clone()]).ok()).flatten().collect());
            let lands = table.deck(&["Plains", "Island", "Swamp", "Mountain", "Forest"].map(String::from)).expect("basic lands");
            // Castable: every colour is there.
            let mut out: Vec<CardRef> = (0..24).map(|_| *all.choose(r).expect("cards")).collect();
            (0..20).for_each(|k| out.push(lands[k % 5]));
            return out;
        }
        let decks = DECKS.get_or_init(|| {
            let file = std::env::var("MTG_HUMAN_DECKS").expect("MTG_HUMAN_DECKS: the file of human decks");
            let text = std::fs::read_to_string(file).expect("the decks");
            // A few hold a card the engine doesn't have: those are left out.
            text.lines().filter_map(|l| {
                let v: serde_json::Value = serde_json::from_str(l).expect("a deck");
                let names: Vec<String> = serde_json::from_value(v["deck"].clone()).expect("names");
                table.deck(&names).ok()
            }).collect()
        });
        decks.choose(r).expect("decks").clone()
    }

    pub fn start(seed: u64, any: bool) -> (Layer, ChaCha8Rng) {
        let mut r = ChaCha8Rng::seed_from_u64(seed);
        let decks = vec![deck(&mut r, any), deck(&mut r, any)];
        let config = GameConfig { decks, starting_life: 20, seed, logging: false, sideboards: Vec::new() };
        (Layer::new(eng::start(cards().pool.clone(), &config, PlayerId((seed / 2 % 2) as u8))), r)
    }

    /// Some of the creatures that can, at anything.
    pub fn declaration(l: &Layer, r: &mut ChaCha8Rng) -> (Vec<(Id, Option<Id>)>, Vec<(Id, Id)>) {
        let d = from_aky::declare(l);
        let (mut attacks, mut blocks) = (Vec::new(), Vec::new());
        for (x, at) in &d.asks {
            let some = r.random_bool(0.5).then(|| *at.choose(r).expect("something to attack or block"));
            match some {
                Some(at) if d.blocking => blocks.push((*x, at.expect("an attacker"))),
                Some(at) => attacks.push((*x, at)),
                None => {}
            }
        }
        attacks.shuffle(r);
        (attacks, blocks)
    }

    pub fn play(seed: u64, any: bool) -> Seen {
        let (mut l, mut r) = start(seed, any);
        let mut seen = Seen { games: 1, ..Seen::default() };
        let deck = Arc::new(Vec::new());
        let began = std::time::Instant::now();
        for n in 0.. {
            match l.settle(20_000) {
                Status::Ask(seat) => assert_eq!(Some(seat), eng::seat(&l.engine)),
                Status::Over(_) => break,
                Status::TooLong => {
                    seen.unended += 1;
                    break;
                }
                // An army that doubles every turn: the game would be a draw.
                Status::TooMany => {
                    seen.crowded += 1;
                    break;
                }
            }
            let w = l.waiting();
            *seen.asked.entry(w.name().to_string()).or_default() += 1;
            let kind = format!("{:?}", l.engine.current().decision().expect("a question").kind);
            let kind = kind.split([' ', '{']).next().expect("a name").to_string();
            if ["ChooseCard", "ChooseOption", "SearchLibrary", "Discard", "Edict", "PayOrCounter"].contains(&kind.as_str()) {
                let s = eng::shown(&l.engine);
                let by = eng::resolving(&l.engine).map_or("-", |id| s.name_of_or_lki(s.objects[id].ability.map_or(id, |a| a.source)));
                *seen.by_card.entry(format!("{kind} {w:?} {by}")).or_default() += 1;
            }
            if n % 7 == 0 {
                from_aky::view(&l, &deck);
                // What a look-ahead copy can do is the same.
                let mut a = l.look_ahead();
                assert!(matches!(a.settle(1000), Status::Ask(_)));
                let theirs = a.moves();
                assert!(theirs.len() == l.options().len() && l.options().iter().all(|o| theirs.contains(&o.mv)), "game {seed}, {kind}");
            }
            if matches!(w, Waiting::DeclareAttackers | Waiting::DeclareBlockers) {
                assert!(l.options().is_empty());
                let (attacks, blocks) = declaration(&l, &mut r);
                l.declare(&attacks, &blocks).unwrap_or_else(|e| panic!("game {seed}, {w:?}: {e}"));
                continue;
            }
            let o = l.options();
            if o.len() > seen.most.0 {
                seen.most = (o.len(), format!("{w:?} in game {seed}"));
            }
            assert!(o.len() > 1, "game {seed}: {w:?} with {} options", o.len());
            assert!(matches!(w, Waiting::AssignCombatDamage | Waiting::AssignBlockerDamage) || o.windows(2).all(|x| x[0].act < x[1].act), "game {seed}, {w:?}: {o:?}");
            let mv = o.choose(&mut r).expect("options").mv.clone();
            l.take(&mv).unwrap_or_else(|e| panic!("game {seed}, {w:?}, {mv:?}: {e}"));
        }
        assert_eq!(*eng::unforeseen(&l.engine), Default::default());
        if began.elapsed().as_secs() > 1 {
            println!("game {seed}: {:?}, {} steps, {} objects, most options {:?}", began.elapsed(), l.counts.steps, l.engine.state().objects.len(), seen.most);
        }
        seen.turns = l.engine.state().turn_number;
        seen.unknown = l.counts.unknown.clone();
        seen.counts = l.counts;
        seen
    }
}

/// Which permanent's cost pays for a spell, where two offer one (Leyline of Mutation
/// beside Warped Space, engine-api-changes.md 24).
#[test]
fn whose_cost_pays_is_asked_by_name() {
    let lands = ["Mountain", "Mountain", "Mountain", "Plains", "Island", "Swamp", "Forest"];
    let board: Vec<&str> = lands.into_iter().chain(["Leyline of Mutation", "Warped Space"]).collect();
    let me = Side { library: vec!["Runeclaw Bear".into(), "Serra Angel".into()], ..side(&["Reckless Impulse"], &board) };
    let mut l = at(me, side(&[], &["Forest"]), vec![Do::Cast("Reckless Impulse".into()), Do::No, Do::Resolve]);
    let cast = l.options().iter().find(|o| matches!(o.act, Act::Cast(c) if name(&l, c) == "Serra Angel")).expect("the Angel can be cast").mv.clone();
    l.take(&cast).expect("a cast");
    assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::CastingVariantChoice));
    assert_eq!(acts(&l), [Act::CastVariant(0), Act::CastVariant(1)]);
    // The Leyline's: five lands beside the Impulse's two; nobody can answer, so it is there.
    l.take(&l.options()[0].mv.clone()).expect("a cost");
    assert_eq!(l.settle(1000), Status::Ask(0));
    let s = l.engine.state();
    let there = |n: &str| s.battlefield.iter().any(|o| s.name_of(*o) == n);
    assert_eq!((there("Serra Angel"), s.battlefield.iter().filter(|o| s.objects[**o].tapped).count()), (true, 7));
    assert!(l.counts.unknown.is_empty(), "{:?}", l.counts.unknown);
}

/// What a player could repeat for ever isn't offered for ever in one turn
/// (engine-api-changes.md 23): the option goes, everything else stays, in a dealt world
/// and in a look-ahead too, and the game goes on.
#[test]
fn a_loop_runs_out_of_options() {
    let mut l = at(side(&["Runeclaw Bear"], &["Forest", "Forest", "Shuko", "Craw Wurm"]), side(&[], &["Forest"]), vec![]);
    let free = |l: &Layer| l.options().iter().find(|o| matches!(o.act, Act::Activate { .. })).map(|o| o.mv.clone());
    let (mut equips, turn) = (0, l.engine.state().turn_number);
    loop {
        let main = l.waiting() == Waiting::Priority && l.engine.state().stack.is_empty();
        let mv = match free(&l) {
            Some(equip) if main => {
                equips += 1;
                equip
            }
            None if main => break,
            // The pass comes first, and otherwise any answer will do.
            _ => l.options().iter().find(|o| o.act == Act::Pass).unwrap_or(&l.options()[0]).mv.clone(),
        };
        l.take(&mv).expect("taken");
        assert_eq!(l.settle(100_000), Status::Ask(0));
        assert!(equips < 5000);
    }
    assert!(equips > 500, "{equips}");
    let casts = |l: &Layer| l.options().iter().filter(|o| matches!(o.act, Act::Cast(_))).count();
    assert_eq!((casts(&l), l.engine.state().turn_number), (1, turn));
    assert_eq!(acts(&l.deal(0, 7).expect("a world")), acts(&l));
    assert_eq!(l.look_ahead().moves().len(), l.options().len());
    // Next turn it is there again.
    while l.engine.state().turn_number < turn + 2 || !l.engine.state().stack.is_empty() || step(&l) != Step::PreCombatMain {
        if matches!(l.waiting(), Waiting::DeclareAttackers | Waiting::DeclareBlockers) {
            l.declare(&[], &[]).expect("nothing declared");
        } else {
            let pass = l.options().iter().find(|o| o.act == Act::Pass).unwrap_or(&l.options()[0]).mv.clone();
            l.take(&pass).expect("passed");
        }
        assert!(matches!(l.settle(100_000), Status::Ask(_)));
    }
    assert!(free(&l).is_some(), "{:?}", l.options());
}

/// Tokens that would take a game past the limit of its objects aren't made, and the
/// game is given up there and then; one card fewer, and all four are made.
#[test]
fn tokens_beyond_the_limit_end_the_game() {
    // The objects once the spell has resolved (nobody can answer it), or why not.
    let dogs = |lands: usize| {
        let me = side(&["Release the Dogs"], &vec!["Plains"; lands]);
        let l = Position::new(me, side(&[], &["Forest"]), vec![Do::Cast("Release the Dogs".into())]).to_aky(None)?;
        let s = l.engine.state();
        assert_eq!(s.battlefield.iter().filter(|o| s.name_of(**o) == "Dog").count(), 4);
        Ok::<usize, String>(s.objects.len())
    };
    // The engine leaves room for one more than the limit.
    let most = mtg_aky::game::caps::objects() + 1;
    let others = dogs(10).expect("a small table") - 10;
    assert_eq!(dogs(most - others), Ok(most));
    let end = dogs(most - others + 1).expect_err("one too many");
    assert!(end.contains("TooMany"), "{end}");
}

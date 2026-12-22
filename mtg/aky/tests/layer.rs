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
#[ignore = "W3"]
fn targets_are_sorted_and_there_is_no_way_back() {
    let l = at(side(&["Shock"], &["Mountain", "Llanowar Elves"]), side(&[], &["Runeclaw Bear"]), vec![Do::Cast("Shock".into())]);
    assert_eq!(l.waiting(), Waiting::TargetSelection);
    let acts = acts(&l);
    assert_eq!(acts.len(), 4);
    assert!(acts.windows(2).all(|w| w[0] < w[1]) && !acts.contains(&Act::Cancel));
    assert_eq!(&acts[2..], [Act::Target(Some(Tgt::Player(0))), Act::Target(Some(Tgt::Player(1)))]);
}

/// After an empty attack nobody is asked anything before the second main phase,
/// though both hold an instant and could cast it at each step.
#[test]
#[ignore = "W3"]
fn an_empty_attack_asks_nothing_more() {
    let mut l = at(side(&["Shock"], &["Mountain", "Llanowar Elves"]), side(&["Shock"], &["Mountain", "Runeclaw Bear"]), vec![attack()]);
    assert_eq!(l.waiting(), Waiting::DeclareAttackers);
    assert!(l.options().is_empty());
    let silent = l.counts.silent;
    assert_eq!(l.declare(&[], &[]), Ok(Move::Attack(vec![])));
    assert_eq!(l.settle(1000), Status::Ask(0));
    assert_eq!((l.waiting(), step(&l)), (Waiting::Priority, Step::PostCombatMain));
    assert!(l.counts.silent > silent, "windows passed without a word are counted");
}

/// A single creature that must attack, with one thing to attack: phase asks
/// nothing, and neither do we. The attack is counted.
#[test]
#[ignore = "W3"]
fn a_lone_juggernaut_attacks_without_a_question() {
    let mut l = at(side(&["Shock"], &["Mountain", "Juggernaut"]), side(&["Shock"], &["Mountain"]), vec![Do::PassTo("BeginCombat".into())]);
    while l.settle(1000) != Status::Over(None) && step(&l) == Step::BeginCombat {
        l.take(&l.options()[0].mv.clone()).expect("pass");
    }
    assert_eq!((l.waiting(), step(&l)), (Waiting::Priority, Step::DeclareAttackers));
    assert_eq!((l.counts.attackers, l.counts.repaired), ([1, 0], 0));
}

/// With another creature beside it there is a choice; one that leaves the
/// Juggernaut at home is put right, and counted, and that is all.
#[test]
#[ignore = "W3"]
fn who_must_attack_is_added() {
    let mut l = at(side(&[], &["Mountain", "Juggernaut", "Runeclaw Bear"]), side(&[], &["Mountain"]), vec![attack()]);
    assert_eq!(l.waiting(), Waiting::DeclareAttackers);
    let Ok(Move::Attack(sent)) = l.declare(&[], &[]) else { panic!("an attack") };
    assert_eq!((sent.len(), l.counts.repaired, l.counts.unknown.len()), (1, 1, 0));
}

/// One creature can't block a menace attacker alone. The layer asks (the question
/// of steps is `Declaration`'s), and the caller declares nothing.
#[test]
#[ignore = "W3"]
fn a_lone_blocker_and_menace() {
    let mut l = at(side(&[], &["Swamp", "Crypt Feaster"]), side(&["Shock"], &["Mountain", "Runeclaw Bear"]), vec![attack(), Do::Attack(vec!["Crypt Feaster".into()])]);
    while l.waiting() == Waiting::Priority {
        l.take(&l.options()[0].mv.clone()).expect("pass");
        l.settle(1000);
    }
    assert_eq!(l.waiting(), Waiting::DeclareBlockers);
    assert_eq!((l.declare_nothing(), l.counts.repaired), (Ok(Move::Block(vec![])), 0));
}

/// Omniscience: one option to cast the card, then paying or not.
#[test]
#[ignore = "W3"]
fn the_way_to_cast_is_asked_after_the_card() {
    let mut l = at(side(&["Shock"], &["Mountain", "Omniscience"]), side(&[], &["Forest"]), vec![]);
    let casts: Vec<_> = l.options().iter().filter(|o| matches!(o.act, Act::Cast(_))).cloned().collect();
    assert_eq!(casts.len(), 1);
    assert!(matches!(&casts[0].mv, Move::Way(w) if w.len() == 2));
    l.take(&casts[0].mv).expect("a cast");
    assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::CastingVariantChoice));
    assert_eq!(acts(&l), [Act::CastVariant(0), Act::CastVariant(1)]);
    l.take(&l.options()[1].mv.clone()).expect("for free");
    assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::TargetSelection));
}

/// Two Forests and two Islands in the library: one option each and none, sorted,
/// naming the copy with the lowest number wherever it lies.
#[test]
#[ignore = "W3"]
fn a_search_does_not_tell_where_a_card_lies() {
    let search = |library: &[&str]| {
        let me = Side { library: library.iter().map(|x| x.to_string()).collect(), ..side(&["Campus Guide"], &["Forest", "Forest"]) };
        at(me, side(&[], &["Forest"]), vec![Do::Cast("Campus Guide".into()), Do::Pass, Do::Pass, Do::Pass, Do::Pass, Do::Yes])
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

/// The types of my deck and of the board, no others; the rest are counted.
#[test]
#[ignore = "W3"]
fn creature_types_that_matter_are_offered() {
    let l = at(side(&["Banner of Kinship"], &["Forest", "Forest", "Forest", "Forest", "Forest", "Llanowar Elves"]), side(&[], &["Healer's Hawk"]),
        vec![Do::Cast("Banner of Kinship".into()), Do::Pass, Do::Pass]);
    assert_eq!(l.waiting(), Waiting::NamedChoice);
    let names: Vec<_> = acts(&l).into_iter().map(|a| if let Act::Named(t) = a { t.0 } else { panic!("{a:?}") }).collect();
    assert_eq!(names, ["Bird", "Druid", "Elf"], "by text, as every list");
    assert!(l.counts.cut.values().sum::<u32>() > 300);
}

/// A dealt world asks the same: the options are listed from the world itself.
#[test]
#[ignore = "W3: needs `Engine::deal`"]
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

/// What a world holds follows from what the seat knows and the seed. Two worlds
/// of one game know the same, so dealing either with a seed gives one world: were
/// the unknown cards shuffled from where they really lie, it would not.
#[test]
#[ignore = "W3: needs `Engine::deal`"]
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
#[ignore = "W3"]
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

// W3 adds: one option per ability however many cards could pay, then PayCost;
// discard two one at a time; surveil 2 with four options, the cards kept; three
// triggers; a search without "decline"; ward; a modal spell choosing two; two
// blockers for a menace attacker; the draw step of turn 1; and that every question
// kind of 1,000 random games is known (`Counts::unknown` empty).

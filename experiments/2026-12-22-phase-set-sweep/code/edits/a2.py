p='crates/engine/tests/integration/dilemma_real_cards.rs'
s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,a[:70]; s=s.replace(a,b)
r('''//! These witnesses do not establish whole-card support: the six dilemma
//! observers remain marked unsupported until casting a fresh modal card copy
//! announces modes (CR 707.12 + CR 601.2b).
''','''//! Casting a copy of a modal card announces its modes too, so it is a dilemma
//! (CR 707.12 + CR 601.2b).
''')
r('''/// All nine printed "face a dilemma" cards report `Misparse:other`. The six
/// observers miss the dilemma when a fresh modal card copy is cast without
/// announcing modes (CR 707.12 + CR 601.2b). Captain''','''/// The six dilemma observers report no gap; the three other cards of the class
/// still report `Misparse:other`. Captain''')
r('fn all_nine_dilemma_class_cards_report_a_gap()','fn dilemma_observers_are_supported_and_three_class_cards_report_a_gap()')
r('''        "Jett Reno, Problem Solver",
        "Elim Garak, Simple Tailor",
        "Gabriel Lorca, Mirror Menace",
        "Melkotian Adjudicator",
        "Obsidian Order Operative",
        "Seven of Nine",
        "Tell Me What You See",
    ] {
''','''        "Jett Reno, Problem Solver",
    ] {
''')
i=s.index('fn dilemma_observers_are_supported'); j=s.index('            "{name} reports its typed gap"\n        );\n    }\n',i)+len('            "{name} reports its typed gap"\n        );\n    }\n')
s=s[:j]+'''    for name in [
        "Elim Garak, Simple Tailor",
        "Gabriel Lorca, Mirror Menace",
        "Melkotian Adjudicator",
        "Obsidian Order Operative",
        "Seven of Nine",
        "Tell Me What You See",
    ] {
        assert!(gaps_of(name).is_empty(), "{name} is supported");
    }
'''+s[j:]
s+='''
/// P0 has Seven of Nine and three cards to draw. Drive the resolution of the
/// effect that casts a copy of Boros Charm: say yes to every "you may", choose
/// the copied card from any offered pile, choose the 4-damage mode and target
/// P1. Returns the mode prompts answered.
fn cast_the_charm_copy(runner: &mut GameRunner, charm: ObjectId) -> usize {
    let mut mode_prompts = 0;
    for _ in 0..64 {
        let action = match runner.state().waiting_for.clone() {
            WaitingFor::Priority { .. } if runner.state().stack.is_empty() => return mode_prompts,
            WaitingFor::Priority { .. } => GameAction::PassPriority,
            WaitingFor::OptionalEffectChoice { .. } => {
                GameAction::DecideOptionalEffect { accept: true }
            }
            WaitingFor::ChooseFromZoneChoice { .. } => GameAction::SelectCards { cards: vec![charm] },
            WaitingFor::ModeChoice { player, .. } => {
                assert_eq!(player, P0, "the copy's caster announces its modes");
                mode_prompts += 1;
                GameAction::SelectModes { indices: vec![0] }
            }
            WaitingFor::TargetSelection { .. } => GameAction::ChooseTarget {
                target: Some(TargetRef::Player(P1)),
            },
            other => panic!("unexpected prompt: {other:?}"),
        };
        runner.act(action).expect("the copy's cast goes on");
    }
    panic!("the copy never finished");
}

fn seven_and_a_library(scenario: &mut GameScenario) {
    let db = shared_card_db().expect("checked by the caller");
    scenario.at_phase(Phase::PreCombatMain);
    for index in 0..3 {
        scenario.add_spell_to_library_top(P0, &format!("Library {index}"), false);
    }
    scenario.add_real_card(P0, "Seven of Nine", Zone::Battlefield, db);
}

/// Mizzix's Mastery exiles Boros Charm and P0 casts a copy of it. CR 707.12 +
/// CR 601.2b: casting the copy announces its mode, so P0 faces one dilemma (Seven
/// of Nine draws) and only the chosen mode happens.
#[test]
fn a_cast_copy_of_a_modal_card_announces_its_mode() {
    let Some(db) = shared_card_db() else {
        return;
    };
    let mut scenario = GameScenario::new();
    seven_and_a_library(&mut scenario);
    let charm = scenario.add_real_card(P0, "Boros Charm", Zone::Graveyard, db);
    let mastery = scenario.add_real_card(P0, "Mizzix's Mastery", Zone::Hand, db);
    for _ in 0..4 {
        scenario.add_basic_land(P0, ManaColor::Red);
    }
    let mut runner = scenario.build();
    let life = runner.state().players[1].life;
    runner.cast(mastery).target_object(charm).commit();
    let hand = hand_len(&runner, P0);

    assert_eq!(cast_the_charm_copy(&mut runner, charm), 1, "one mode prompt");
    assert_eq!(dilemmas(&runner, P0), 1, "casting the copy is one dilemma");
    assert_eq!(hand_len(&runner, P0), hand + 1, "Seven of Nine drew once");
    assert_eq!(runner.state().players[1].life, life - 4);
    assert_eq!(runner.state().objects[&charm].zone, Zone::Exile);
    let copies = runner
        .state()
        .objects
        .values()
        .filter(|object| object.is_copy && object.name == "Boros Charm")
        .count();
    assert_eq!(copies, 0, "the resolved copy ceased to exist");
}

/// Isochron Scepter with Boros Charm imprinted: "You may copy the exiled card. If
/// you do, you may cast the copy without paying its mana cost." The copy's mode is
/// announced as it is cast (CR 707.12 + CR 601.2b), once per activation.
#[test]
fn isochron_scepter_asks_for_the_mode_of_an_imprinted_charm() {
    let Some(db) = shared_card_db() else {
        return;
    };
    let mut scenario = GameScenario::new();
    seven_and_a_library(&mut scenario);
    let scepter = scenario.add_real_card(P0, "Isochron Scepter", Zone::Battlefield, db);
    let charm = scenario.add_real_card(P0, "Boros Charm", Zone::Exile, db);
    for _ in 0..2 {
        scenario.add_basic_land(P0, ManaColor::Red);
    }
    let mut runner = scenario.build();
    runner.state_mut().exile_links.push(ExileLink {
        source_id: scepter,
        exiled_id: charm,
        kind: ExileLinkKind::TrackedBySource,
        supplier: None,
    });
    let life = runner.state().players[1].life;
    let hand = hand_len(&runner, P0);
    runner
        .act(GameAction::ActivateAbility {
            source_id: scepter,
            ability_index: 0,
            payment_mode: CastPaymentMode::Auto,
        })
        .expect("Isochron Scepter activates");

    assert_eq!(cast_the_charm_copy(&mut runner, charm), 1, "one mode prompt");
    assert_eq!(dilemmas(&runner, P0), 1, "casting the copy is one dilemma");
    assert_eq!(hand_len(&runner, P0), hand + 1, "Seven of Nine drew once");
    assert_eq!(runner.state().players[1].life, life - 4);
    assert_eq!(runner.state().objects[&charm].zone, Zone::Exile);
}
'''
r('use engine::types::game_state::{CastOfferKind, CastPaymentMode, StackEntryKind, WaitingFor};','use engine::types::game_state::{\n    CastOfferKind, CastPaymentMode, ExileLink, ExileLinkKind, StackEntryKind, WaitingFor,\n};')
open(p,'w').write(s)
p='crates/engine/tests/integration/face_a_dilemma.rs'
s=open(p).read()
r('''//! triggers, and stack copies. The six dilemma observers remain marked
//! unsupported until casting a fresh modal card copy announces modes
//! (CR 707.12 + CR 601.2b).
''','''//! triggers, and stack copies. `dilemma_real_cards` covers casting a fresh copy
//! of a modal card (CR 707.12 + CR 601.2b).
''')
open(p,'w').write(s)

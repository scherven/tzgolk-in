exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
P='engine/src/game/engine_payment_choices.rs'
sub(P,'''                !super::combat::has_summoning_sickness(obj),
                obj.id,''','''                obj.card_types.core_types.contains(&CoreType::Creature)
                    && !super::combat::has_summoning_sickness(obj),
                obj.id,''')
T='engine/tests/integration/avatar_draft_cards.rs'
sub(T,'use engine::game::scenario::{GameScenario, P0};','use engine::game::scenario::{GameScenario, P0, P1};')
wr(T,rd(T)+'''
/// CR 701.67a + CR 118.12a: Waterbending Lesson's discard can be bought off with
/// mana, with tapped creatures, or with one of each, and is due otherwise.
#[test]
fn waterbending_lesson_waterbends_with_creatures_or_discards() {
    // (creatures, pay, cards kept of the three drawn, creatures tapped)
    for (creatures, pay, kept, tapped) in [
        (2, true, 3, 2),
        (1, true, 2, 0),
        (2, false, 2, 0),
    ] {
        let mut scenario = GameScenario::new();
        scenario.at_phase(Phase::PreCombatMain);
        scenario.with_library_top(P0, &["Island", "Island", "Island"]);
        let helpers: Vec<_> = (0..creatures)
            .map(|_| scenario.add_vanilla(P0, 1, 1))
            .collect();
        let lesson = scenario
            .add_spell_to_hand_from_oracle(
                P0,
                "Waterbending Lesson",
                false,
                "Draw three cards. Then discard a card unless you waterbend {2}. (While paying a waterbend cost, you can tap your artifacts and creatures to help. Each one pays for {1}.)",
            )
            .id();
        let mut runner = scenario.build();
        runner.cast(lesson).resolve();
        let mut prompted = false;
        for _ in 0..16 {
            let action = match runner.state().waiting_for.clone() {
                WaitingFor::UnlessPayment { player, .. } => {
                    assert_eq!(player, P0);
                    prompted = true;
                    GameAction::PayUnlessCost { pay }
                }
                WaitingFor::DiscardChoice { cards, .. } => GameAction::SelectCards {
                    cards: cards.into_iter().take(1).collect(),
                },
                _ => break,
            };
            runner.act(action).expect("answer");
        }
        assert!(prompted);
        assert_eq!(runner.state().players[0].hand.len(), kept);
        let now_tapped = helpers
            .iter()
            .filter(|id| runner.state().objects[id].tapped)
            .count();
        assert_eq!(now_tapped, tapped);
    }
}

/// CR 118.12a: the controller of the targeted permanent saves it by taking
/// damage equal to Combustion Man's power.
#[test]
fn combustion_man_destroys_or_deals_damage_equal_to_its_power() {
    for pay in [true, false] {
        let mut scenario = GameScenario::new();
        scenario.at_phase(Phase::PreCombatMain);
        let combustion = scenario
            .add_creature(P0, "Combustion Man", 4, 6)
            .from_oracle_text(
                "Whenever Combustion Man attacks, destroy target permanent unless its controller has Combustion Man deal damage to them equal to his power.",
            )
            .id();
        let victim = scenario.add_vanilla(P1, 2, 2);
        let mut runner = scenario.build();
        let life = runner.state().players[1].life;
        runner.advance_to_combat();
        runner
            .declare_attackers(&[(
                combustion,
                engine::game::combat::AttackTarget::Player(P1),
            )])
            .expect("attack");
        let mut prompted = false;
        for _ in 0..16 {
            let action = match runner.state().waiting_for.clone() {
                WaitingFor::TriggerTargetSelection { .. } | WaitingFor::TargetSelection { .. } => {
                    GameAction::SelectTargets {
                        targets: vec![TargetRef::Object(victim)],
                    }
                }
                WaitingFor::UnlessPayment { player, .. } => {
                    assert_eq!(player, P1);
                    prompted = true;
                    GameAction::PayUnlessCost { pay }
                }
                _ if prompted => break,
                _ => GameAction::PassPriority,
            };
            runner.act(action).expect("answer");
        }
        assert!(prompted);
        let (zone, damage) = if pay {
            (Zone::Battlefield, 4)
        } else {
            (Zone::Graveyard, 0)
        };
        assert_eq!(runner.state().objects[&victim].zone, zone);
        assert_eq!(runner.state().players[1].life, life - damage);
    }
}
''')
sub(T,'use engine::types::actions::GameAction;\n','use engine::types::ability::TargetRef;\nuse engine::types::actions::GameAction;\n')

exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
L='phase-parser/src/parser/oracle_effect/lower.rs'
T='engine/tests/integration/avatar_draft_cards.rs'
sub(L,'''    // Populate and other copy batches routed through a tracked set are outside
    // the admitted cleanup class.
    if matches!(target, TargetFilter::TrackedSet { .. }) {
        if *uses_tracked_set
            && matches!(producer, Effect::Token { .. })
            && nested_creator.is_none()
            && prior_defs
                .iter()
                .filter(|def| super::publishes_aggregate_set_from_resolution(&def.effect))
                .count()
                == 1
        {
''','''    // Populate and other batches routed through a tracked set are outside the
    // admitted cleanup class.
    if matches!(target, TargetFilter::TrackedSet { .. }) {
        // CR 603.7c + CR 400.7: the cleanup binds only the members that are on the
        // battlefield when it is created, so an earlier instruction that moved cards
        // anywhere else ("Exile X target creature cards …", Foggy Swamp Visions)
        // adds nothing to the copies or the returned creatures (Wake the Dead).
        let others_leave_no_permanent = || {
            prior_defs
                .iter()
                .map(|def| def.effect.as_ref())
                .filter(|effect| !std::ptr::eq(*effect, producer))
                .filter(|effect| super::publishes_aggregate_set_from_resolution(effect))
                .all(|effect| {
                    matches!(
                        effect,
                        Effect::ChangeZone { destination, .. }
                            | Effect::ChangeZoneAll { destination, .. }
                            if *destination != Zone::Battlefield
                    )
                })
        };
        let admitted = match producer {
            Effect::Token { .. } => {
                prior_defs
                    .iter()
                    .filter(|def| super::publishes_aggregate_set_from_resolution(&def.effect))
                    .count()
                    == 1
            }
            Effect::CopyTokenOf { .. }
            | Effect::ChangeZone {
                destination: Zone::Battlefield,
                ..
            } => others_leave_no_permanent(),
            _ => false,
        };
        if *uses_tracked_set && nested_creator.is_none() && admitted {
''')
wr(T,rd(T)+'''
/// CR 608.2c + CR 603.7c: "sacrifice those tokens" / "those creatures" is every one
/// of them, not one of the controller's choice (Foggy Swamp Visions, Wake the Dead).
#[test]
fn delayed_sacrifice_takes_every_copy_and_every_returned_creature() {
    for oracle in [
        "Exile two target creature cards from graveyards. For each creature card exiled this way, create a token that's a copy of it. At the beginning of your next end step, sacrifice those tokens.",
        "Return two target creature cards from your graveyard to the battlefield. Sacrifice those creatures at the beginning of the next end step.",
    ] {
        let mut scenario = GameScenario::new();
        scenario.at_phase(Phase::PreCombatMain);
        let kept = scenario.add_vanilla(P0, 5, 5);
        let cards = [
            scenario.add_creature_to_graveyard(P0, "First", 1, 1).id(),
            scenario.add_creature_to_graveyard(P0, "Second", 2, 2).id(),
        ];
        let spell = scenario
            .add_spell_to_hand_from_oracle(P0, "Visions", false, oracle)
            .id();
        let mut runner = scenario.build();
        runner.cast(spell).target_objects(&cards).resolve();
        assert_eq!(runner.state().battlefield.len(), 3, "{oracle}");
        for _ in 0..64 {
            if runner.state().phase == Phase::End && runner.state().stack.is_empty() {
                break;
            }
            let action = match runner.state().waiting_for {
                WaitingFor::DeclareAttackers { .. } => GameAction::DeclareAttackers {
                    attacks: vec![],
                    bands: vec![],
                },
                _ => GameAction::PassPriority,
            };
            runner.act(action).expect("advance");
        }
        runner.advance_until_stack_empty();
        assert_eq!(runner.state().battlefield.len(), 1, "{oracle}");
        assert_eq!(runner.state().battlefield[0], kept);
    }
}
''')

exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
R='phase-parser/src/parser/oracle_trigger.rs'
T='engine/tests/integration/edge_of_eternities_draft_cards.rs'
sub(R,'''        origin
    } else if after_verb.is_empty() {
        None
    } else {
        // Unknown trailing text — bail rather than silently truncate.
        return None;
    };

    let mut def = make_base();
    def.mode = TriggerMode::ChangesZone;
    def.destination = Some(Zone::Exile);''','''        origin
    } else if after_verb.is_empty() {
        // CR 109.2: a description without the word "card" means a permanent on
        // the battlefield, so "a creature you control … is put into exile" (Syr
        // Vondam) leaves the battlefield; a creature card exiled from a graveyard
        // is not one.
        let names_cards = matches!(subject, TargetFilter::Typed(typed)
            if typed.type_filters.contains(&TypeFilter::Card));
        (!names_cards).then_some(Zone::Battlefield)
    } else {
        // Unknown trailing text — bail rather than silently truncate.
        return None;
    };

    let mut def = make_base();
    def.mode = TriggerMode::ChangesZone;
    def.destination = Some(Zone::Exile);''')
sub(R,'''    let Ok((_, (_, subject_text))) = nom_primitives::split_once_on(counter_start, " on ") else {
        return None;
    };
    let subject_text = subject_text.trim();
''','''    let Ok((_, (_, subject_text))) = nom_primitives::split_once_on(counter_start, " on ") else {
        return None;
    };
    // CR 122.1: "a creature with a coin counter on it is put into exile" (Athreos,
    // Shroud-Veiled) describes the creature by its counters; no counter is placed.
    if scan_contains(counter_prefix, "with") {
        return None;
    }
    let subject_text = subject_text.trim();
''')
wr(T,rd(T)+'''
/// CR 109.2: Syr Vondam watches creatures leave the battlefield for exile, not
/// creature cards leave a graveyard for it.
#[test]
fn syr_vondam_ignores_creature_cards_exiled_from_a_graveyard() {
    for (from_battlefield, gained) in [(true, 1), (false, 0)] {
        let mut scenario = GameScenario::new();
        scenario.at_phase(Phase::PreCombatMain);
        scenario
            .add_creature(P0, "Syr Vondam, Sunstar Exemplar", 2, 2)
            .from_oracle_text(
                "Whenever another creature you control dies or is put into exile, put a +1/+1 counter on Syr Vondam and you gain 1 life.",
            );
        let bear = scenario.add_creature(P0, "Exiled Bear", 2, 2).id();
        let corpse = scenario.add_creature_to_graveyard(P0, "Old Bear", 2, 2).id();
        let (spell, victim) = if from_battlefield {
            let text = "Exile target creature.";
            (
                scenario
                    .add_spell_to_hand_from_oracle(P0, "Exiling Spell", true, text)
                    .id(),
                bear,
            )
        } else {
            let text = "Exile target creature card from a graveyard.";
            (
                scenario
                    .add_spell_to_hand_from_oracle(P0, "Exiling Spell", true, text)
                    .id(),
                corpse,
            )
        };
        let mut runner = scenario.build();
        let life = runner.state().players[0].life;
        runner.cast(spell).target_object(victim).resolve();
        runner.advance_until_stack_empty();
        assert_eq!(runner.state().objects[&victim].zone, Zone::Exile);
        assert_eq!(
            runner.state().players[0].life,
            life + gained,
            "from the battlefield: {from_battlefield}"
        );
    }
}

/// CR 122.1: "a creature with a coin counter on it … is put into exile" is an exile
/// trigger about that creature, not a trigger on placing a counter.
#[test]
fn athreos_exile_half_is_a_zone_change() {
    let parsed = engine::parser::oracle::parse_oracle_text(
        "Whenever a creature with a coin counter on it dies or is put into exile, return that card to the battlefield under your control.",
        "Athreos, Shroud-Veiled",
        &[],
        &["Creature".to_string()],
        &["God".to_string()],
    );
    let destinations: Vec<_> = parsed
        .triggers
        .iter()
        .map(|trigger| (trigger.origin, trigger.destination))
        .collect();
    assert_eq!(
        destinations,
        vec![
            (Some(Zone::Battlefield), Some(Zone::Graveyard)),
            (Some(Zone::Battlefield), Some(Zone::Exile)),
        ]
    );
}
''')

exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
P='phase-parser/src/parser/'
R=P+'oracle_replacement.rs'
sub(R,'''    let lowered =
        super::oracle_effect::parse_effect_chain_with_provenance(trimmed, AbilityKind::Spell);
    let mut def = lowered.value;
    // Reject unimplemented fallbacks''','''    if let Some(((), "")) = nom_on_lower(trimmed, &lower, parse_copied_permanent_counters_rider) {
        return Ok(Some(Lowered {
            value: AbilityDefinition::new(
                AbilityKind::Spell,
                Effect::MoveCounters {
                    // CR 608.2c: the chosen permanent is the copy's one slot.
                    source: TargetFilter::ParentTargetSlot { index: 0 },
                    counter_type: None,
                    count: None,
                    mode: CounterTransferMode::Put,
                    selection: CounterMoveSelection::StackTarget,
                    target: TargetFilter::SelfRef,
                },
            ),
            history: Vec::new(),
        }));
    }
    let lowered =
        super::oracle_effect::parse_effect_chain_with_provenance(trimmed, AbilityKind::Spell);
    let mut def = lowered.value;
    // Reject unimplemented fallbacks''')
sub(R,'''/// Parse a trailing "When you do, ..." / "If you do, ..." post-replacement rider.
''','''/// CR 614.1c + CR 122.1: "If you do, it enters with additional counters on it equal
/// to the same number and kinds of counters the copied permanent has on it."
/// (Dominion Saboteur). Counters are not copiable values (CR 707.2), so the copy
/// alone brings none of them.
fn parse_copied_permanent_counters_rider(input: &str) -> OracleResult<'_, ()> {
    value(
        (),
        (
            tag("if you do, "),
            alt((tag("it"), tag("~"), tag("this creature"))),
            tag(" enters with additional counters on it equal to the "),
            opt(tag("same ")),
            tag("number and "),
            alt((tag("kinds"), tag("kind"))),
            tag(" of counters the copied permanent has on it"),
            opt(tag(".")),
        ),
    )
    .parse(input)
}

/// Parse a trailing "When you do, ..." / "If you do, ..." post-replacement rider.
''')
sub(R,'''    CounterReplacementSubject, DamageModification,''','''    CounterMoveSelection, CounterReplacementSubject, CounterTransferMode, DamageModification,''')
O=P+'oracle_tests.rs'
s=rd(O)
i=s.index("/// Dominion Saboteur's verified Oracle text carries a clone rider"); j=s.index('#[test]\nfn semicolon_keyword_splitting_defender_reach')
s=s[:i]+'''/// CR 614.1c + CR 122.1: Dominion Saboteur's rider reads the counters of the
/// permanent it copied; a rider the grammar does not read still rejects the whole
/// clone replacement and stays an explicit gap.
#[test]
fn dominion_saboteur_enters_with_the_copied_permanents_counters() {
    const CLONE: &str = "You may have this creature enter as a copy of any artifact or creature on the battlefield, except it isn't legendary.";
    let read = |rider: &str| {
        parse(
            &format!("{CLONE} {rider}"),
            "Dominion Saboteur",
            &[],
            &["Creature"],
            &["Shapeshifter"],
        )
    };
    let parsed = read("If you do, it enters with additional counters on it equal to the same number and kinds of counters the copied permanent has on it.");
    let [replacement] = parsed.replacements.as_slice() else {
        panic!("{parsed:?}");
    };
    assert!(parsed.abilities.is_empty(), "{:?}", parsed.abilities);
    let copy = replacement.execute.as_deref().expect("the copy");
    assert!(matches!(
        &*copy.effect,
        Effect::BecomeCopy { additional_modifications, .. }
            if additional_modifications.len() == 1
    ));
    let rider = copy.sub_ability.as_deref().expect("the counters");
    assert!(
        matches!(
            &*rider.effect,
            Effect::MoveCounters {
                source: TargetFilter::ParentTargetSlot { index: 0 },
                counter_type: None,
                count: None,
                mode: crate::types::ability::CounterTransferMode::Put,
                target: TargetFilter::SelfRef,
                ..
            }
        ),
        "{rider:?}"
    );

    let unread = read("If you do, it enters with additional counters on it equal to the same number and kinds of counters its reflection has on it.");
    assert!(unread.replacements.is_empty(), "{:?}", unread.replacements);
    assert!(unread
        .abilities
        .iter()
        .any(|ability| matches!(&*ability.effect, Effect::Unimplemented { .. })));
}

'''+s[j:]
wr(O,s)
D='engine/tests/integration/spark_double_as_enters.rs'
s=rd(D)
a='''fn choose_counter_replacement('''
s=s.replace(a,'''/// Dominion Saboteur: the copy enters with the copied permanent's counters, of
/// every kind, besides any the copied card enters with; the original keeps its own.
#[test]
fn dominion_saboteur_enters_with_the_counters_of_what_it_copies() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    let donor = scenario
        .add_creature_from_oracle(P1, "Triskelion", 1, 1, TRISKELION)
        .id();
    let bystander = scenario.add_creature(P1, "Bystander", 2, 2).id();
    let saboteur = scenario
        .add_creature_to_hand_from_oracle(P0, "Dominion Saboteur", 0, 0, "You may have this creature enter as a copy of any artifact or creature on the battlefield, except it isn't legendary. If you do, it enters with additional counters on it equal to the same number and kinds of counters the copied permanent has on it.")
        .id();
    let mut runner = scenario.build();
    for (id, kind, count) in [
        (donor, CounterType::Plus1Plus1, 2),
        (donor, CounterType::Stun, 1),
        (bystander, CounterType::Plus1Plus1, 5),
    ] {
        runner
            .state_mut()
            .objects
            .get_mut(&id)
            .unwrap()
            .counters_mut(Reader::Outside)
            .insert(kind, count);
    }
    begin_copy(&mut runner, saboteur, donor);
    assert_entry_complete(&mut runner);
    let counters = |id: ObjectId, kind: CounterType| {
        runner.state().objects[&id]
            .counters(Reader::Outside)
            .get(&kind)
            .copied()
            .unwrap_or(0)
    };
    assert_eq!(runner.state().objects[&saboteur].name, "Triskelion");
    // Triskelion's own three and the copied permanent's two.
    assert_eq!(counters(saboteur, CounterType::Plus1Plus1), 5);
    assert_eq!(counters(saboteur, CounterType::Stun), 1);
    assert_eq!(counters(donor, CounterType::Plus1Plus1), 2);
    assert_eq!(counters(donor, CounterType::Stun), 1);
}

'''+a,1)
wr(D,s)

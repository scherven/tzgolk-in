exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='phase-parser/src/parser/oracle_effect/mod.rs'
Q='phase-parser/src/parser/oracle_effect/sequence.rs'
sub(M,'''        let (clause, repeat_for) = lower_copy_each_tracked_spell(&text_no_qty, clause, repeat_for);
''','''        let (clause, repeat_for) = lower_copy_each_tracked_spell(&text_no_qty, clause, repeat_for);
        let (clause, repeat_for) =
            lower_untargeted_counter_division(&text_no_qty, clause, repeat_for);
''')
sub(M,'''/// CR 115.6 + CR 601.2c: "cast up to one target <card> …" (Finale of Promise,
''','''/// CR 608.2d + CR 115.10a: "distribute three stun counters among any number of
/// tapped creatures your opponents control" (Crashing Wave, Blessing of Frost)
/// names no target, so nothing is divided on announcement. The division is the
/// recipient of each counter in turn, chosen while the instruction is followed.
fn lower_untargeted_counter_division(
    text: &str,
    mut clause: ParsedEffectClause,
    repeat_for: Option<RepeatCount>,
) -> (ParsedEffectClause, Option<RepeatCount>) {
    if repeat_for.is_some() || !matches!(clause.distribute, Some(DistributionUnit::Counters(_))) {
        return (clause, repeat_for);
    }
    let lower = text.to_lowercase();
    let untargeted = preceded(
        (
            take_until::<_, _, OracleError<'_>>(" among any number of "),
            tag(" among any number of "),
            opt(alt((tag("other "), tag("another ")))),
        ),
        not(tag("target ")),
    )
    .parse(lower.as_str())
    .is_ok();
    let Effect::PutCounter { count, .. } = &mut clause.effect else {
        return (clause, repeat_for);
    };
    if !untargeted || matches!(count, QuantityExpr::UpTo { .. }) {
        return (clause, repeat_for);
    }
    let pool = std::mem::replace(count, QuantityExpr::Fixed { value: 1 });
    clause.distribute = None;
    clause.multi_target = None;
    (clause, Some(RepeatCount::sequential(pool)))
}

/// CR 115.6 + CR 601.2c: "cast up to one target <card> …" (Finale of Promise,
''')
sub(Q,'''    .or(value((), tag("open ")))
    .or(alt((''','''    .or(alt((
        value((), tag("open ")),
        // CR 601.2d: "…, then distribute N counters among …" (Crashing Wave).
        value((), tag("distribute ")),
    )))
    .or(alt((''')
T='engine/tests/integration/avatar_draft_cards.rs'
wr(T,rd(T)+'''
/// CR 608.2d + CR 115.10a: Crashing Wave taps its targets, then its caster puts
/// each of the three stun counters on a tapped creature an opponent controls.
#[test]
fn crashing_wave_distributes_stun_counters_among_tapped_creatures() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    let first = scenario.add_vanilla(P1, 2, 2);
    let second = scenario.add_vanilla(P1, 3, 3);
    let untapped = scenario.add_vanilla(P1, 4, 4);
    let wave = scenario
        .add_spell_to_hand_from_oracle(
            P0,
            "Crashing Wave",
            false,
            "Tap up to two target creatures, then distribute three stun counters among any number of tapped creatures your opponents control. (If a permanent with a stun counter would become untapped, remove one from it instead.)",
        )
        .id();
    let mut runner = scenario.build();
    runner.cast(wave).target_objects(&[first, second]).resolve();
    let mut picks = vec![first, first, second].into_iter();
    for _ in 0..8 {
        let WaitingFor::EffectZoneChoice { player, cards, .. } =
            runner.state().waiting_for.clone()
        else {
            break;
        };
        assert_eq!(player, P0);
        assert!(!cards.contains(&untapped));
        runner
            .act(GameAction::SelectCards {
                cards: vec![picks.next().expect("three counters")],
            })
            .expect("choose the recipient");
    }
    let stun = |id| {
        runner.state().objects[&id]
            .counters
            .get(&CounterType::Stun)
            .copied()
            .unwrap_or(0)
    };
    assert_eq!((stun(first), stun(second), stun(untapped)), (2, 1, 0));
}
''')
sub(T,'use engine::types::game_state::WaitingFor;\n','use engine::types::counter::CounterType;\nuse engine::types::game_state::WaitingFor;\n')

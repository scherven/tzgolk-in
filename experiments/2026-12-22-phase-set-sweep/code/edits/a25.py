exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='phase-parser/src/parser/oracle_effect/mod.rs'
sub(M,'''/// CR 611.2a + CR 514.2: shared optional leading duration-prefix combinator for
/// temporary-restriction effect clauses''','''/// CR 603.2d + CR 611.2c: "if a triggered ability of that creature triggers, that
/// ability triggers an additional time" as a resolving instruction (Lwaxana Troi,
/// Charming Guest), whose duration heads the sentence. The chosen creature hosts
/// the doubler, scoped to its own triggered abilities.
#[inline(never)]
fn try_parse_doubles_chosen_objects_triggers(
    text: &str,
    ctx: &ParseContext,
) -> Option<ParsedEffectClause> {
    let lower = text.to_lowercase();
    all_consuming((
        tag::<_, _, OracleError<'_>>("if a triggered ability of "),
        alt((tag("that creature"), tag("that permanent"))),
        tag(" triggers, "),
        alt((tag("that ability"), tag("it"))),
        tag(" triggers an additional time"),
        opt(tag(".")),
    ))
    .parse(lower.trim())
    .ok()?;

    let duration = ctx.stated_clause_duration.clone();
    let doubler = StaticDefinition::new(StaticMode::DoubleTriggers {
        cause: TriggerCause::Any,
    })
    .affected(TargetFilter::SelfRef)
    .resolution_installed();
    let mut clause = parsed_clause(Effect::GenericEffect {
        static_abilities: vec![StaticDefinition::continuous()
            .affected(TargetFilter::ParentTarget)
            .modifications(vec![ContinuousModification::GrantStaticAbility {
                definition: Box::new(doubler),
            }])],
        duration: duration.clone(),
        target: Some(TargetFilter::ParentTarget),
        end_cost: None,
    });
    clause.duration = duration;
    Some(clause)
}

/// CR 611.2a + CR 514.2: shared optional leading duration-prefix combinator for
/// temporary-restriction effect clauses''')
sub(M,'''    // CR 608.2c + CR 611.2a: "If you cast a [quality] spell this way, it gains …"
    // — the gains-modifications cast-permission rider (Strago and Relm; The
''','''    // CR 603.2d: the "if" is the doubler's own event, not a condition to strip.
    if let Some(clause) = try_parse_doubles_chosen_objects_triggers(text, ctx) {
        return clause;
    }
    // CR 608.2c + CR 611.2a: "If you cast a [quality] spell this way, it gains …"
    // — the gains-modifications cast-permission rider (Strago and Relm; The
''')
S='phase-parser/src/parser/swallow_check.rs'
sub(S,'''                | StaticMode::DefilerCostReduction { .. }
        )
    }) {
        return;
    }
    // CR 305.9: "as ~ enters''','''                | StaticMode::DefilerCostReduction { .. }
                // CR 603.2d: "if a triggered ability of that creature triggers" is
                // the event a trigger doubler watches for.
                | StaticMode::DoubleTriggers { .. }
        )
    }) {
        return;
    }
    // CR 305.9: "as ~ enters''')
sub('engine/src/game/triggers.rs','''        .filter_map(|&obj_id| {
            let obj = state.objects.get(&obj_id)?;
            let doubler = super::functioning_abilities::active_static_definitions(state, obj)
                .find(|sd| matches!(sd.mode, StaticMode::DoubleTriggers { .. }))?;
            let StaticMode::DoubleTriggers { cause } = &doubler.mode else {
                unreachable!("filter above guarantees DoubleTriggers");
            };
            Some(crate::types::events::LatchedTriggerDoubler {
                source: trigger_source_context_for_latch(state, obj),
                cause: cause.clone(),
                affected: doubler.affected.clone(),
            })
        })
''','''        .filter_map(|obj_id| state.objects.get(obj_id))
        // CR 603.2d: each doubling ability adds its own extra time, so an object
        // with a printed and a granted one (Roaming Throne + Lwaxana Troi) counts
        // for both.
        .flat_map(|obj| {
            super::functioning_abilities::active_static_definitions(state, obj).filter_map(
                move |doubler| {
                    let StaticMode::DoubleTriggers { cause } = &doubler.mode else {
                        return None;
                    };
                    Some(crate::types::events::LatchedTriggerDoubler {
                        source: trigger_source_context_for_latch(state, obj),
                        cause: cause.clone(),
                        affected: doubler.affected.clone(),
                    })
                },
            )
        })
''')

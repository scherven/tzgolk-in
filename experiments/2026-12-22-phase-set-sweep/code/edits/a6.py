def ed(p,prs,app=''):
    s=open(p).read()
    for a,b in prs:
        assert s.count(a)==1,(p,s.count(a),a[:80]); s=s.replace(a,b)
    open(p,'w').write(s+app)
ed('crates/engine/src/game/replacement.rs',[('''    if !is_regen {
        return ApplyResult::Modified(event);
    }
''','''    if !is_regen {
        let ProposedEvent::Destroy { object_id, .. } = event else {
            return ApplyResult::Modified(event);
        };
        let Some(counters) = destroy_recovery(state, rid) else {
            return ApplyResult::Modified(event);
        };
        recover_instead_of_destruction(state, object_id, counters, events);
        return ApplyResult::Prevented;
    }
'''),('''/// CR 701.19: Regeneration shield applier for Destroy events.
''','''/// CR 614.1a + CR 122.1: the counters a "would be destroyed, instead remove all
/// [type] counters from it and all damage already dealt to it is healed"
/// replacement (Dr. McCoy, Surly Surgeon) takes off the permanent it saves. The
/// whole `execute` is this recovery; `destroy_applier` performs it on the
/// permanent named by the event.
fn destroy_recovery(state: &GameState, rid: ReplacementId) -> Option<CounterType> {
    let execute = stored_replacement_definition(state, rid)?
        .execute
        .as_deref()?;
    let healing = execute.sub_ability.as_deref()?;
    match (execute.effect.as_ref(), healing.effect.as_ref()) {
        (
            Effect::RemoveCounter {
                counter_type: Some(counter_type),
                count: QuantityExpr::Fixed { value: -1 },
                target: TargetFilter::ParentTarget,
                ..
            },
            Effect::RemoveAllDamage {
                target: TargetFilter::ParentTarget,
            },
        ) if healing.sub_ability.is_none() => Some(counter_type.clone()),
        _ => None,
    }
}

/// CR 614.6 + CR 120.6: the permanent isn't destroyed; it loses all `counters`
/// and all damage marked on it. It is not tapped or removed from combat, which
/// only regeneration does (CR 701.19a).
fn recover_instead_of_destruction(
    state: &mut GameState,
    object_id: ObjectId,
    counters: CounterType,
    events: &mut Vec<GameEvent>,
) {
    let count = state
        .objects
        .get(&object_id)
        .and_then(|object| object.counters(Reader::Ability).get(&counters).copied())
        .unwrap_or(0);
    crate::game::effects::counters::apply_counter_removal(
        state, object_id, counters, count, events,
    );
    if state.objects.contains_key(&object_id) {
        crate::game::effects::remove_all_damage::heal_marked_damage(state, object_id);
    }
}

/// CR 701.19: Regeneration shield applier for Destroy events.
'''),('''                let post_effect =
                    post_effect.filter(|_| !matches!(proposed, ProposedEvent::Explore { .. }));
''','''                let post_effect =
                    post_effect.filter(|_| !matches!(proposed, ProposedEvent::Explore { .. }));
                // CR 614.6: `destroy_applier` performs a destruction's recovery
                // itself and returns `Prevented`.
                let post_effect = post_effect.filter(|_| {
                    !matches!(proposed, ProposedEvent::Destroy { .. })
                        || destroy_recovery(state, rid).is_none()
                });
''')])
ed('crates/phase-parser/src/parser/oracle_replacement.rs',[('''    // --- "If ~ would die, {effect}" ---
    let self_would_die''','''    // --- "If {creature} would be destroyed, instead remove all {type} counters
    //     from it and all damage already dealt to it is healed" ---
    if let Some(def) = parse_destroy_recovery_replacement(&norm_lower, &text) {
        return Some(def);
    }

    // --- "If ~ would die, {effect}" ---
    let self_would_die'''),('''/// CR 614.1a: "instead" marks the enchanted-land destruction event as replaced
''','''/// CR 614.1a + CR 122.1 + CR 120.6: "If [permanent] would be destroyed, instead
/// remove all [type] counters from it and all damage already dealt to it is
/// healed" (Dr. McCoy, Surly Surgeon). `ParentTarget` names the permanent whose
/// destruction is replaced; the engine's destroy applier performs both steps.
fn parse_destroy_recovery_replacement(
    norm_lower: &str,
    original_text: &str,
) -> Option<ReplacementDefinition> {
    let (_, (subject, counter_type)) = all_consuming((
        preceded(
            tag::<_, _, OracleError<'_>>("if "),
            take_until(" would be destroyed, "),
        ),
        delimited(
            tag(" would be destroyed, instead remove all "),
            nom_primitives::parse_counter_type_typed,
            (
                tag(" counters from it and all damage already dealt to it is healed"),
                opt(char('.')),
            ),
        ),
    ))
    .parse(norm_lower.trim())
    .ok()?;
    let (filter, rest) = parse_type_phrase_folding(subject);
    if matches!(filter, TargetFilter::Any) || !rest.trim().is_empty() {
        return None;
    }
    let mut execute = AbilityDefinition::new(
        AbilityKind::Spell,
        Effect::RemoveCounter {
            counter_type: Some(counter_type),
            // The "remove all" sentinel.
            count: QuantityExpr::Fixed { value: -1 },
            target: TargetFilter::ParentTarget,
            scope: CounterRemovalScope::Single,
        },
    );
    execute.sub_ability = Some(Box::new(AbilityDefinition::new(
        AbilityKind::Spell,
        Effect::RemoveAllDamage {
            target: TargetFilter::ParentTarget,
        },
    )));
    Some(
        ReplacementDefinition::new(ReplacementEvent::Destroy)
            .valid_card(filter)
            .execute(execute)
            .description(original_text.to_string()),
    )
}

/// CR 614.1a: "instead" marks the enchanted-land destruction event as replaced
''')])

ed('crates/phase-parser/src/parser/oracle_newest_sets_tests.rs',[],'''
/// CR 614.1a: Dr. McCoy, Surly Surgeon replaces a destruction with a recovery.
#[test]
fn would_be_destroyed_instead_recovers() {
    let parsed = parse(
        "When Dr. McCoy enters, put a +1/+1 counter on another target creature you control.\\nIf another creature you control with a +1/+1 counter on it would be destroyed, instead remove all +1/+1 counters from it and all damage already dealt to it is healed.",
        "Dr. McCoy, Surly Surgeon",
        &[],
        &["Creature"],
        &["Human", "Doctor"],
    );
    assert_no_gap(&parsed);
    assert_eq!(parsed.replacements.len(), 1);
    let text = json(&parsed);
    assert_has(&text, &["Destroy", "RemoveCounter", "RemoveAllDamage", "Another"]);
}
''')
ed('crates/engine/tests/integration/mtg_star_trek_draft_cards.rs',[],'''
const SURLY_SURGEON: &str = "When Dr. McCoy enters, put a +1/+1 counter on another target creature you control.\\nIf another creature you control with a +1/+1 counter on it would be destroyed, instead remove all +1/+1 counters from it and all damage already dealt to it is healed.";

/// CR 614.6: Dr. McCoy, Surly Surgeon saves another creature you control with a
/// +1/+1 counter: it keeps its place without the counters or the damage. The
/// second destruction, a creature with no counter and McCoy himself are not saved.
#[test]
fn surly_surgeon_saves_a_creature_with_a_counter_once() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    let mccoy = scenario
        .add_creature_from_oracle(P0, "Dr. McCoy, Surly Surgeon", 2, 3, SURLY_SURGEON)
        .id();
    let patient = scenario.add_creature(P0, "Patient", 2, 2).id();
    let other = scenario.add_creature(P0, "Other", 2, 2).id();
    let kills: Vec<ObjectId> = (0..4)
        .map(|_| {
            scenario
                .add_spell_to_hand_from_oracle(P0, "Kill", true, "Destroy target creature.")
                .with_mana_cost(ManaCost::generic(0))
                .id()
        })
        .collect();
    let mut runner = scenario.build();
    for id in [mccoy, patient] {
        runner
            .state_mut()
            .objects
            .get_mut(&id)
            .unwrap()
            .counters_mut(Reader::Outside)
            .insert(CounterType::Plus1Plus1, 2);
    }
    runner
        .state_mut()
        .objects
        .get_mut(&patient)
        .unwrap()
        .set_damage_marked(1);

    let saved = runner.cast(kills[0]).target_object(patient).resolve();
    saved.assert_zone(&[patient], Zone::Battlefield);
    let object = &saved.state().objects[&patient];
    assert_eq!(object.damage_marked(Reader::Outside), 0);
    assert!(!object.tapped);
    assert_eq!(
        object
            .counters(Reader::Outside)
            .get(&CounterType::Plus1Plus1)
            .copied()
            .unwrap_or(0),
        0
    );
    for (kill, target) in kills[1..].iter().zip([patient, other, mccoy]) {
        runner
            .cast(*kill)
            .target_object(target)
            .resolve()
            .assert_zone(&[target], Zone::Graveyard);
    }
}
''')

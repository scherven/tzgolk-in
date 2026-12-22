exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
L='phase-parser/src/parser/oracle_effect/lower.rs'
sub(L,'''                tag("at this turn's next end of combat, "),
            ),
''','''                tag("at this turn's next end of combat, "),
            ),
            // CR 507.1 + CR 603.7b: "the next combat [phase] this turn" fires once, at the
            // next beginning of combat, and lapses with the turn (Feral Encounter, The
            // Wrath of Khan). Without "this turn" it waits for the next combat of any
            // turn (Legion's Initiative).
            alt((
                value(
                    DelayedTriggerCondition::WhenNextEvent {
                        trigger: Box::new(
                            crate::types::ability::TriggerDefinition::new(
                                crate::types::triggers::TriggerMode::Phase,
                            )
                            .phase(Phase::BeginCombat),
                        ),
                        or_trigger: None,
                        lifetime: crate::types::ability::DelayedTriggerLifetime::ThisTurn,
                    },
                    (
                        tag("at the beginning of the next combat"),
                        opt(tag(" phase")),
                        tag(" this turn, "),
                    ),
                ),
                value(
                    DelayedTriggerCondition::AtNextPhase {
                        phase: Phase::BeginCombat,
                    },
                    (
                        tag("at the beginning of the next combat"),
                        opt(tag(" phase")),
                        tag(", "),
                    ),
                ),
            )),
''')
sub(L,'''/// True when a def is a rider clause bound to the just-created tokens
''','''/// CR 603.7a + CR 608.2c: in "At the beginning of the next combat this turn, gain
/// control of that creature until end of turn. Untap it. It gains haste until end of
/// turn." (The Wrath of Khan) the later sentences belong to the delayed ability: they
/// follow the change of control. Sentence splitting leaves them as siblings of the
/// delayed trigger, where they would happen at once; move them into its body.
pub(super) fn nest_delayed_control_riders(def: &mut AbilityDefinition) {
    fn is_rider(def: &AbilityDefinition) -> bool {
        def.condition.is_none()
            && match &*def.effect {
                Effect::SetTapState { target, state, .. } => {
                    *target == TargetFilter::ParentTarget && *state == TapStateChange::Untap
                }
                Effect::GenericEffect {
                    static_abilities, ..
                } => static_abilities.iter().all(|grant| {
                    grant.affected == Some(TargetFilter::ParentTarget)
                        && grant.modifications.iter().all(|modification| {
                            matches!(modification, ContinuousModification::AddKeyword { .. })
                        })
                }),
                _ => false,
            }
    }

    let mut cursor = Some(def);
    while let Some(node) = cursor {
        let riders_follow = {
            let mut rider = node.sub_ability.as_deref();
            let mut any = false;
            let mut all = true;
            while let Some(current) = rider {
                any = true;
                all &= is_rider(current);
                rider = current.sub_ability.as_deref();
            }
            any && all
        };
        if riders_follow {
            if let Effect::CreateDelayedTrigger { effect: body, .. } = node.effect.as_mut() {
                if matches!(
                    &*body.effect,
                    Effect::GainControl {
                        target: TargetFilter::ParentTarget,
                        ..
                    }
                ) && body.sub_ability.is_none()
                {
                    body.sub_ability = node.sub_ability.take();
                    return;
                }
            }
        }
        cursor = node.sub_ability.as_deref_mut();
    }
}

/// True when a def is a rider clause bound to the just-created tokens
''')
A='phase-parser/src/parser/oracle_effect/assembly.rs'
sub(A,'''    nest_whenever_this_turn_token_cleanup_delayed_trigger,
''','''    nest_delayed_control_riders, nest_whenever_this_turn_token_cleanup_delayed_trigger,
''')
sub(A,'''    nest_whenever_this_turn_token_cleanup_delayed_trigger(&mut result);
''','''    nest_whenever_this_turn_token_cleanup_delayed_trigger(&mut result);
    nest_delayed_control_riders(&mut result);
''')

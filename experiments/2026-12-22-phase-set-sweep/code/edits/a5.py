def ed(p,prs,app=''):
    s=open(p).read()
    for a,b in prs:
        assert s.count(a)==1,(p,s.count(a),a[:80]); s=s.replace(a,b)
    open(p,'w').write(s+app)
ed('crates/engine/src/types/events.rs',[('''        /// `None` for self-initiated taps (mana abilities, attacking, crew, costs).
''','''        /// CR 702.194a: a creature tapped to pay a spell's teamwork cost names
        /// that spell (`TriggerMode::Taps` with a `StackSpell` `valid_source`).
        /// `None` for other self-initiated taps (mana abilities, attacking, crew,
        /// costs).
''')])
ed('crates/engine/src/game/casting_costs.rs',[('''    for tap in selected {
        let direction = super::casting::find_tap_creatures_cost(&tap.cost)
            .map_or(TapStateChange::Tap, |(_, _, direction)| direction);
''','''    for tap in selected {
        let tap_cost = super::casting::find_tap_creatures_cost(&tap.cost);
        let is_teamwork = tap_cost.is_some_and(|(requirement, _, _)| {
            matches!(
                requirement,
                crate::types::ability::TapCreaturesRequirement::Aggregate { .. }
            )
        });
        let direction = tap_cost.map_or(TapStateChange::Tap, |(_, _, direction)| direction);
        let first_event = events.len();
'''),('''                    super::restrictions::untap_permanent_for_cost(state, id, events)?;
                }
            }
        }
    }
''','''                    super::restrictions::untap_permanent_for_cost(state, id, events)?;
                }
            }
        }
        if is_teamwork {
            name_teamwork_taps(pending.object_id, &mut events[first_event..]);
        }
    }
'''),('''fn has_tapped_replicate_reservation(''','''/// CR 702.194a: teamwork is the one spell cost paid by tapping creatures with a
/// total power. Its taps name the spell they pay for, so "becomes tapped to pay a
/// teamwork cost" (Agent Maria Hill) can tell them from every other tap.
fn name_teamwork_taps(spell: ObjectId, tap_events: &mut [GameEvent]) {
    for event in tap_events {
        if let GameEvent::PermanentTapped {
            caused_by: caused_by @ None,
            ..
        } = event
        {
            *caused_by = Some(spell);
        }
    }
}

fn has_tapped_replicate_reservation('''),('''        pay_tap_creatures_selection(
            state,
            min_count,
            count,
            mode,
            direction,
            legal_creatures,
            chosen,
            events,
        )?;
    }
    finish_pending_cost_or_cast(state, player, pending, events)
''','''        let is_teamwork = pending.activation_ability_index.is_none()
            && matches!(mode, TapCreaturesSelectionMode::Aggregate(_));
        let first_event = events.len();
        pay_tap_creatures_selection(
            state,
            min_count,
            count,
            mode,
            direction,
            legal_creatures,
            chosen,
            events,
        )?;
        if is_teamwork {
            name_teamwork_taps(pending.object_id, &mut events[first_event..]);
        }
    }
    finish_pending_cost_or_cast(state, player, pending, events)
''')])
ed('crates/engine/src/game/trigger_matchers.rs',[('''        // If valid_card is set, check the tapped object matches (e.g. "opponent's creature")
        if trigger''','''        // CR 702.194a: "becomes tapped to pay a teamwork cost" needs a tap that
        // names the spell with teamwork it paid for. A resolved spell's own "tap
        // target creature" also names its spell, which is in the graveyard by then.
        if matches!(trigger.valid_source, Some(TargetFilter::StackSpell))
            && !caused_by
                .and_then(|cause| state.objects.get(&cause))
                .is_some_and(|spell| {
                    !matches!(spell.zone, Zone::Battlefield | Zone::Graveyard)
                        && spell
                            .keywords
                            .iter()
                            .any(|keyword| matches!(keyword, Keyword::Teamwork(_)))
                })
        {
            return false;
        }
        // If valid_card is set, check the tapped object matches (e.g. "opponent's creature")
        if trigger''')])
ed('crates/phase-parser/src/parser/oracle_trigger.rs',[('''                if let Some(constraint) = parse_leading_turn_constraint(remaining) {
                    def.constraint = Some(constraint);
                }
            }
            SimpleEvent::TappedForMana''','''                if let Some(constraint) = parse_leading_turn_constraint(remaining) {
                    def.constraint = Some(constraint);
                }
                // CR 702.194a: "becomes tapped to pay a teamwork cost" (Agent
                // Maria Hill): only a tap that pays a spell's teamwork cost.
                if terminated(
                    tag::<_, _, OracleError<'_>>("to pay a teamwork cost"),
                    alt((value((), eof), value((), peek(tag(","))))),
                )
                .parse(remaining.trim_start())
                .is_ok()
                {
                    def.valid_source = Some(TargetFilter::StackSpell);
                }
            }
            SimpleEvent::TappedForMana''')])
ed('crates/phase-parser/src/parser/oracle_trigger_tests.rs',[('''    assert_eq!(def.valid_card, Some(TargetFilter::SelfRef));
}

/// CR 701.26 + CR 603.2c: Batched plural form "become tapped" for
''','''    assert_eq!(def.valid_card, Some(TargetFilter::SelfRef));
    assert_eq!(def.valid_source, None);
}

/// CR 702.194a: Agent Maria Hill's trigger is limited to teamwork taps.
#[test]
fn trigger_becomes_tapped_to_pay_a_teamwork_cost() {
    let def = parse_trigger_line(
        "Whenever Agent Maria Hill becomes tapped to pay a teamwork cost, put a +1/+1 counter on her and draw a card.",
        "Agent Maria Hill",
    );
    assert_eq!(def.mode, TriggerMode::Taps);
    assert_eq!(def.valid_card, Some(TargetFilter::SelfRef));
    assert_eq!(def.valid_source, Some(TargetFilter::StackSpell));
}

/// CR 701.26 + CR 603.2c: Batched plural form "become tapped" for
''')])
ed('crates/engine/tests/integration/teamwork_keyword.rs',[],'''
const AGENT_MARIA_HILL: &str = "Whenever Agent Maria Hill becomes tapped to pay a teamwork cost, put a +1/+1 counter on her and draw a card.";

/// CR 702.194a + CR 603.2e: Agent Maria Hill triggers when she is tapped to pay a
/// teamwork cost, and not when she becomes tapped by attacking.
#[test]
fn agent_maria_hill_triggers_only_on_a_teamwork_tap() {
    for pays_teamwork in [true, false] {
        let mut scenario = GameScenario::new();
        scenario.at_phase(Phase::PreCombatMain);
        for index in 0..3 {
            scenario.add_spell_to_library_top(P0, &format!("Library {index}"), false);
        }
        let hill = scenario
            .add_creature_from_oracle(P0, "Agent Maria Hill", 2, 2, AGENT_MARIA_HILL)
            .id();
        let victim = scenario.add_creature(PlayerId(1), "Victim", 1, 1).id();
        let mut builder =
            scenario.add_spell_to_hand_from_oracle(P0, "Cruel Alliance", false, CRUEL_ALLIANCE);
        builder.with_mana_cost(ManaCost::Cost {
            shards: vec![],
            generic: 0,
        });
        let spell = builder.id();
        let mut runner = scenario.build();
        if pays_teamwork {
            let card_id = runner.state().objects[&spell].card_id;
            runner
                .act(GameAction::CastSpell {
                    object_id: spell,
                    card_id,
                    targets: vec![],
                    payment_mode: CastPaymentMode::Auto,
                })
                .expect("casting Cruel Alliance must be accepted");
            drive_cast_paying_teamwork(&mut runner, &[hill], victim);
        } else {
            runner.advance_to_combat();
            runner
                .declare_attackers(&[(
                    hill,
                    engine::game::combat::AttackTarget::Player(PlayerId(1)),
                )])
                .expect("Agent Maria Hill attacks");
        }
        assert!(runner.state().objects[&hill].tapped, "reach: she is tapped");
        resolve_stack(&mut runner);
        let counters = runner.state().objects[&hill]
            .counters(engine::game::object_reads::Reader::Outside)
            .get(&engine::types::counter::CounterType::Plus1Plus1)
            .copied()
            .unwrap_or(0);
        assert_eq!(
            counters,
            u32::from(pays_teamwork),
            "pays teamwork: {pays_teamwork}"
        );
        let hand = runner.state().players[0].hand.len();
        // Without teamwork, Cruel Alliance is still in hand; with it, she drew one.
        assert_eq!(hand, 1, "pays teamwork: {pays_teamwork}");
        assert_eq!(
            runner.state().objects[&spell].zone == engine::types::zones::Zone::Hand,
            !pays_teamwork
        );
    }
}
''')

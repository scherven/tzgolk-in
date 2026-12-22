exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
A='phase-ast/src/types/ability.rs'
M='phase-parser/src/parser/oracle_effect/mod.rs'
T='engine/tests/integration/avatar_draft_cards.rs'
C='engine/src/game/casting.rs'
F='engine/src/game/effects/cast_from_zone.rs'
sub(A,'''    ManaValue {
        comparator: Comparator,
        value: QuantityExpr,
    },
}

/// CR 712.11b-c''','''    ManaValue {
        comparator: Comparator,
        value: QuantityExpr,
    },
    /// CR 102.1 + CR 601.3: the spell may be cast only during this player's turn
    /// ("you may cast the exiled card during your turn", Hama, the Bloodbender).
    /// The grant fixes `You` to a `SpecificPlayer`, because the card's own
    /// controller can be another player.
    DuringTurnOf { player: ControllerRef },
}

/// CR 712.11b-c''')
s=rd(A)
a='''prints the same pairing but does NOT reach this variant today: its
        /// "waterbending {X}" is not recognised by `parse_alt_ability_cost_rider`,
        /// so the grant lowers to `ExileWithAltCost`.
'''
assert a in s
s=s.replace(a,'''prints the same pairing ("by waterbending {X} rather than paying its mana
        /// cost" for as long as you control Hama).
''')
wr(A,s)
sub('engine/src/game/ability_scan.rs','''        } => scan_quantity_expr(value, mode),
    }
}

fn scan_library_position''','''        } => scan_quantity_expr(value, mode),
        // CR 102.1: whose turn it is, like `StaticCondition::DuringYourTurn`.
        CastPermissionConstraint::DuringTurnOf { player: _ } => Axes::NONE,
    }
}

fn scan_library_position''')
sub('engine/src/game/effects/mod.rs','''            } => quantity_expr_counts_population_matching(value, leaf),
        };
    let has_face_down''','''            } => quantity_expr_counts_population_matching(value, leaf),
            crate::types::ability::CastPermissionConstraint::DuringTurnOf { player: _ } => false,
        };
    let has_face_down''')
sub('engine/src/game/quantity.rs','''        CastPermissionConstraint::ManaValue { value, .. } => {
            quantity_is_cast_stable_for_pre_cast(value)
        }
''','''        CastPermissionConstraint::ManaValue { value, .. } => {
            quantity_is_cast_stable_for_pre_cast(value)
        }
        // Casting a spell never changes whose turn it is.
        CastPermissionConstraint::DuringTurnOf { .. } => true,
''')
sub(C,'''            let required = resolve_quantity(state, value, obj.controller, obj.id);
            comparator.evaluate(resulting_mv as i32, required)
        }
        None => true,''','''            let required = resolve_quantity(state, value, obj.controller, obj.id);
            comparator.evaluate(resulting_mv as i32, required)
        }
        // CR 102.1: the grant recorded which player's turn it is limited to.
        Some(CastPermissionConstraint::DuringTurnOf { player }) => match player {
            crate::types::ability::ControllerRef::SpecificPlayer { id } => {
                state.active_player == *id
            }
            _ => state.active_player == obj.controller,
        },
        None => true,''')
sub(C,'''    // CR 118.3 + CR 601.2f-h: A mandatory choice of additional costs is
    // castable only when''','''    // CR 118.9 + CR 118.3: waterbending as the elected alternative cost (Hama, the
    // Bloodbender) is a mana payment that untapped artifacts and creatures help
    // with, and the spell can be cast only if it can be paid.
    if let Some(AbilityCost::Waterbend { cost }) =
        casting_costs::elected_cast_alternative_ability_cost(
            state,
            player,
            prepared.object_id,
            prepared.casting_variant,
            prepared.casting_permission_index,
        )
    {
        if !can_feasibly_pay_mana_cost_with_tap_payment_mode(
            state,
            player,
            prepared.object_id,
            &cost,
            ConvokeMode::Waterbend,
        ) {
            return false;
        }
    }

    // CR 118.3 + CR 601.2f-h: A mandatory choice of additional costs is
    // castable only when''')
sub(F,'''    let (comparator, value) = match constraint {
        Some(CastPermissionConstraint::ManaValue { comparator, value }) => (comparator, value),''','''    let (comparator, value) = match constraint {
        Some(CastPermissionConstraint::ManaValue { comparator, value }) => (comparator, value),
        // CR 109.5: "your turn" is the turn of the player the grant names.
        Some(CastPermissionConstraint::DuringTurnOf {
            player: ControllerRef::You,
        }) => {
            return Some(CastPermissionConstraint::DuringTurnOf {
                player: ControllerRef::SpecificPlayer {
                    id: ability.controller,
                },
            })
        }''')
sub(F,'''        if let Some(obj) = state.objects.get_mut(&obj_id) {
            // CR 611.2a + CR 118.9: The cast-from-zone effect is granted by an''','''        // CR 202.3: "waterbending {X} ..., where X is its mana value" is this card's
        // mana value, fixed while it stays in exile.
        let alt_ability_cost = alt_ability_cost.as_ref().map(|cost| {
            crate::game::keywords::resolve_self_mana_in_ability_cost(state, obj_id, cost)
        });
        if let Some(obj) = state.objects.get_mut(&obj_id) {
            // CR 611.2a + CR 118.9: The cast-from-zone effect is granted by an''')
sub('engine/src/game/keywords.rs','''            cost: resolve_keyword_mana_cost(state, source_id, mana),
        },
        AbilityCost::Composite { costs } => AbilityCost::Composite {
            costs: costs
                .iter()
                .map(|sub| resolve_self_mana_in_ability_cost''','''            cost: resolve_keyword_mana_cost(state, source_id, mana),
        },
        AbilityCost::Waterbend { cost: mana } => AbilityCost::Waterbend {
            cost: resolve_keyword_mana_cost(state, source_id, mana),
        },
        AbilityCost::Composite { costs } => AbilityCost::Composite {
            costs: costs
                .iter()
                .map(|sub| resolve_self_mana_in_ability_cost''')
sub(M,'''    // CR 702.62a + CR 118.9: "pay its suspend cost rather than its mana cost"
    // (The Face of Boe).''','''    // CR 118.9 + CR 202.3: "by waterbending {X} rather than paying its mana cost,
    // where X is its mana value" (Hama, the Bloodbender).
    if nom_primitives::scan_contains(lower, "by waterbending {x} rather than") {
        return Some(crate::types::ability::AbilityCost::Waterbend {
            cost: ManaCost::SelfManaValue,
        });
    }
    // CR 702.62a + CR 118.9: "pay its suspend cost rather than its mana cost"
    // (The Face of Boe).''')
sub(M,'''    if let Some((after_anaphor, matched_anaphor)) = anaphor_match {
''','''    if let Some((after_anaphor, matched_anaphor)) = anaphor_match {
        // CR 601.3: "cast the exiled card during your turn".
        let constraint = constraint.or_else(|| {
            tag::<_, _, E>(" during your turn")
                .parse(after_anaphor)
                .is_ok()
                .then_some(CastPermissionConstraint::DuringTurnOf {
                    player: ControllerRef::You,
                })
        });
''')
sub(M,'''            lower_untargeted_counter_division(&text_no_qty, clause, repeat_for);
''','''            lower_untargeted_counter_division(&text_no_qty, clause, repeat_for);
        let clause = bind_pick_to_declared_players_graveyard(&text_no_qty, clause, ctx);
''')
sub(M,'''/// The origin phrase `apply_cast_target_suffixes` took the cast target's zone
''','''/// CR 404.1 + CR 608.2c: "target opponent mills three cards. Exile up to one
/// noncreature, nonland card from that player's graveyard" (Hama, the Bloodbender;
/// Grasping Tentacles puts one onto the battlefield): the card is picked as the
/// ability resolves, out of the graveyard of the player an earlier clause targeted.
/// The zone reader keeps "that player's graveyard" as a bare zone.
fn bind_pick_to_declared_players_graveyard(
    text: &str,
    mut clause: ParsedEffectClause,
    ctx: &ParseContext,
) -> ParsedEffectClause {
    let Effect::ChangeZone {
        origin: Some(Zone::Graveyard),
        target: target @ (TargetFilter::Typed(_) | TargetFilter::Or { .. }),
        ..
    } = &mut clause.effect
    else {
        return clause;
    };
    let Some(owner) = ctx.declared_player_scope.clone() else {
        return clause;
    };
    let lower = text.to_ascii_lowercase();
    if scan_contains_phrase(&lower, "card from that player's graveyard")
        && !scan_contains_phrase(&lower, "target")
    {
        add_target_filter_properties(target, &[FilterProp::Owned { controller: owner }], None);
    }
    clause
}

/// The origin phrase `apply_cast_target_suffixes` took the cast target's zone
''')
wr(T,rd(T)+'''
/// CR 118.9 + CR 601.3 + CR 404.1: Hama exiles from the milled opponent's
/// graveyard only, and the card is cast on your turn by waterbending its mana value.
#[test]
fn hama_waterbends_for_the_exiled_card_on_your_turn() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    for _ in 0..3 {
        scenario.add_land_to_library_top(P1, "Milled Land");
    }
    let mine = scenario
        .add_spell_to_graveyard(P0, "Own Shock", true)
        .id();
    let shock = scenario
        .add_spell_to_graveyard(P1, "Healing Rush", true)
        .from_oracle_text("You gain 3 life.")
        .with_mana_cost(engine::types::mana::ManaCost::generic(2))
        .id();
    let helpers = [scenario.add_vanilla(P0, 1, 1), scenario.add_vanilla(P0, 1, 1)];
    let hama = scenario
        .add_creature_to_hand(P0, "Hama, the Bloodbender", 3, 3)
        .from_oracle_text(
            "When Hama enters, target opponent mills three cards. Exile up to one noncreature, nonland card from that player's graveyard. For as long as you control Hama, you may cast the exiled card during your turn by waterbending {X} rather than paying its mana cost, where X is its mana value. (While paying a waterbend cost, you can tap your artifacts and creatures to help. Each one pays for {1}.)",
        )
        .with_mana_cost(engine::types::mana::ManaCost::generic(0))
        .id();
    let mut runner = scenario.build();
    runner.cast(hama).resolve();
    for _ in 0..16 {
        let action = match runner.state().waiting_for.clone() {
            WaitingFor::EffectZoneChoice { cards, .. } => {
                assert!(!cards.contains(&mine), "only the milled player's graveyard");
                assert!(cards.contains(&shock));
                GameAction::SelectCards { cards: vec![shock] }
            }
            WaitingFor::TriggerTargetSelection { .. } => GameAction::ChooseTarget {
                target: Some(TargetRef::Player(P1)),
            },
            _ if runner.state().stack.is_empty() => break,
            _ => GameAction::PassPriority,
        };
        runner.act(action).expect("resolve Hama's trigger");
    }
    assert_eq!(runner.state().objects[&shock].zone, Zone::Exile);
    let can_cast = |runner: &engine::game::scenario::GameRunner| {
        engine::ai_support::legal_actions(runner.state())
            .iter()
            .any(|action| matches!(action, GameAction::CastSpell { object_id, .. } if *object_id == shock))
    };
    assert!(can_cast(&runner), "two creatures can waterbend {{2}}");
    runner.state_mut().active_player = P1;
    assert!(!can_cast(&runner), "not on an opponent's turn");
    runner.state_mut().active_player = P0;
    for helper in helpers {
        runner.state_mut().objects.get_mut(&helper).unwrap().tapped = true;
    }
    runner.state_mut().objects.get_mut(&hama).unwrap().tapped = true;
    assert!(!can_cast(&runner), "nothing left to waterbend with");
}
''')

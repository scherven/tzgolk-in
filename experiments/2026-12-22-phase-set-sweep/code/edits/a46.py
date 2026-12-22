exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
A='phase-ast/src/types/ability.rs'
M='phase-parser/src/parser/oracle_effect/mod.rs'
I='phase-parser/src/parser/oracle_effect/imperative.rs'
C='phase-parser/src/parser/oracle_ir/effect_chain.rs'
G='engine/src/game/effects/change_zone.rs'
D='engine/src/game/effects/delayed_trigger.rs'
F='engine/src/game/effects/mod.rs'
N='engine/src/game/ability_scan.rs'
T='engine/tests/integration/edge_of_eternities_draft_cards.rs'
sub(A,'''    pub noun: TargetFilter,
    pub destination: Zone,
    pub recipient: ControllerRef,
}''','''    pub noun: TargetFilter,
    pub destination: Zone,
    /// CR 400.3: whose zone the objects arrived in ("put into your graveyard this
    /// way"); `None` for any player's ("put into a graveyard this way").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipient: Option<ControllerRef>,
}''')
sub(M,'''/// CR 400.3 + CR 400.7j + CR 608.2d: A mandatory singular return from a
/// preceding instruction's arrivals in the spell controller's graveyard.''','''/// CR 400.3 + CR 400.7j + CR 608.2d: A mandatory singular return from a
/// preceding instruction's arrivals in the spell controller's graveyard, or in
/// any graveyard ("put into a graveyard this way", Zero Point Ballad).''')
sub(M,'''    let (rest, _) = all_consuming((
        tag("return "),
        verify(nom_primitives::parse_number, |count| *count == 1),
        tag(" creature card "),
        tag("put into "),
        tag("your graveyard "),''','''    let (rest, (_, _, _, _, recipient, ..)) = all_consuming((
        tag("return "),
        verify(nom_primitives::parse_number, |count| *count == 1),
        tag(" creature card "),
        tag("put into "),
        alt((
            value(Some(ControllerRef::You), tag("your graveyard ")),
            value(None, tag("a graveyard ")),
        )),''')
sub(M,'''    .parse(input.trim())?;
    Ok((
        rest,
        crate::types::ability::ReturnResultReadSpec {
            noun: TypedFilter::creature()
                .properties(vec![
                    FilterProp::InZone {
                        zone: Zone::Graveyard,
                    },
                    FilterProp::Owned {
                        controller: ControllerRef::You,
                    },
                ])
                .into(),
            destination: Zone::Graveyard,
            recipient: ControllerRef::You,
        },
    ))''','''    .parse(input.trim())?;
    let mut properties = vec![FilterProp::InZone {
        zone: Zone::Graveyard,
    }];
    properties.extend(
        recipient
            .clone()
            .map(|controller| FilterProp::Owned { controller }),
    );
    Ok((
        rest,
        crate::types::ability::ReturnResultReadSpec {
            noun: TypedFilter::creature().properties(properties).into(),
            destination: Zone::Graveyard,
            recipient,
        },
    ))''')
sub(I,'''            destination: Zone::Hand,
            recipient: ControllerRef::You,
        }),''','''            destination: Zone::Hand,
            recipient: Some(ControllerRef::You),
        }),''')
sub(C,'''producer.recipient.as_ref() == Some(&reader.recipient)''','''producer.recipient == reader.recipient''')
sub(N,'''        .or(scan_controller_ref(recipient))
}''','''        .or(recipient.as_ref().map_or(Axes::NONE, scan_controller_ref))
}''')
sub(D,'''        if spec.recipient != crate::types::ability::ControllerRef::You {''','''        if spec.recipient != Some(crate::types::ability::ControllerRef::You) {''')
sub(F,'''                                    recipient: ControllerRef::You,
                                },
                            ),
                        ));''','''                                    recipient: Some(ControllerRef::You),
                                },
                            ),
                        ));''')
sub(G,'''            if spec.destination != Zone::Graveyard || spec.recipient != ControllerRef::You {''','''            if spec.destination != Zone::Graveyard
                || !matches!(spec.recipient, None | Some(ControllerRef::You))
            {''')
sub(G,'''    let recorded_arrivals = ability
        .reads_return_result''','''    // CR 400.3: a card goes to its owner's graveyard, so "put into your graveyard
    // this way" is limited to the controller's own cards; "a graveyard" is not.
    let any_graveyard = matches!(
        &ability.reads_return_result,
        Some((
            _,
            crate::types::ability::InstructionResultRead::ZoneChanges(
                crate::types::ability::ReturnResultReadSpec {
                    recipient: None,
                    ..
                }
            )
        ))
    );
    let recorded_arrivals = ability
        .reads_return_result''')
sub(G,'''                    object.is_represented_by_a_card()
                        && state.object_in_players_zone(object, Zone::Graveyard, ability.controller)
''','''                    let graveyard_owner = if any_graveyard {
                        object.owner
                    } else {
                        ability.controller
                    };
                    object.is_represented_by_a_card()
                        && state.object_in_players_zone(object, Zone::Graveyard, graveyard_owner)
''')
sub(G,'''                                && record.arrival.owner == ability.controller
                                && record.recorded_zone_change_successor()''','''                                && record.arrival.owner == graveyard_owner
                                && record.recorded_zone_change_successor()''')
sub(G,'''                destination: Zone::Graveyard,
                recipient: ControllerRef::You,
            }),''','''                destination: Zone::Graveyard,
                recipient: Some(ControllerRef::You),
            }),''')
wr(T,rd(T)+'''
/// CR 608.2c + CR 400.3: with X = 6, Zero Point Ballad returns one of the creature
/// cards it put into any graveyard; with X = 5 it returns nothing.
#[test]
fn zero_point_ballad_returns_a_destroyed_creature_from_any_graveyard() {
    for (x, returns) in [(5, false), (6, true)] {
        let mut scenario = GameScenario::new();
        scenario.at_phase(Phase::PreCombatMain);
        let mine = scenario.add_creature(P0, "Own Bear", 2, 2).id();
        let theirs = scenario.add_creature(P1, "Rival Giant", 5, 5).id();
        let old = scenario
            .add_creature_to_graveyard(P1, "Long Dead", 3, 3)
            .id();
        let spell = scenario
            .add_spell_to_hand_from_oracle(
                P0,
                "Zero Point Ballad",
                false,
                "Destroy all creatures with toughness X or less. You lose X life. If X is 6 or more, return a creature card put into a graveyard this way to the battlefield under your control.",
            )
            .with_mana_cost(engine::types::mana::ManaCost::Cost {
                shards: vec![
                    engine::types::mana::ManaCostShard::X,
                    engine::types::mana::ManaCostShard::Black,
                ],
                generic: 0,
            })
            .id();
        scenario.with_mana_pool(
            P0,
            (0..x + 1)
                .map(|_| {
                    engine::types::mana::ManaUnit::new(
                        engine::types::mana::ManaType::Black,
                        engine::types::identifiers::ObjectId(0),
                        false,
                        vec![],
                    )
                })
                .collect(),
        );
        let mut runner = scenario.build();
        runner.cast(spell).x(x).resolve();
        assert_eq!(runner.state().players[0].life, 20 - x as i32);
        assert_eq!(runner.state().objects[&mine].zone, Zone::Graveyard);
        if returns {
            let WaitingFor::EffectZoneChoice { cards, .. } = runner.state().waiting_for.clone()
            else {
                panic!("the return is offered: {:?}", runner.state().waiting_for);
            };
            assert_eq!(cards.len(), 2);
            assert!(cards.contains(&mine) && cards.contains(&theirs) && !cards.contains(&old));
            runner
                .act(GameAction::SelectCards {
                    cards: vec![theirs],
                })
                .expect("return the rival's creature");
            assert_eq!(runner.state().objects[&theirs].zone, Zone::Battlefield);
            assert_eq!(runner.state().objects[&theirs].controller, P0);
        } else {
            assert_eq!(runner.state().objects[&theirs].zone, Zone::Graveyard);
        }
    }
}
''')

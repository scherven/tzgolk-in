exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
Q='phase-parser/src/parser/oracle_effect/sequence.rs'
T='engine/tests/integration/avatar_draft_cards.rs'
sub(Q,'''                                        exile_conjunct_prepend(&before_lower, remainder_trimmed)
                                    })
''','''                                        exile_conjunct_prepend(&before_lower, remainder_trimmed)
                                    })
                                    .or_else(|| {
                                        return_conjunct_prepend(&before_lower, remainder_trimmed)
                                    })
''')
sub(Q,'''/// CR 701.13 + CR 608.2c: verb-gapping in a conjoined exile cost — "exile a
''','''/// CR 608.2c: verb-gapping in a conjoined return — "return this card to its owner's
/// hand and up to one creature card milled this way to the battlefield under your
/// control" (Avatar Destiny). Each half names its own destination, so the halves are
/// two moves and the second regains its verb.
fn return_conjunct_prepend(before_lower: &str, remainder_trimmed: &str) -> Option<String> {
    (
        take_until::<_, _, OracleError<'_>>("return "),
        take_until(" owner's hand"),
        tag(" owner's hand"),
        eof,
    )
        .parse(before_lower.trim_end())
        .ok()?;
    let remainder_lower = remainder_trimmed.to_ascii_lowercase();
    (
        tag::<_, _, OracleError<'_>>("up to one "),
        take_until(" to the battlefield"),
    )
        .parse(remainder_lower.as_str())
        .ok()?;
    Some("return ".to_string())
}

/// CR 701.13 + CR 608.2c: verb-gapping in a conjoined exile cost — "exile a
''')
wr(T,rd(T)+'''
/// CR 608.2c: Avatar Destiny returns itself to its owner's hand and one of the
/// milled creature cards to the battlefield.
#[test]
fn avatar_destiny_returns_itself_and_a_milled_creature() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    let old = scenario.add_creature_to_graveyard(P0, "Old Corpse", 6, 6).id();
    let milled = scenario
        .add_creature_to_library_top(P0, "Milled Bear", 2, 2)
        .id();
    let host = scenario.add_vanilla(P0, 1, 1);
    let aura = scenario
        .add_creature(P0, "Avatar Destiny", 0, 0)
        .as_enchantment()
        .with_subtypes(vec!["Aura"])
        .from_oracle_text(
            "Enchant creature you control\\nWhen enchanted creature dies, mill a card. Return this card to its owner's hand and up to one creature card milled this way to the battlefield under your control.",
        )
        .id();
    scenario.attach(aura, host);
    let bolt = scenario
        .add_spell_to_hand_from_oracle(P0, "Doom", true, "Destroy target creature.")
        .id();
    let mut runner = scenario.build();
    runner.cast(bolt).target_object(host).resolve();
    for _ in 0..16 {
        let action = match runner.state().waiting_for.clone() {
            WaitingFor::EffectZoneChoice { cards, .. }
            | WaitingFor::ChooseFromZoneChoice { cards, .. } => {
                assert_eq!(cards, vec![milled]);
                GameAction::SelectCards { cards }
            }
            _ if runner.state().stack.is_empty() => break,
            _ => GameAction::PassPriority,
        };
        runner.act(action).expect("resolve the trigger");
    }
    assert_eq!(runner.state().objects[&aura].zone, Zone::Hand);
    assert_eq!(runner.state().objects[&milled].zone, Zone::Battlefield);
    assert_eq!(runner.state().objects[&old].zone, Zone::Graveyard);
}
''')

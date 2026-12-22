exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
U='phase-parser/src/parser/oracle_effect/subject.rs'
M='phase-parser/src/parser/oracle_effect/mod.rs'
T='engine/tests/integration/edge_of_eternities_draft_cards.rs'
sub(U,'''/// Return the recipient phrase of a "deals N damage to <recipient>" predicate —
''','''/// CR 120.1 + CR 303.4b / CR 301.5a: "enchanted creature deals damage equal to its
/// power to any other target" (Pain for All), "enchanted creature deals 1 damage to
/// target creature with flying" (Dizzying Gaze) — the host, not the Aura or
/// Equipment, is the damage source, and "its power" is the host's. Lowered as a
/// one-member source set, like the declared-slot form above. A recipient named
/// through the host ("its owner") keeps its own reading.
pub(super) fn try_parse_attached_host_deals_damage(
    text: &str,
    ctx: &mut ParseContext,
) -> Option<ParsedEffectClause> {
    let verb_start = find_predicate_start(text)?;
    let subject_lower = text[..verb_start].trim().to_lowercase();
    let (_, attachment) = all_consuming(terminated(
        alt((
            value(
                FilterProp::EnchantedBy,
                tag::<_, _, OracleError<'_>>("enchanted "),
            ),
            value(FilterProp::EquippedBy, tag("equipped ")),
        )),
        tag("creature"),
    ))
    .parse(subject_lower.as_str())
    .ok()?;
    let predicate = text[verb_start..].trim();
    let predicate_lower = predicate.to_lowercase();
    tag::<_, _, OracleError<'_>>("deals ")
        .parse(predicate_lower.as_str())
        .ok()?;
    let (mut amount, target) =
        match super::lower::try_parse_damage(&predicate_lower, predicate, ctx)? {
            Effect::DealDamage {
                amount,
                target,
                damage_source: None,
                ..
            } => (amount, target),
            _ => return None,
        };
    if target.is_context_ref() {
        return None;
    }
    if crate::types::ability::quantity_expr_contains_scope(&amount, ObjectScope::Anaphoric) {
        super::rebind_anaphoric_object_scope(&mut amount, ObjectScope::BatchSource);
    } else if !matches!(amount, QuantityExpr::Fixed { .. }) {
        return None;
    }
    Some(super::parsed_clause(Effect::EachSourceDealsDamage {
        sources: TargetFilter::Typed(TypedFilter::creature().properties(vec![attachment])),
        amount,
        recipient: EachDamageRecipient::Shared(target),
    }))
}

/// Return the recipient phrase of a "deals N damage to <recipient>" predicate —
''')
sub(M,'''    if let Some(clause) = try_parse_declared_slot_deals_damage(text, ctx) {
        return clause;
    }
''','''    if let Some(clause) = try_parse_declared_slot_deals_damage(text, ctx) {
        return clause;
    }
    // CR 120.1: "enchanted creature deals … damage to …" — the host deals it.
    if let Some(clause) = try_parse_attached_host_deals_damage(text, ctx) {
        return clause;
    }
''')
sub(M,'''    parse_dealt_damage_this_way_subject, try_parse_declared_slot_deals_damage,''','''    parse_dealt_damage_this_way_subject, try_parse_attached_host_deals_damage,
    try_parse_declared_slot_deals_damage,''')
wr(T,rd(T)+'''
/// CR 120.1: Pain for All's enchanted creature deals its own power, and is the source.
#[test]
fn pain_for_all_hits_with_the_enchanted_creatures_power() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    let host = scenario
        .add_creature(P0, "Linked Bear", 3, 3)
        .from_oracle_text("Lifelink")
        .id();
    let aura = scenario
        .add_creature_to_hand(P0, "Pain for All", 0, 0)
        .as_enchantment()
        .with_subtypes(vec!["Aura"])
        .from_oracle_text(
            "Enchant creature you control\\nWhen this Aura enters, enchanted creature deals damage equal to its power to any other target.\\nWhenever enchanted creature is dealt damage, it deals that much damage to each opponent.",
        )
        .id();
    let mut runner = scenario.build();
    let life: Vec<i32> = runner.state().players.iter().map(|p| p.life).collect();
    runner.cast(aura).target_object(host).resolve();
    for _ in 0..12 {
        let action = match runner.state().waiting_for.clone() {
            WaitingFor::TriggerTargetSelection { .. } => GameAction::ChooseTarget {
                target: Some(engine::types::ability::TargetRef::Player(P1)),
            },
            _ if runner.state().stack.is_empty() => break,
            _ => GameAction::PassPriority,
        };
        runner.act(action).expect("resolve the trigger");
    }
    assert_eq!(runner.state().players[1].life, life[1] - 3);
    assert_eq!(runner.state().players[0].life, life[0] + 3, "the lifelinker dealt it");
}
''')

exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='phase-parser/src/parser/oracle_effect/mod.rs'
T='phase-parser/src/parser/oracle_trigger.rs'
P='engine/src/game/engine_payment_choices.rs'
sub(T,'''fn parse_unless_you_single_alt_cost(after_unless: &str) -> Option<AbilityCost> {
''','''fn parse_unless_you_single_alt_cost(after_unless: &str) -> Option<AbilityCost> {
    // CR 118.12a + CR 701.67a: "you waterbend {2}" (Waterbending Lesson).
    if let Ok((_, cost)) = all_consuming(preceded(
        tag::<_, _, OracleError<'_>>("you waterbend "),
        nom_primitives::parse_mana_cost,
    ))
    .parse(after_unless.trim_end_matches('.').trim())
    {
        return Some(AbilityCost::Waterbend { cost });
    }
''')
sub(M,'''    let (rest, _) = tag::<_, _, OracleError<'_>>(" deal ").parse(rest).ok()?;
    let (amount, tail) = super::oracle_util::parse_count_expr(rest).ok()??;
    parse_deal_damage_to_them_tail(tail)?;
    Some((
''','''    let (rest, _) = tag::<_, _, OracleError<'_>>(" deal ").parse(rest).ok()?;
    // CR 608.2h: "deal damage to them equal to his power" (Combustion Man) reads the
    // dealing source's power.
    let own_power = all_consuming((
        tag::<_, _, OracleError<'_>>("damage to them equal to "),
        alt((tag("its"), tag("his"), tag("her"), tag("their"))),
        tag(" power"),
        opt(tag(".")),
    ))
    .parse(rest)
    .is_ok();
    let amount = if own_power {
        QuantityExpr::Ref {
            qty: QuantityRef::Power {
                scope: ObjectScope::Source,
            },
        }
    } else {
        let (amount, tail) = super::oracle_util::parse_count_expr(rest).ok()??;
        parse_deal_damage_to_them_tail(tail)?;
        amount
    };
    Some((
''')
sub(P,'''            // CR 118.12: Pay the static mana component of the unless cost
            // through the single payment authority''','''            AbilityCost::Waterbend { cost } => {
                match pay_waterbend_unless_cost(
                    state,
                    player,
                    cost,
                    pending_effect.as_ref(),
                    events,
                )? {
                    PaymentOutcome::Paid => {}
                    PaymentOutcome::Failed { .. } => payment_failed = true,
                    PaymentOutcome::Paused { .. } => {
                        return Ok(action_result(events, state.waiting_for.clone()));
                    }
                }
            }
            // CR 118.12: Pay the static mana component of the unless cost
            // through the single payment authority''')
sub(P,'''            | AbilityCost::Behold { .. }
            | AbilityCost::Waterbend { .. }
            | AbilityCost::NinjutsuFamily { .. } => {
                payment_failed = true;''','''            | AbilityCost::Behold { .. }
            | AbilityCost::NinjutsuFamily { .. } => {
                payment_failed = true;''')
sub(P,'''pub(super) fn handle_unless_payment(
''','''/// CR 701.67a + CR 118.12a: pay a waterbend cost while an ability resolves. Mana
/// comes first; each artifact or creature tapped to help pays for {1} that mana
/// can't. Helpers that make no mana, and creatures that can't attack this turn
/// anyway, are tapped before the others.
fn pay_waterbend_unless_cost(
    state: &mut GameState,
    player: PlayerId,
    cost: ManaCost,
    ability: &crate::types::ability::ResolvedAbility,
    events: &mut Vec<GameEvent>,
) -> Result<PaymentOutcome, EngineError> {
    let ManaCost::Cost { shards, generic } = cost else {
        return costs::pay_ability_cost_for_resolution(
            state,
            player,
            &AbilityCost::Mana { cost },
            ability,
            events,
        );
    };
    let mut helpers: Vec<(bool, bool, ObjectId)> = state
        .battlefield
        .iter()
        .filter_map(|id| state.objects.get(id))
        .filter(|obj| {
            super::casting::tap_payment_eligible(
                state,
                obj,
                player,
                crate::types::game_state::ConvokeMode::Waterbend,
            ) && !super::restrictions::object_cant_tap(state, obj.id)
        })
        .map(|obj| {
            (
                obj.abilities.iter().any(mana_abilities::is_mana_ability),
                !super::combat::has_summoning_sickness(obj),
                obj.id,
            )
        })
        .collect();
    helpers.sort();
    let most = helpers.len().min(generic as usize);
    for count in 0..=most {
        let reduced = ManaCost::Cost {
            shards: shards.clone(),
            generic: generic - count as u32,
        };
        let mut probe = state.clone();
        for (_, _, id) in &helpers[..count] {
            super::restrictions::tap_permanent_for_cost(&mut probe, *id, &mut Vec::new())?;
        }
        if !super::casting::can_pay_effect_mana_cost_after_auto_tap(
            &probe,
            player,
            ability.source_id,
            &reduced,
            super::casting::PausedManaPayment::Resumable,
        ) {
            continue;
        }
        for (_, _, id) in &helpers[..count] {
            super::restrictions::tap_permanent_for_cost(state, *id, events)?;
        }
        super::bending::record_bending(
            state,
            events,
            crate::types::events::BendingType::Water,
            ability.source_id,
            player,
        );
        return costs::pay_ability_cost_for_resolution(
            state,
            player,
            &AbilityCost::Mana { cost: reduced },
            ability,
            events,
        );
    }
    // CR 118.3: the full cost can't be paid; the payment authority says so.
    costs::pay_ability_cost_for_resolution(
        state,
        player,
        &AbilityCost::Mana {
            cost: ManaCost::Cost { shards, generic },
        },
        ability,
        events,
    )
}

pub(super) fn handle_unless_payment(
''')

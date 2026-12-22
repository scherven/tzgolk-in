exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='engine/src/game/effects/mod.rs'
sub(M,'''        Effect::RemoveCounter { .. } => {
            (AmountEvents::CountersRemoved, ZeroSemantics::MeasuredResult)
        }
        _ => return None,
''','''        // CR 122.5: moving counters takes them off the source, so "that much" after "move
        // all counters" (Black Panther, Wakandan King) is the number taken off.
        Effect::RemoveCounter { .. }
        | Effect::MoveCounters {
            mode: crate::types::ability::CounterTransferMode::Move,
            ..
        } => (AmountEvents::CountersRemoved, ZeroSemantics::MeasuredResult),
        _ => return None,
''')
C='phase-parser/src/parser/oracle_nom/condition.rs'
s=rd(C)
a='''/// CR 701.23a + CR 701.24a + CR 608.2c: Parse "you search your library this way"'''
assert s.count(a)==1
s=s.replace(a,'''/// CR 122.5 + CR 608.2c: "one or more +1/+1 counters are moved this way" (Black Panther,
/// Wakandan King) and "no counters were removed this way" (Bounty of the Luxa) count what
/// the preceding move or removal took off.
pub fn parse_counters_taken_off_this_way_condition(
    input: &str,
) -> OracleResult<'_, AbilityCondition> {
    let (rest, (threshold, comparator)) = alt((
        value((0, Comparator::EQ), tag("no ")),
        parse_count_threshold,
    ))
    .parse(input)?;
    let (rest, _) = opt(terminated(
        super::primitives::parse_counter_type_typed,
        tag(" "),
    ))
    .parse(rest)?;
    let (rest, _) = (
        alt((tag("counters "), tag("counter "))),
        alt((tag("are "), tag("is "), tag("were "), tag("was "))),
        alt((tag("moved"), tag("removed"))),
        tag(" this way"),
    )
        .parse(rest)?;
    Ok((
        rest,
        AbilityCondition::QuantityCheck {
            lhs: QuantityExpr::Ref {
                qty: QuantityRef::PreviousEffectAmount {
                    channel: crate::types::ability::DamageChannel::Total,
                    aggregate: AggregateFunction::Sum,
                },
            },
            comparator,
            rhs: QuantityExpr::Fixed {
                value: i32::try_from(threshold).unwrap_or(i32::MAX),
            },
        },
    ))
}

'''+a)
wr(C,s)
sub('phase-parser/src/parser/oracle_effect/conditions.rs','''            .or_else(|_| nom_cond::parse_you_draw_this_way_condition(rest))
    {''','''            .or_else(|_| nom_cond::parse_you_draw_this_way_condition(rest))
            .or_else(|_| nom_cond::parse_counters_taken_off_this_way_condition(rest))
    {''')
sub('phase-parser/src/parser/oracle_effect/conditions.rs','''    /// CR 102.2 / CR 102.3 + CR 603.2b + CR 608.2c: a leading
    /// relationship-qualified phase-player condition is preserved with its
''','''    #[test]
    fn if_counters_moved_or_removed_this_way_is_previous_effect_amount() {
        for (text, comparator, value) in [
            (
                "if one or more +1/+1 counters are moved this way, you gain that much life",
                Comparator::GE,
                1,
            ),
            (
                "if no counters were removed this way, you gain that much life",
                Comparator::EQ,
                0,
            ),
        ] {
            let (cond, body) = strip_if_you_do_conditional(text);
            assert_eq!(body, "you gain that much life");
            assert_eq!(
                cond,
                Some(AbilityCondition::QuantityCheck {
                    lhs: QuantityExpr::Ref {
                        qty: QuantityRef::PreviousEffectAmount {
                            channel: crate::types::ability::DamageChannel::Total,
                            aggregate: AggregateFunction::Sum,
                        },
                    },
                    comparator,
                    rhs: QuantityExpr::Fixed { value },
                }),
                "{text}"
            );
        }
    }

    /// CR 102.2 / CR 102.3 + CR 603.2b + CR 608.2c: a leading
    /// relationship-qualified phase-player condition is preserved with its
''')

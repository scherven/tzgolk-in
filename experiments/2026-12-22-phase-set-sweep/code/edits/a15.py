exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
sub('phase-parser/src/parser/oracle_nom/condition.rs','''fn parse_creatures_with_total_power_or_greater(input: &str) -> OracleResult<'_, StaticCondition> {''','''pub(crate) fn parse_creatures_with_total_power_or_greater(
    input: &str,
) -> OracleResult<'_, StaticCondition> {''')
T='phase-parser/src/parser/oracle_trigger.rs'
sub(T,'''    if let Some(result) = try_parse_you_attack_with_commander(lower) {
        return Some(result);
    }
''','''    if let Some(result) = try_parse_you_attack_with_commander(lower) {
        return Some(result);
    }

    if let Some(result) = try_parse_you_attack_with_total_power(lower) {
        return Some(result);
    }
''')
sub(T,'''/// Parse "whenever N or more <subject> attack [a player]" patterns.
''','''/// CR 508.3d + CR 508.1: "whenever you attack with creatures with total power N or
/// greater" (Desert Were-Worm, Ugin's Mastery) — the declaration-time total power of
/// the attackers this trigger's batch declared.
fn try_parse_you_attack_with_total_power(lower: &str) -> Option<(TriggerMode, TriggerDefinition)> {
    let (_, condition) = all_consuming(preceded(
        (
            alt((tag::<_, _, OracleError<'_>>("whenever "), tag("when "))),
            tag("you attack with "),
        ),
        crate::parser::oracle_nom::condition::parse_creatures_with_total_power_or_greater,
    ))
    .parse(lower.trim())
    .ok()?;

    let mut def = make_base();
    def.mode = TriggerMode::YouAttack;
    def.valid_target = Some(TargetFilter::Typed(
        TypedFilter::default().controller(ControllerRef::You),
    ));
    def.condition = Some(static_condition_to_trigger_condition(&condition)?);
    def.batched = true;
    Some((TriggerMode::YouAttack, def))
}

/// Parse "whenever N or more <subject> attack [a player]" patterns.
''')

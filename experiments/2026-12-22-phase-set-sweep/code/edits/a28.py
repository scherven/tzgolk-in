exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
C='phase-parser/src/parser/oracle_nom/condition.rs'
sub(C,'''fn parse_condition_connective(input: &str) -> OracleResult<'_, StaticCondition> {
    let (rest, lhs)''','''fn parse_condition_connective(input: &str) -> OracleResult<'_, StaticCondition> {
    if let Ok(parsed) = parse_control_or_entry_condition(input) {
        return Ok(parsed);
    }
    let (rest, lhs)''')
sub(C,'''/// CR 608.2c: which logical combinator a connector word selects.
#[derive(Clone, Copy)]
enum ConditionConnective {''','''/// CR 608.2c: "you control a land creature or a land entered the battlefield under
/// your control this turn" (Earth Rumble Wrestlers). The generic connective would
/// read "a land creature or a land" as one controlled-object union and strand the
/// second condition's predicate, so the entry condition proves where the "or" is.
fn parse_control_or_entry_condition(input: &str) -> OracleResult<'_, StaticCondition> {
    let (rest, control) = preceded(peek(tag("you control ")), take_until(" or ")).parse(input)?;
    let (rest, entered) = preceded(tag(" or "), parse_entered_this_turn).parse(rest)?;
    let (_, control) = all_consuming(parse_single_inner_condition).parse(control)?;
    Ok((rest, ConditionConnective::Or.build(vec![control, entered])))
}

/// CR 608.2c: which logical combinator a connector word selects.
#[derive(Clone, Copy)]
enum ConditionConnective {''')
sub(C,'''    fn control_count_quality_conjoins_with_the_entered_this_turn_tally() {''','''    fn control_or_entry_condition_splits_at_its_own_or() {
        let (rest, condition) = parse_inner_condition(
            "you control a land creature or a land entered the battlefield under your control this turn",
        )
        .unwrap();
        assert_eq!(rest, "");
        let StaticCondition::Or { conditions } = condition else {
            panic!("a disjunction: {condition:?}");
        };
        assert_eq!(conditions.len(), 2);
        assert_eq!(
            Ok(("", conditions[0].clone())),
            parse_inner_condition("you control a land creature")
        );
        assert_eq!(
            Ok(("", conditions[1].clone())),
            parse_inner_condition("a land entered the battlefield under your control this turn")
        );
        // A plain union of controlled types is one condition.
        assert!(!matches!(
            parse_inner_condition("you control a land creature or a land").unwrap().1,
            StaticCondition::Or { conditions } if conditions.len() == 2
                && conditions[1] == entered_land()
        ));
    }

    fn entered_land() -> StaticCondition {
        parse_inner_condition("a land entered the battlefield under your control this turn")
            .unwrap()
            .1
    }

    #[test]
    fn control_count_quality_conjoins_with_the_entered_this_turn_tally() {''')

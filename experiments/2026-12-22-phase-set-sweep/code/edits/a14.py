exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
R='phase-parser/src/parser/oracle_static/restriction.rs'
sub(R,'''/// CR 702.26a + CR 101.2: "<subject> can't phase in[.]" as a whole line.
fn parse_cant_phase_in_line(input: &str) -> OracleResult<'_, &str> {
    all_consuming(terminated(
        take_until(" can't phase in"),
        (tag(" can't phase in"), opt(char('.'))),
    ))
    .parse(input)
}
''','''/// CR 702.26a + CR 101.2: "<subject> can't phase in[.]" as a whole one-sentence line.
fn parse_cant_phase_in_line(input: &str) -> OracleResult<'_, &str> {
    let (rest, sentence) =
        all_consuming(terminated(take_till(|c| c == '.'), opt(char('.')))).parse(input)?;
    let (_, subject) = all_consuming(terminated(
        take_until(" can't phase in"),
        tag(" can't phase in"),
    ))
    .parse(sentence)?;
    Ok((rest, subject))
}
''')
sub('phase-parser/src/parser/oracle_tests.rs','''/// CR 700.16: worthy means legendary''','''/// CR 702.26a: "Permanents can't phase in." is a static, printed (Disciple of Caelus
/// Nin) and on a token (The City on the Edge of Forever).
#[test]
fn permanents_cant_phase_in_is_a_static() {
    use crate::types::statics::StaticMode;
    let printed = parse("Permanents can't phase in.", "Test", &[], &["Creature"], &[]);
    assert_eq!(printed.statics.len(), 1, "{printed:?}");
    assert_eq!(printed.statics[0].mode, StaticMode::CantPhaseIn);
    assert_eq!(
        printed.statics[0].affected,
        Some(TargetFilter::Typed(TypedFilter::permanent()))
    );

    let token = crate::parser::oracle_effect::parse_effect_chain(
        "Create a 0/1 white Human creature token with \\"Permanents can't phase in.\\"",
        AbilityKind::Spell,
    );
    let text = format!("{token:?}");
    assert!(text.contains("CantPhaseIn"), "{text}");
    assert!(!text.contains("GrantAbility"), "{text}");
}

/// CR 700.16: worthy means legendary''')

exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='phase-parser/src/parser/oracle_effect/mod.rs'
T='engine/tests/integration/avatar_draft_cards.rs'
sub(M,'''        .map(|(r, _)| r)?;

    // Extract optional spell type filter before "spell you cast this turn"
''','''        .map(|(r, _)| r)?;

    // CR 701.18b + CR 702.8a: "the next creature card you play this turn can be
    // played as though it had flash" (Scout's Warning): playing a creature card
    // means casting it.
    if let Ok((_, type_text)) = all_consuming(terminated(
        take_until::<_, _, OracleError<'_>>(" card you play this turn"),
        (
            tag(" card you play this turn can be played as though it had flash"),
            opt(tag(".")),
        ),
    ))
    .parse(rest)
    {
        let (filter, type_remainder) = parse_type_phrase_folding(type_text);
        if type_remainder.trim().is_empty() && !matches!(filter, TargetFilter::Any) {
            return Some(parsed_clause(Effect::GrantNextSpellAbility {
                modifier: NextSpellModifier::CastAsThoughFlash,
                player: PlayerScope::Controller,
                spell_filter: Some(filter),
            }));
        }
    }

    // Extract optional spell type filter before "spell you cast this turn"
''')
wr(T,rd(T)+'''
/// CR 702.8a: Scout's Warning grants flash to the next creature card played.
#[test]
fn scouts_warning_gives_the_next_creature_card_flash() {
    let parsed = engine::parser::oracle::parse_oracle_text(
        "The next creature card you play this turn can be played as though it had flash.\\nDraw a card.",
        "Scout's Warning",
        &[],
        &["Instant".to_string()],
        &[],
    );
    assert!(
        matches!(
            &*parsed.abilities[0].effect,
            Effect::GrantNextSpellAbility {
                modifier: engine::types::ability::NextSpellModifier::CastAsThoughFlash,
                spell_filter: Some(TargetFilter::Typed(_)),
                ..
            }
        ),
        "{:?}",
        parsed.abilities[0].effect
    );
}
''')

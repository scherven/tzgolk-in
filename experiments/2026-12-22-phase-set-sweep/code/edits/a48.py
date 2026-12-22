exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
X='phase-ast/src/types/text_grammar.rs'
T='engine/tests/integration/edge_of_eternities_draft_cards.rs'
sub(X,'''    // CR 702.168: Disguise is a parameterized keyword (`Disguise(ManaCost)`), so
''','''    // CR 702.185: "card with warp" (Blade of the Swarm) names the keyword class,
    // whatever its cost.
    if let Ok((rest, kind)) =
        value(KeywordKind::Warp, tag::<_, _, OracleError<'_>>("warp")).parse(text)
    {
        if rest.is_empty() {
            return Some(KeywordMatch::Kind(kind));
        }
    }

    // CR 702.168: Disguise is a parameterized keyword (`Disguise(ManaCost)`), so
''')
wr(T,rd(T)+'''
/// CR 702.185: Blade of the Swarm's second mode takes only exiled cards with warp.
#[test]
fn blade_of_the_swarm_targets_only_exiled_cards_with_warp() {
    use engine::types::ability::{Effect, FilterProp, TargetFilter};
    let parsed = engine::parser::oracle::parse_oracle_text(
        "Put target exiled card with warp on the bottom of its owner's library.",
        "Blade of the Swarm",
        &[],
        &["Sorcery".to_string()],
        &[],
    );
    let Effect::PutAtLibraryPosition { target, .. } = &*parsed.abilities[0].effect else {
        panic!("the card goes to the library: {:?}", parsed.abilities);
    };
    let TargetFilter::Typed(filter) = target else {
        panic!("a typed target: {target:?}");
    };
    assert!(filter.properties.contains(&FilterProp::HasKeywordKind {
        value: engine::types::keywords::KeywordKind::Warp,
    }));
}
''')

import os
os.chdir('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/cards-a/crates')
exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
S='phase-parser/src/parser/oracle_effect/sequence.rs'
sub(S,'''        Effect::Transform {
            target: TargetFilter::ParentTarget,
            ..
        }
        | Effect::GainLife { .. } => true,
''','''        Effect::Transform { .. } | Effect::GainLife { .. } => true,
''')
s=rd(S); i=s.index('pub(super) fn clause_is_dig_lookback_transparent'); j=s.index('        | Effect::Transform { .. }\n',i)
wr(S,s[:j]+s[j+len('        | Effect::Transform { .. }\n'):])
sub('phase-parser/src/parser/oracle_tests.rs','''/// CR 702.26a: "Permanents can't phase in." is a static''','''/// CR 608.2c: "Put the rest on the bottom" still names the looked-at cards after a
/// sentence about the kept one (Nick Fury, Agent of S.H.I.E.L.D.; Ellywick Tumblestrum).
#[test]
fn the_rest_reaches_the_look_across_a_sentence_about_the_kept_card() {
    for text in [
        "Look at the top seven cards of your library. You may put a Hero, Equipment, or Vehicle card from among them onto the battlefield. If it's a double-faced card, you may transform it. Put the rest on the bottom of your library in a random order.",
        "Look at the top six cards of your library. You may reveal a creature card from among them and put it into your hand. If it's legendary, you gain 3 life. Put the rest on the bottom of your library in a random order.",
    ] {
        let def = parse_effect_chain(text, AbilityKind::Spell);
        let Effect::Dig {
            rest_destination,
            rest_order,
            ..
        } = &*def.effect
        else {
            panic!("expected a look, got {:?}", def.effect);
        };
        assert_eq!(*rest_destination, Some(Zone::Library), "{text}");
        assert_eq!(
            *rest_order,
            crate::types::ability::DigRestOrder::Random,
            "{text}"
        );
        assert!(!format!("{def:?}").contains("PutAtLibraryPosition"), "{def:?}");
    }
}

/// CR 702.26a: "Permanents can't phase in." is a static''')

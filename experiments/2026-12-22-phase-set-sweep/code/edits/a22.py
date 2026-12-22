exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
A='phase-parser/src/parser/oracle_effect/animation.rs'
sub(A,'''        .trim_end_matches('.')
        .trim_end_matches(" in addition to its other types");
    // CR 205.1b + CR 305.7''','''        .trim_end_matches('.')
        .trim_end_matches(" in addition to its other types")
        // The conjunction before a quoted ability ("with flying and "…"" — Iron Man Armor).
        .trim_end_matches(" and")
        .trim_end_matches(',');
    // CR 205.1b + CR 305.7''')
s=rd(A)
a='''mod test_den_bugbear {'''
i=s.index('    #[test]',s.index(a))
# insert before the doc comment block preceding first test
j=s.rfind('\n\n',0,i)+2
s=s[:j]+'''    /// CR 613.1f: the keywords before a quoted ability are granted with it.
    #[test]
    fn keywords_before_a_quoted_ability_are_kept() {
        for (text, keywords) in [
            (
                "a 0/0 Construct Hero artifact creature with flying and \\"This creature gets +1/+1 for each artifact you control\\"",
                vec![crate::types::keywords::Keyword::Flying],
            ),
            (
                "a 3/3 creature with flying, menace, and \\"{T}: Draw a card.\\"",
                vec![
                    crate::types::keywords::Keyword::Flying,
                    crate::types::keywords::Keyword::Menace,
                ],
            ),
        ] {
            let spec = parse_animation_spec(text, &mut ParseContext::default()).unwrap();
            let granted: Vec<_> = animation_modifications(&spec)
                .into_iter()
                .filter_map(|modification| match modification {
                    ContinuousModification::AddKeyword { keyword } => Some(keyword),
                    _ => None,
                })
                .collect();
            assert_eq!(granted, keywords, "{text}");
        }
    }

'''+s[j:]
wr(A,s)

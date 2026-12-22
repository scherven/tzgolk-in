exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
sub('phase-parser/src/parser/oracle_effect/sequence.rs','''            .parse(lower.trim())
            .is_ok() =>
        {
            Some(ContinuationAst::SearchResultClauseHandled)
        }
        Effect::SearchOutsideGame {''','''            .parse(lower.trim())
            .is_ok_and(|(_, referent)| matches!(
                referent,
                SearchResultReferent::It | SearchResultReferent::ThatCard
            )) =>
        {
            Some(ContinuationAst::SearchResultClauseHandled)
        }
        Effect::SearchOutsideGame {''')
T='phase-parser/src/parser/oracle_effect/tests.rs'
s=rd(T)
a=s.index('''
/// CR 608.2c: "Reveal those cards, put them into your hand" after a search whose'''); b=s.index('''    assert_eq!(moves, 1, "{def:?}");
'''); s=s[:a].rstrip('\n')
s2=rd(T)[b+len('''    assert_eq!(moves, 1, "{def:?}");
'''):]
assert s.endswith('}'); assert s2.startswith('}')
wr(T,s+s2[1:])

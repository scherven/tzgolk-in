exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
sub('phase-parser/src/parser/oracle_effect/sequence.rs''','''        ) || all_consuming(parse_put_into_your_hand_prefix)
            .parse(lower.trim())
            .is_ok_and(|(_, referent)| matches!(
                referent,
                SearchResultReferent::It | SearchResultReferent::ThatCard
            )) =>
''','''        ) || all_consuming(parse_put_into_your_hand_prefix)
            .parse(lower.trim())
            .is_ok() =>
''')
C='phase-parser/src/parser/oracle_effect/conditions.rs'
sub(C,'''            .or_else(|| parse_and_conjunction_condition(cond_text, ctx, scope))
        {
            let body = bind_condition''','''            .or_else(|| parse_and_conjunction_condition(cond_text, ctx, scope))
            // CR 608.2c: "If you search your library this way, put ~ on the bottom
            // of its owner's library, then shuffle." (Unlucky Cabbage Merchant) — the
            // gate covers every instruction of the body, so a body of several is
            // split under it. A lone "shuffle" stays with `parse_clause_ast`.
            .or_else(|| {
                (super::sequence::split_clause_sequence(&body).len() > 1)
                    .then(|| parse_search_library_this_way_condition_text(cond_text))
                    .flatten()
                    .map(general)
            })
        {
            let body = bind_condition''')
T='phase-parser/src/parser/oracle_effect/tests.rs'
sub(T,'''lowers the guard onto the
/// head clause it guards, the `PutAtLibraryPosition`, not onto a `Shuffle`. Parse-only: the card stays
/// unsupported (its "then shuffle" is not parsed), so no support is claimed here.
''','''lowers the guard onto
/// both instructions it guards, the `PutAtLibraryPosition` and the `Shuffle`.
''')
sub(T,'''    .expect("the put-on-bottom clause is parsed");
    assert_eq!(
        put_on_bottom.condition,
        Some(controller_searched_library_gate())
    );
''','''    .expect("the put-on-bottom clause is parsed");
    assert_eq!(
        put_on_bottom.condition,
        Some(controller_searched_library_gate())
    );
    let shuffle = find_effect_node(Some(sacrifice_trigger), |effect| {
        matches!(effect, Effect::Shuffle { .. })
    })
    .expect("the shuffle clause is parsed");
    assert_eq!(shuffle.condition, Some(controller_searched_library_gate()));
}

/// CR 608.2c: "Reveal those cards, put them into your hand" after a search whose
/// found cards already go to the hand restates that move (Aang's Journey), in the
/// plural as in the singular.
#[test]
fn plural_search_hand_restatement_adds_no_second_move() {
    let def = parse_effect_chain(
        "Search your library for a basic land card. If this spell was kicked, instead search your library for a basic land card and a Shrine card. Reveal those cards, put them into your hand, then shuffle.",
        AbilityKind::Spell,
    );
    let mut node = Some(&def);
    let mut moves = 0;
    while let Some(current) = node {
        moves += usize::from(matches!(&*current.effect, Effect::ChangeZone { .. }));
        node = current.sub_ability.as_deref();
    }
    assert_eq!(moves, 1, "{def:?}");
''')
P='engine/tests/integration/library_search_this_way_peers.rs'
s=rd(P)
a=s.index('//! Unlucky Cabbage Merchant is NOT claimed'); b=s.index('//! Guidelight Pathmaker is cast from hand')
s=s[:a]+'''//! The merchant's text is Unlucky Cabbage Merchant's. The final library order is
//! not asserted: CR 608.2c / CR 701.24a put the bottom placement before the
//! shuffle. The no-search rows assert zero `ShuffledLibrary`.
//!
'''+s[b:]
def r(o,n):
    global s
    assert s.count(o)==1,(s.count(o),o); s=s.replace(o,n)
r('''/// SYNTHETIC: Unlucky Cabbage Merchant's printed text minus the trailing
/// "then shuffle" the parser cannot yet express. The real card is not claimed.
''','''/// Unlucky Cabbage Merchant's printed text, on a fictional name.
''')
r('''put this creature on the bottom of its owner's library."####;''','''put this creature on the bottom of its owner's library, then shuffle."####;''')
r('''    // Unlucky Cabbage Merchant's printed ability minus the unparsed trailing
    // "then shuffle"; the printed''','''    // Unlucky Cabbage Merchant's printed ability; the printed''')
r('''    // move; final order is not asserted (the synthetic text omits the printed
    // "then shuffle" tail the parser cannot express, and CR 608.2c / CR 701.24a
    // put the bottom placement before it).
''','''    // move; final order is not asserted (CR 608.2c / CR 701.24a put the bottom
    // placement before the shuffle).
''')
r('''    // The synthetic text ends at the bottom placement, so this row cannot
    // assert a ShuffledLibrary; the real card's printed shuffle is unparsed.
''','''    assert_eq!(o.shuffles, 1, "CR 701.24a: one shuffle follows: {o:?}");
''')
wr(P,s)
Q='engine/tests/integration/confirmed_misparse_coverage.rs'
s=rd(Q)
r('''/// Hope each cite two clauses, Aang's Journey one. Reach guards: Plains and
/// Lightning Bolt (supported) are counted but not listed, so the three
''','''/// Hope each cite two clauses. Reach guards: Plains and
/// Lightning Bolt (supported) are counted but not listed, so the two
''')
r('''        "aang's journey",
    ]);''','''    ]);''')
r('''            "Aang's Journey",
        ],''','''        ],''')
r('''(5, 2));
    assert_eq!(coverage.unsupported_cards.len(), 3);
    for supported in ["Plains", "Lightning Bolt"] {''','''(4, 2));
    assert_eq!(coverage.unsupported_cards.len(), 2);
    for supported in ["Plains", "Lightning Bolt"] {''')
r('''    assert_census_gap(
        &db,
        unsupported_named(&coverage, "Aang's Journey"),
        "aang's journey",
        MisparseClass::ExtraEffect,
        &["Search your library for a basic land card. If this spell was kicked, instead search your library for a basic land card and a Shrine card."],
    );
''','')
wr(Q,s)

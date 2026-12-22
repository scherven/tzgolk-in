exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
P='phase-parser/src/parser/oracle.rs'
sub(P,'''    let (filter, rest) = super::oracle_target::parse_type_phrase_folding(descriptor);
    if !rest.trim().is_empty() {
        return None;
    }

    equip_target_filter_with_controller(filter)
''','''    // CR 700.16: a creature is worthy if it's legendary, isn't a Villain, and is red
    // and/or white (Mjölnir, Hammer of Thor).
    if all_consuming(tag::<_, _, OracleError<'_>>("worthy"))
        .parse(descriptor)
        .is_ok()
    {
        return Some(TargetFilter::Typed(
            TypedFilter::creature()
                .with_type(TypeFilter::Non(Box::new(TypeFilter::Subtype(
                    "Villain".to_string(),
                ))))
                .controller(crate::types::ability::ControllerRef::You)
                .properties(vec![
                    FilterProp::HasSupertype {
                        value: crate::types::card_type::Supertype::Legendary,
                    },
                    FilterProp::AnyOf {
                        props: vec![
                            FilterProp::HasColor {
                                color: crate::types::mana::ManaColor::Red,
                            },
                            FilterProp::HasColor {
                                color: crate::types::mana::ManaColor::White,
                            },
                        ],
                    },
                ]),
        ));
    }

    let (filter, rest) = super::oracle_target::parse_type_phrase_folding(descriptor);
    if !rest.trim().is_empty() {
        return None;
    }

    equip_target_filter_with_controller(filter)
''')
O='phase-parser/src/parser/oracle_tests.rs'
sub(O,'''#[test]
fn restricted_equip_costs_cover_observed_target_classes() {''','''/// CR 700.16: worthy means legendary, not a Villain, and red and/or white.
#[test]
fn equip_worthy_names_the_worthy_creatures() {
    let equip = super::try_parse_equip_lowered("Equip worthy {1}").expect("equip worthy");
    let Effect::Attach { target, .. } = *equip.effect else {
        panic!("expected Attach, got {:?}", equip.effect);
    };
    let TargetFilter::Typed(tf) = target else {
        panic!("expected typed target, got {:?}", target);
    };
    assert_eq!(tf.controller, Some(ControllerRef::You));
    assert!(tf.type_filters.contains(&TypeFilter::Creature));
    assert!(tf
        .type_filters
        .contains(&TypeFilter::Non(Box::new(TypeFilter::Subtype(
            "Villain".to_string()
        )))));
    assert!(tf.properties.contains(&FilterProp::HasSupertype {
        value: crate::types::card_type::Supertype::Legendary,
    }));
    assert!(tf
        .properties
        .iter()
        .any(|prop| matches!(prop, FilterProp::AnyOf { props } if props.len() == 2)));
}

#[test]
fn restricted_equip_costs_cover_observed_target_classes() {''')

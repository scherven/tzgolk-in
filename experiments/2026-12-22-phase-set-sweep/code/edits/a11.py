exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='phase-parser/src/parser/oracle_effect/mana.rs'
sub(M,'''    // "spend this mana only to activate abilities" -- activation-only
''','''    // CR 106.6: "only to activate abilities of creature sources" -- both gates hold: the
    // payment is an activation, and its source has the quality. The quality gate alone
    // would also pay for a creature spell.
    if let Ok((_, Some(ActivationQualifier::OfType(spell_type)))) =
        all_consuming(parse_activation_tail_after_or).parse(base_lower.as_str())
    {
        return Some((
            vec![
                ManaSpendRestriction::ActivateOnly,
                ManaSpendRestriction::SpellTypeOrAbilityActivation {
                    spell_type,
                    ability: AbilityActivationScope::OfSpellType,
                },
            ],
            vec![],
        ));
    }

    // "spend this mana only to activate abilities" -- activation-only
''')
O='phase-parser/src/parser/oracle_tests.rs'
sub(O,'''#[test]
fn mana_spend_restriction_noncreature_spells() {''','''/// CR 106.6: Shang-Chi's and Soldevi Machinist's mana pays for abilities of those
/// sources only, neither for other abilities nor for spells of that type.
#[test]
fn mana_spend_restriction_abilities_of_a_kind_of_source() {
    use crate::parser::oracle_effect::mana::parse_mana_spend_restriction;
    use crate::types::ability::ManaSpendRestriction;
    use crate::types::mana::AbilityActivationScope;
    for (text, quality) in [
        ("creature sources", "Creature"),
        ("land sources", "Land"),
        ("artifacts", "Artifact"),
    ] {
        let (restrictions, grants) = parse_mana_spend_restriction(&format!(
            "spend this mana only to activate abilities of {text}."
        ))
        .expect("a restriction");
        assert!(grants.is_empty());
        assert_eq!(
            restrictions,
            vec![
                ManaSpendRestriction::ActivateOnly,
                ManaSpendRestriction::SpellTypeOrAbilityActivation {
                    spell_type: quality.to_string(),
                    ability: AbilityActivationScope::OfSpellType,
                },
            ],
            "{text}"
        );
    }
}

#[test]
fn mana_spend_restriction_noncreature_spells() {''')

R = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/"
def sub(path, old, new, n=1):
    s = open(R + path).read()
    assert s.count(old) == n, (path, s.count(old), old[:90])
    open(R + path, "w").write(s.replace(old, new))
c = "game/casting.rs"
sub(c, '''/// The indices in [`activated_ability_definitions`] of the activated abilities
/// of `source_id` that aren't mana abilities (CR 605.1a), without copying the
/// printed definitions.
pub(crate) fn nonmana_activation_indices(state: &GameState, source_id: ObjectId) -> Vec<usize> {
    let Some(obj) = state.objects.get(&source_id) else {
        return Vec::new();
    };
    let listed = |ability: &AbilityDefinition| {
        ability.kind == crate::types::ability::AbilityKind::Activated
            && !super::mana_abilities::is_mana_ability(ability)
    };
    let printed_len = obj.abilities.len();
    let mut indices: Vec<usize> = obj
        .abilities
        .iter()
        .enumerate()
        .filter(|(_, ability)| !printed_activation_is_hidden(obj, ability) && listed(ability))
        .map(|(index, _)| index)
        .collect();
    indices.extend(
        runtime_granted_abilities(state, source_id)
            .enumerate()
            .filter(|(_, ability)| listed(ability))
            .map(|(offset, _)| printed_len + offset),
    );
    indices
}
''', '''/// The indices in [`activated_ability_definitions`] of the definitions `keep`
/// accepts, without copying the printed ones.
pub(crate) fn activated_ability_indices_where(
    state: &GameState,
    source_id: ObjectId,
    keep: impl Fn(&AbilityDefinition) -> bool,
) -> Vec<usize> {
    let Some(obj) = state.objects.get(&source_id) else {
        return Vec::new();
    };
    let printed_len = obj.abilities.len();
    let mut indices: Vec<usize> = obj
        .abilities
        .iter()
        .enumerate()
        .filter(|(_, ability)| !printed_activation_is_hidden(obj, ability) && keep(ability))
        .map(|(index, _)| index)
        .collect();
    indices.extend(
        runtime_granted_abilities(state, source_id)
            .enumerate()
            .filter(|(_, ability)| keep(ability))
            .map(|(offset, _)| printed_len + offset),
    );
    indices
}

/// The indices of `source_id`'s activated abilities that aren't mana abilities
/// (CR 605.1a).
pub(crate) fn nonmana_activation_indices(state: &GameState, source_id: ObjectId) -> Vec<usize> {
    activated_ability_indices_where(state, source_id, |ability| {
        ability.kind == crate::types::ability::AbilityKind::Activated
            && !super::mana_abilities::is_mana_ability(ability)
    })
}
''')
m = "ai_support/mod.rs"
sub(m, '''    casting::activated_ability_definitions(state, source)
        .into_iter()
        .filter_map(move |(index, def)| {
            (def.kind == AbilityKind::Activated
                && required_activation_zone.is_none_or(|zone| def.activation_zone == Some(zone))
                && !mana_abilities::is_mana_ability(&def)
                && casting::activation_source_and_activator_are_structurally_eligible(
                    state, player, source, &def,
                ))
            .then_some(index)
        })
}
''', '''    casting::activated_ability_indices_where(state, source, |def| {
        def.kind == AbilityKind::Activated
            && required_activation_zone.is_none_or(|zone| def.activation_zone == Some(zone))
            && !mana_abilities::is_mana_ability(def)
            && casting::activation_source_and_activator_are_structurally_eligible(
                state, player, source, def,
            )
    })
    .into_iter()
}
''')
print("ok")

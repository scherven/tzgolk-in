"""Batch 3, part 4: list a permanent's activations without copying its ability definitions."""
R = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/"

def sub(path, old, new, n=1):
    s = open(R + path).read()
    assert s.count(old) == n, (path, s.count(old), old[:90])
    open(R + path, "w").write(s.replace(old, new))

c = "game/casting.rs"
sub(c, '''    let mut abilities: Vec<(usize, AbilityDefinition)> = obj
        .abilities
        .iter()
        .enumerate()
        .filter(|(_, ability)| !printed_activation_is_hidden(obj, ability))
        .map(|(index, ability)| (index, ability.clone()))
        .collect();
    abilities.extend(
        runtime_granted_cycling_abilities(state, source_id)
            .into_iter()
            .chain(runtime_granted_graveyard_activated_abilities(
                state, source_id,
            ))
            // CR 702.170f: plot-from-library (Fblthp) chained LAST — must use
            // the identical append order in `activation_ability_definition` so
            // the `ability_index` stays consistent between enumeration and
            // activation. Empty for every object except the authorized top card.
            .chain(runtime_granted_top_of_library_plot_abilities(
                state, source_id,
            ))
            // CR 702.6: statically granted equip (Bram, Bludgeon Brawl) chained
            // LAST — the identical append order is REQUIRED in
            // `activation_ability_definition` so `ability_index` stays consistent.
            .chain(runtime_granted_equip_abilities(state, source_id))
            .enumerate()
            .map(|(offset, ability)| (printed_len + offset, ability)),
    );
    abilities
}
''', '''    let mut abilities: Vec<(usize, AbilityDefinition)> = obj
        .abilities
        .iter()
        .enumerate()
        .filter(|(_, ability)| !printed_activation_is_hidden(obj, ability))
        .map(|(index, ability)| (index, ability.clone()))
        .collect();
    abilities.extend(
        runtime_granted_abilities(state, source_id)
            .enumerate()
            .map(|(offset, ability)| (printed_len + offset, ability)),
    );
    abilities
}

/// The abilities other objects' effects grant `source_id` to activate, in the
/// order their indices follow the printed ones.
fn runtime_granted_abilities(
    state: &GameState,
    source_id: ObjectId,
) -> impl Iterator<Item = AbilityDefinition> {
    runtime_granted_cycling_abilities(state, source_id)
        .into_iter()
        .chain(runtime_granted_graveyard_activated_abilities(
            state, source_id,
        ))
        // CR 702.170f: plot-from-library (Fblthp) chained LAST — must use
        // the identical append order in `activation_ability_definition` so
        // the `ability_index` stays consistent between enumeration and
        // activation. Empty for every object except the authorized top card.
        .chain(runtime_granted_top_of_library_plot_abilities(
            state, source_id,
        ))
        // CR 702.6: statically granted equip (Bram, Bludgeon Brawl) chained
        // LAST — the identical append order is REQUIRED in
        // `activation_ability_definition` so `ability_index` stays consistent.
        .chain(runtime_granted_equip_abilities(state, source_id))
}

/// The indices in [`activated_ability_definitions`] of the activated abilities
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
''')
k = "ai_support/candidates.rs"
sub(k, '''                    for (i, ability_def) in casting::activated_ability_definitions(state, obj_id) {
                        if ability_def.kind != crate::types::ability::AbilityKind::Activated
                            || crate::game::mana_abilities::is_mana_ability(&ability_def)
                        {
                            continue;
                        }
''', '''                    for i in casting::nonmana_activation_indices(state, obj_id) {
''')
sub(k, '''                        for (i, ability_def) in
                            casting::activated_ability_definitions(state, obj_id)
                        {
                            if ability_def.kind != crate::types::ability::AbilityKind::Activated
                                || crate::game::mana_abilities::is_mana_ability(&ability_def)
                            {
                                continue;
                            }
''', '''                        for i in casting::nonmana_activation_indices(state, obj_id) {
''')
print("ok")

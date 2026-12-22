"""Batch 3, part 2: off-zone keyword questions that end at the printed keywords copy nothing."""
R = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/"

def sub(path, old, new, n=1):
    s = open(R + path).read()
    assert s.count(old) == n, (path, s.count(old), old[:90])
    open(R + path, "w").write(s.replace(old, new))

p = "game/off_zone_characteristics.rs"
s = open(R + p).read()
a = s.index("pub fn effective_off_zone_keywords(state: &GameState, object_id: ObjectId) -> Vec<Keyword> {")
b = s.index("/// The single instance of `kind` that a single-cost reader (foretell, miracle,")
c = s.index("/// The continuous effects that apply to `object_id`'s keywords while it is\n/// outside the battlefield:")
old_mid = s[b:c]
new_top = '''/// What a keyword query about one object finds. The two borrowed answers are the usual ones: a card
/// outside the battlefield seldom has a keyword granted or taken away, and then nothing is copied.
enum OffZoneKeywordAnswer<'a> {
    /// A battlefield object's own keywords, as its layers wrote them. Also the answer, with no
    /// keywords, for an object that does not exist.
    Live(&'a [Keyword]),
    /// No effect applies: the base (printed) keywords stand as they are.
    Base(&'a [Keyword]),
    /// At least one effect applies: the keywords it leaves, each with its exact producer.
    Changed(Vec<OffZoneKeywordContribution>),
}

fn off_zone_keyword_answer(state: &GameState, object_id: ObjectId) -> OffZoneKeywordAnswer<'_> {
    let Some(obj) = state.objects.get(&object_id) else {
        return OffZoneKeywordAnswer::Live(&[]);
    };
    if obj.zone == Zone::Battlefield {
        return OffZoneKeywordAnswer::Live(&obj.keywords);
    }

    // CR 613.1f: re-entrant computation for the same object returns base
    // (printed) keywords only, breaking the self-referential grant cycle. The
    // RAII guard cleans up the thread-local set on every exit path (including
    // panics/early returns), so the set can never be left poisoned.
    let _guard = OffZoneRecursionGuard::enter(object_id);
    if _guard.is_reentrant() {
        return OffZoneKeywordAnswer::Base(&obj.base_keywords);
    }

    let effects = collect_applicable_off_zone_keyword_effects(state, object_id);
    if effects.is_empty() {
        return OffZoneKeywordAnswer::Base(&obj.base_keywords);
    }
    let mut keywords = obj
        .base_keywords
        .iter()
        .cloned()
        .map(OffZoneKeywordContribution::printed)
        .collect();
    let ordered = order_active_continuous_effects(Layer::Ability, &effects, state);

    for effect in ordered {
        apply_keyword_modification(state, object_id, &mut keywords, &effect);
    }

    OffZoneKeywordAnswer::Changed(keywords)
}

pub fn effective_off_zone_keywords(state: &GameState, object_id: ObjectId) -> Vec<Keyword> {
    match off_zone_keyword_answer(state, object_id) {
        OffZoneKeywordAnswer::Live(keywords) | OffZoneKeywordAnswer::Base(keywords) => {
            keywords.to_vec()
        }
        OffZoneKeywordAnswer::Changed(contributions) => contributions
            .into_iter()
            .map(|entry| entry.keyword)
            .collect(),
    }
}

/// [`effective_off_zone_keywords`], or `None` when they are the object's base keywords unchanged,
/// so that no keyword can have been granted to it.
pub(crate) fn off_zone_keywords_unless_base(
    state: &GameState,
    object_id: ObjectId,
) -> Option<Vec<Keyword>> {
    match off_zone_keyword_answer(state, object_id) {
        OffZoneKeywordAnswer::Base(_) => None,
        OffZoneKeywordAnswer::Live(keywords) => Some(keywords.to_vec()),
        OffZoneKeywordAnswer::Changed(contributions) => Some(
            contributions
                .into_iter()
                .map(|entry| entry.keyword)
                .collect(),
        ),
    }
}

/// The object's off-zone keywords together with the exact Layer-6 producer
/// that supplied each nonprinted one, or nothing when no effect grants or
/// removes a keyword of it. Trigger collection reconciles these contributions
/// into recipient-local `TriggerEntry`s before matching, rather than
/// recreating payload-only keyword companions at read time.
pub(crate) fn changed_off_zone_keyword_contributions(
    state: &GameState,
    object_id: ObjectId,
) -> Vec<OffZoneKeywordContribution> {
    match off_zone_keyword_answer(state, object_id) {
        OffZoneKeywordAnswer::Live(_) | OffZoneKeywordAnswer::Base(_) => Vec::new(),
        OffZoneKeywordAnswer::Changed(contributions) => contributions,
    }
}

'''
old_find = '''    effective_off_zone_keywords(state, object_id)
        .into_iter()
        .rev()
        .find(|keyword| keyword.kind() == kind)
}
'''
new_find = '''    match off_zone_keyword_answer(state, object_id) {
        OffZoneKeywordAnswer::Live(keywords) | OffZoneKeywordAnswer::Base(keywords) => keywords
            .iter()
            .rev()
            .find(|keyword| keyword.kind() == kind)
            .cloned(),
        OffZoneKeywordAnswer::Changed(contributions) => contributions
            .into_iter()
            .rev()
            .map(|entry| entry.keyword)
            .find(|keyword| keyword.kind() == kind),
    }
}
'''
old_has = '''    effective_off_zone_keyword(state, object_id, kind).is_some()
}
'''
new_has = '''    match off_zone_keyword_answer(state, object_id) {
        OffZoneKeywordAnswer::Live(keywords) | OffZoneKeywordAnswer::Base(keywords) => {
            keywords.iter().any(|keyword| keyword.kind() == kind)
        }
        OffZoneKeywordAnswer::Changed(contributions) => contributions
            .iter()
            .any(|entry| entry.keyword.kind() == kind),
    }
}
'''
assert old_mid.count(old_find) == 1 and old_mid.count(old_has) == 1, (old_mid.count(old_find), old_mid.count(old_has))
s = s[:a] + new_top + old_mid.replace(old_find, new_find).replace(old_has, new_has) + s[c:]
open(R + p, "w").write(s)

t = "game/triggers.rs"
sub(t, "    crate::game::off_zone_characteristics::effective_off_zone_keyword_contributions(state, obj.id)\n",
       "    crate::game::off_zone_characteristics::changed_off_zone_keyword_contributions(state, obj.id)\n")
sub(t, '''                && synthesize_granted_keyword_triggers(
                    obj,
                    crate::game::off_zone_characteristics::effective_off_zone_keywords(
                        state, source_id,
                    )
                    .iter(),
                )
                .into_iter()
                .any(|(_, def)| trigger_definition_functions_in_zone(&def, zone)))
''', '''                && crate::game::off_zone_characteristics::off_zone_keywords_unless_base(
                    state, source_id,
                )
                .is_some_and(|keywords| {
                    synthesize_granted_keyword_triggers(obj, keywords.iter())
                        .into_iter()
                        .any(|(_, def)| trigger_definition_functions_in_zone(&def, zone))
                }))
''')
sub(t, '''                if occurrence_state == obj.trigger_occurrence_state
                    && with_keyword_companions(&obj.trigger_definitions, &companions)
                        .eq(obj.trigger_definitions.iter_all())
                {
''', '''                let same_list = if companions.is_empty() {
                    // Nothing to append: the rebuilt list differs only by a companion it drops.
                    !obj.trigger_definitions.iter_all().any(is_keyword_companion)
                } else {
                    with_keyword_companions(&obj.trigger_definitions, &companions)
                        .eq(obj.trigger_definitions.iter_all())
                };
                if occurrence_state == obj.trigger_occurrence_state && same_list {
''')
sub(t, '''/// An off-zone recipient's trigger list with its keyword companions replaced
''', '''fn is_keyword_companion(entry: &TriggerEntry) -> bool {
    matches!(
        entry.occurrence,
        TriggerDefinitionOccurrenceRef::KeywordCompanion { .. }
    )
}

/// An off-zone recipient's trigger list with its keyword companions replaced
''')
sub(t, '''        .iter_all()
        .filter(|entry| {
            !matches!(
                entry.occurrence,
                TriggerDefinitionOccurrenceRef::KeywordCompanion { .. }
            )
        })
        .chain(companions)
''', '''        .iter_all()
        .filter(|entry| !is_keyword_companion(entry))
        .chain(companions)
''')
# Inline tap-mana triggers: no such trigger on the object, no context.
sub(t, '''        if object.zone != Zone::Battlefield {
            continue;
        }
        let source_context = trigger_source_context_for_latch(state, object);
        for active in super::functioning_abilities::active_trigger_definitions(state, object) {
            let definition_ref = active.definition_ref.clone();
            let trigger_definition = active.definition;
            let source_context = source_context_for_definition(&source_context, trigger_definition);
            if !matches!(
                trigger_definition.mode,
                TriggerMode::TapsForMana | TriggerMode::ManaAbilityProduced
            ) {
                continue;
            }
''', '''        if object.zone != Zone::Battlefield {
            continue;
        }
        let couples_to_a_mana_tap = |definition: &TriggerDefinition| {
            matches!(
                definition.mode,
                TriggerMode::TapsForMana | TriggerMode::ManaAbilityProduced
            )
        };
        // Most permanents have no such trigger; the context below is only read for one.
        if !object
            .trigger_definitions
            .iter_all()
            .any(|entry| couples_to_a_mana_tap(entry.definition()))
        {
            continue;
        }
        let source_context = trigger_source_context_for_latch(state, object);
        for active in super::functioning_abilities::active_trigger_definitions(state, object) {
            let definition_ref = active.definition_ref.clone();
            let trigger_definition = active.definition;
            let source_context = source_context_for_definition(&source_context, trigger_definition);
            if !couples_to_a_mana_tap(trigger_definition) {
                continue;
            }
''')
print("ok")

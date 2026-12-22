exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
R='phase-parser/src/parser/oracle_static/restriction.rs'
s=rd(R)
anchor='/// CR 601.2 + CR 602.5 + CR 117.1a + CR 117.1b: Parse "[subject] can cast spells\n'
assert s.count(anchor)==1
wr(R,s.replace(anchor,'''/// CR 702.26a + CR 101.2: "<subject> can't phase in[.]" as a whole line.
fn parse_cant_phase_in_line(input: &str) -> OracleResult<'_, &str> {
    all_consuming(terminated(
        take_until(" can't phase in"),
        (tag(" can't phase in"), opt(char('.'))),
    ))
    .parse(input)
}

pub(crate) fn is_cant_phase_in_static(lower: &str) -> bool {
    parse_cant_phase_in_line(lower.trim()).is_ok()
}

/// CR 702.26a + CR 101.2: a printed "Permanents can't phase in." (Disciple of Caelus
/// Nin; the Human token of The City on the Edge of Forever).
pub(crate) fn try_parse_cant_phase_in_static(text: &str, lower: &str) -> Option<StaticDefinition> {
    let (_, subject) = parse_cant_phase_in_line(lower.trim()).ok()?;
    Some(
        StaticDefinition::new(StaticMode::CantPhaseIn)
            .affected(parse_rule_static_subject_filter(subject)?)
            .description(text.to_string()),
    )
}

'''+anchor))
sub('phase-parser/src/parser/oracle_static/mod.rs','''pub(crate) use restriction::parse_cant_be_activated_exemption_in_text;
''','''pub(crate) use restriction::is_cant_phase_in_static;
pub(crate) use restriction::parse_cant_be_activated_exemption_in_text;
''')
sub('phase-parser/src/parser/oracle_static/dispatch.rs','''    if let Some(result) = try_parse_unspent_mana_loss_causes_life_loss_static(&text, &lower) {
        return Some(result);
    }
''','''    if let Some(result) = try_parse_unspent_mana_loss_causes_life_loss_static(&text, &lower) {
        return Some(result);
    }

    if let Some(result) = try_parse_cant_phase_in_static(&text, &lower) {
        return Some(result);
    }
''')
sub('phase-parser/src/parser/oracle_classifier.rs','''    if super::oracle_static::is_unspent_mana_loss_causes_life_loss_static(lower) {
        return true;
    }
''','''    if super::oracle_static::is_unspent_mana_loss_causes_life_loss_static(lower) {
        return true;
    }

    if super::oracle_static::is_cant_phase_in_static(lower) {
        return true;
    }
''')
E='engine/src/game/static_abilities.rs'
sub(E,'''    // (3) Printed static (parity with the CantUntap intrinsic path).
    check_static_ability(
        state,
        StaticMode::CantPhaseIn,
        &StaticCheckContext {
            target_id: Some(object_id),
            ..Default::default()
        },
    )
''','''    // (3) Printed static. CR 702.26b: filters skip a phased-out object, but this
    // restriction speaks about exactly those ("rules and effects that specifically
    // mention phased-out permanents"), so the filter is asked as if the object were
    // phased in. The carriers come from the live state: a phased-out one has no effect.
    if !static_kind_present(state, StaticMode::CantPhaseIn.kind()) {
        return false;
    }
    let mut as_phased_in = state.clone();
    if let Some(obj) = as_phased_in.objects.get_mut(&object_id) {
        obj.phase_status = crate::game::game_object::PhaseStatus::PhasedIn;
    }
    let context = StaticCheckContext {
        target_id: Some(object_id),
        ..Default::default()
    };
    game_functioning_statics(state).any(|(obj, def)| {
        def.mode == StaticMode::CantPhaseIn
            && static_ability_match_applies(
                &as_phased_in,
                &StaticMode::CantPhaseIn,
                &context,
                obj,
                def,
            )
    })
''')

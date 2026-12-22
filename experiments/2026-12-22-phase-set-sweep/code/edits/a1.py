p='src/game/effects/cast_copy_of_card.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a[:80]); s=s.replace(a,b)
r('''        let copy_id =
            cast_one_copy(state, source_id, ability, events).map_err(EffectError::InvalidParam)?;

''','''        // CR 707.12 + CR 601.2b: the modes of a modal card's copy are announced
        // as the copy is cast, so it takes the ordinary casting pipeline.
        if state
            .objects
            .get(&source_id)
            .is_some_and(|source| source.modal.is_some())
        {
            let (body, _, origin_zone) =
                copy_of_card(state, source_id, ability).map_err(EffectError::InvalidParam)?;
            super::cast_from_zone::cast_modal_copy_during_resolution(
                state,
                ability,
                body,
                origin_zone,
                events,
            )?;
            // The copy could not be cast, or its cast asked nothing: the next
            // copy follows at once.
            if matches!(state.waiting_for, WaitingFor::Priority { .. }) {
                continue;
            }
            stash_remaining_copies(state, ability, cost, &source_ids, &source_positions, index);
            return Ok(());
        }
        let copy_id =
            cast_one_copy(state, source_id, ability, events).map_err(EffectError::InvalidParam)?;

''')
a=s.index('''            let mut resume = ability.clone();
            resume.effect = Effect::CastCopyOfCard {
                target: TargetFilter::None,
                cost: cost.clone(),
                count: None,
            };
            resume.sub_ability = None;
            // The rest''')
b=s.index('            return Ok(());\n        }\n    }\n\n    events.push',a)
s=s[:a]+'            stash_remaining_copies(state, ability, cost, &source_ids, &source_positions, index);\n'+s[b:]
r('''/// CR 707.12 + CR 601.3 + CR 113.6f: the copy is created in the original's
/// zone and''','''/// The copy of `source_ids[index]` is being announced: park the casts of the
/// remaining sources (or, after the last one, this effect's completion) behind
/// that announcement.
fn stash_remaining_copies(
    state: &mut GameState,
    ability: &ResolvedAbility,
    cost: &ManaCost,
    source_ids: &[ObjectId],
    source_positions: &[usize],
    index: usize,
) {
    let mut resume = ability.clone();
    resume.effect = Effect::CastCopyOfCard {
        target: TargetFilter::None,
        cost: cost.clone(),
        count: None,
    };
    resume.sub_ability = None;
    // The rest of this iteration only (see the choice resume in `resolve`).
    resume.repeat_for = None;
    if index + 1 < source_ids.len() {
        if source_positions.len() == source_ids.len() {
            // The remaining sources are this ability's own target
            // occurrences: project them, pins included.
            resume.project_target_occurrences(&source_positions[index + 1..]);
        } else {
            // A tracked-set population: fresh, unpinned.
            resume.set_unpinned_targets(
                source_ids[index + 1..]
                    .iter()
                    .copied()
                    .map(TargetRef::Object)
                    .collect(),
            );
        }
    } else {
        resume.clear_targets();
    }
    super::append_to_pending_continuation(state, Some(Box::new(resume)));
}

/// CR 707.12 + CR 601.3 + CR 113.6f: the copy is created in the original's
/// zone and''')
r('''fn cast_one_copy(
    state: &mut GameState,
    source_id: ObjectId,
    ability: &ResolvedAbility,
    events: &mut Vec<GameEvent>,
) -> Result<ObjectId, String> {
''','''/// CR 707.12: the copy of `source_id`'s card, not yet installed, with the card's
/// id and the zone the card is in. Draws the copy's object id.
fn copy_of_card(
    state: &mut GameState,
    source_id: ObjectId,
    ability: &ResolvedAbility,
) -> Result<(GameObject, CardId, Zone), String> {
''')
r('''    let ability_def = spell_ability_definition(&source.abilities);
    let mut copy = source;''','''    let mut copy = source;''')
r('''    copy.clear_cast_payment_stamps();
    crate::game::zones::resolve_and_apply_copy_creation(state, copy);
''','''    copy.clear_cast_payment_stamps();
    Ok((copy, card_id, origin_zone))
}

fn cast_one_copy(
    state: &mut GameState,
    source_id: ObjectId,
    ability: &ResolvedAbility,
    events: &mut Vec<GameEvent>,
) -> Result<ObjectId, String> {
    let (copy, card_id, origin_zone) = copy_of_card(state, source_id, ability)?;
    let copy_id = copy.id;
    let ability_def = spell_ability_definition(&copy.abilities);
    crate::game::zones::resolve_and_apply_copy_creation(state, copy);
''')
r('''use crate::game::filter::{matches_target_filter, FilterContext};
''','''use crate::game::filter::{matches_target_filter, FilterContext};
use crate::game::game_object::GameObject;
''')
r('use crate::types::identifiers::{ObjectId, TrackedSetId};\n','use crate::types::identifiers::{CardId, ObjectId, TrackedSetId};\nuse crate::types::mana::ManaCost;\n')
r('''    use crate::types::identifiers::{CardId, TrackedSetId};
    use crate::types::mana::ManaCost;
''','')
open(p,'w').write(s)

p='src/game/effects/cast_from_zone.rs'
s=open(p).read()
r('''    crate::game::ledger::validate_spell_cast_recording(state, ability.controller)
        .map_err(stack_spell_copy_cast_ledger_error)?;
    crate::game::casting_costs::validate''','''    // CR 707.12 + CR 601.2b: `CopySpell` put the copy of a modal card on the
    // stack with no modes announced. Casting it announces them, so the copy goes
    // back to the zone of the copied card, under its own id, and is cast from
    // there through the ordinary pipeline.
    if obj.modal.is_some() {
        let origin_zone = obj
            .copied_from_zone
            .map_or(Zone::Exile, |origin| origin.zone);
        crate::game::effects::prepare::cleanup_failed_prepared_copy_cast(state, copy_id);
        return cast_modal_copy_during_resolution(state, ability, obj, origin_zone, events);
    }
    crate::game::ledger::validate_spell_cast_recording(state, ability.controller)
        .map_err(stack_spell_copy_cast_ledger_error)?;
    crate::game::casting_costs::validate''')
r('''/// CR 608.2g + CR 601.2a–i: Cast a single targeted card DURING''','''/// CR 707.12 + CR 601.2b: cast `body`, a copy of a modal card that is not
/// installed anywhere yet, without paying its mana cost. The copy is created in
/// the zone the copied card is in (`origin_zone`) and cast from there through the
/// ordinary casting pipeline, which announces its modes (and so makes its caster
/// face a dilemma, CR 700.2) and then its targets. A copy that can't be cast stays
/// where it was created and ceases to exist (CR 704.5e).
pub(super) fn cast_modal_copy_during_resolution(
    state: &mut GameState,
    ability: &ResolvedAbility,
    mut body: GameObject,
    origin_zone: Zone,
    events: &mut Vec<GameEvent>,
) -> Result<(), EffectError> {
    let copy_id = body.id;
    body.zone = match origin_zone {
        Zone::Graveyard | Zone::Hand => origin_zone,
        // A library position would have to be invented, and the other zones hold
        // no castable card: the copy waits in exile.
        Zone::Exile | Zone::Library | Zone::Battlefield | Zone::Stack | Zone::Command => {
            Zone::Exile
        }
    };
    // CR 707.12a: a copy of a card, not a token (a token outside the battlefield
    // could not be moved to the stack, CR 111.8).
    body.is_token = false;
    body.is_copy = true;
    body.owner = ability.controller;
    body.controller = ability.controller;
    // The cast stamps its own provenance and modes, and only this effect's
    // permission lets the copy be cast.
    body.cast_from_zone = None;
    body.chosen_modes.clear();
    body.casting_permissions.clear();
    crate::game::zones::resolve_and_apply_copy_creation(state, body);
    cast_single_target_during_resolution(state, ability, copy_id, None, false, None, events)
}

/// CR 608.2g + CR 601.2a–i: Cast a single targeted card DURING''')
open(p,'w').write(s)

p='src/game/zones.rs'
s=open(p).read()
r('''        Zone::Stack | Zone::Exile => {}
        Zone::Library | Zone::Hand | Zone::Battlefield | Zone::Graveyard | Zone::Command => {''','''        Zone::Stack | Zone::Exile | Zone::Hand | Zone::Graveyard => {}
        Zone::Library | Zone::Battlefield | Zone::Command => {''')
r('''    if zone == Zone::Exile {
        add_to_zone(state, id, Zone::Exile, owner);
    }
    // CR 707.10''','''    if zone != Zone::Stack {
        add_to_zone(state, id, zone, owner);
    }
    // CR 707.10''')
r('''Stack membership belongs to the
/// copy's `StackPush`; an exiled copy joins the exile container. No event.''','''Stack membership belongs to the
/// copy's `StackPush`; a copy created in another zone (CR 707.12) joins that
/// zone's container. No event.''')
r('''/// a copy its writer built on the stack or in exile with''','''/// a copy its writer built on the stack, in exile, or in a hand or graveyard with''')
open(p,'w').write(s)

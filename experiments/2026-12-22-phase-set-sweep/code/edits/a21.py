exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
C='engine/src/game/effects/cast_from_zone.rs'
s=rd(C)
s=s.replace('is_free_immediate_graveyard_pick','is_immediate_graveyard_pick')
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a)
    s=s.replace(a,b)
r('''/// CR 608.2g + CR 115.1: an untargeted free cast from a graveyard ("you may
/// cast an instant or sorcery spell from your graveyard without paying its mana
/// cost" — Diviner of Mist; "… from that player's graveyard" — Sorcerous Squall)
/// names no card,''','''/// CR 608.2g: [`is_free_immediate_cast`] with or without the free cost: a cast paid at
/// its printed cost ("you may cast an artifact, instant, or sorcery spell from your
/// graveyard" — Bilbo, Thief in the Night) is made while the ability resolves too.
fn is_immediate_cast(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::CastFromZone {
            alt_ability_cost: None,
            duration: None,
            mode: crate::types::ability::CardPlayMode::Cast,
            ..
        }
    )
}

/// CR 608.2g + CR 115.1: an untargeted cast from a graveyard ("you may
/// cast an instant or sorcery spell from your graveyard without paying its mana
/// cost" — Diviner of Mist; "… from that player's graveyard" — Sorcerous Squall)
/// names no card,''')
r('''        && is_free_immediate_cast(&ability.effect)
        && matches!(
            &ability.effect,
            Effect::CastFromZone { target, .. } if''','''        && is_immediate_cast(&ability.effect)
        && matches!(
            &ability.effect,
            Effect::CastFromZone { target, .. } if''')
r('''    let during_resolution = matches!(source_zone, Zone::Hand | Zone::Graveyard)
        && is_free_immediate_cast(&stash.effect);
''','''    let during_resolution = match source_zone {
        Zone::Hand => is_free_immediate_cast(&stash.effect),
        // The graveyard opener is reached only for `is_immediate_graveyard_pick`.
        Zone::Graveyard => is_immediate_cast(&stash.effect),
        _ => false,
    };
''')
r('''            // CR 608.2g: an untargeted free graveyard cast is picked while this
''','''            // CR 608.2g: an untargeted graveyard cast is picked while this
''')
wr(C,s)

exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
T='engine/tests/integration/avatar_draft_cards.rs'
wr(T,rd(T)+'''
/// CR 607.2a + CR 108.3: Boiling Rock Rioter casts from its own exile pool, and
/// only cards its controller owns.
#[test]
fn boiling_rock_rioter_casts_only_its_own_exiled_cards() {
    let parsed = engine::parser::oracle::parse_oracle_text(
        "Tap an untapped Ally you control: Exile target card from a graveyard.\\nWhenever this creature attacks, you may cast an Ally spell from among cards you own exiled with this creature.",
        "Boiling Rock Rioter",
        &[],
        &["Creature".to_string()],
        &["Human".to_string(), "Ally".to_string()],
    );
    let execute = parsed.triggers[0].execute.as_deref().expect("a body");
    let Effect::CastFromZone {
        target: TargetFilter::And { filters },
        ..
    } = &*execute.effect
    else {
        panic!("a cast from the linked pool: {:?}", execute.effect);
    };
    let [TargetFilter::Typed(ally), TargetFilter::ExiledBySource] = filters.as_slice() else {
        panic!("typed card and link: {filters:?}");
    };
    assert!(ally.properties.contains(&FilterProp::Owned {
        controller: ControllerRef::You,
    }));
    assert!(ally.properties.contains(&FilterProp::InZone { zone: Zone::Exile }));
}
''')
sub(T,'use engine::types::ability::TargetRef;','use engine::types::ability::{ControllerRef, Effect, FilterProp, TargetFilter, TargetRef};')

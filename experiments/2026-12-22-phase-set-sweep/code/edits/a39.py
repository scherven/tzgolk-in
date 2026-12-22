exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='phase-parser/src/parser/oracle_effect/mod.rs'
N='phase-parser/src/parser/oracle_nom/quantity.rs'
C='engine/src/game/effects/copy_spell.rs'
T='engine/tests/integration/avatar_draft_cards.rs'
sub(N,'''    let (rest, controller) = opt(map(
        alt((tag(" you already control"), tag(" you control"))),
        |_| ControllerRef::You,
    ))
    .parse(rest)?;
    let (rest, _) = opt(tag(" on the battlefield")).parse(rest)?;''','''    let (rest, controller) = opt(alt((
        value(ControllerRef::You, tag(" you already control")),
        value(ControllerRef::You, tag(" you control")),
        // CR 608.2c: "that player copies that spell for each other creature they
        // control" (Mirrorwing Dragon) \u2014 "they" cast the triggering spell.
        value(ControllerRef::TriggeringPlayer, tag(" they control")),
    )))
    .parse(rest)?;
    let (rest, _) = opt(tag(" on the battlefield")).parse(rest)?;''')
sub(M,'''                if let Effect::CopySpell {
                    target, retarget, ..
                } = &mut stripped_clause.effect
                {
                    if zada_distinct_copy_targets {''','''                if let Effect::CopySpell {
                    target,
                    retarget,
                    copier,
                    ..
                } = &mut stripped_clause.effect
                {
                    // CR 707.10: the player who copies a spell controls the copy.
                    if tag::<_, _, OracleError<'_>>("that player copies ")
                        .parse(stripped_text_no_qty.to_ascii_lowercase().as_str())
                        .is_ok()
                    {
                        *copier = Some(ControllerRef::TriggeringPlayer);
                    }
                    if zada_distinct_copy_targets {''')
sub(C,'''            .into_iter()
            .next(),
        ControllerRef::ScopedPlayer
''','''            .into_iter()
            .next(),
        // CR 707.10: "that player copies that spell" (Mirrorwing Dragon) names the
        // player whose cast triggered the ability.
        ControllerRef::TriggeringPlayer => {
            state.current_trigger_event.as_ref().and_then(|event| {
                crate::game::targeting::extract_player_from_event(event, state)
            })
        }
        ControllerRef::ScopedPlayer
''')
sub(C,'''        | ControllerRef::SourceChosenPlayer
        | ControllerRef::TriggeringPlayer
        // CR 303.4b: Enchanted-player scope cannot resolve a copier.''','''        | ControllerRef::SourceChosenPlayer
        // CR 303.4b: Enchanted-player scope cannot resolve a copier.''')
s=rd(C)
s=s.replace('''/// concrete player relative to the copy's controller. Only the variants
/// meaningful as a copier are handled: `You` (the controller) and `Opponent`
/// (the controller's opponent). Other''','''/// concrete player relative to the copy's controller. Only the variants
/// meaningful as a copier are handled: `You` (the controller), `Opponent`
/// (the controller's opponent) and `TriggeringPlayer`. Other''')
wr(C,s)
wr(T,rd(T)+'''
/// CR 707.10: Mirrorwing Dragon's copies go to the caster's other creatures and
/// belong to the caster, whoever controls the Dragon.
#[test]
fn mirrorwing_dragon_copies_the_spell_for_the_casters_creatures() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    let dragon = scenario
        .add_creature(P1, "Mirrorwing Dragon", 4, 5)
        .from_oracle_text(
            "Flying\\nWhenever a player casts an instant or sorcery spell that targets only this creature, that player copies that spell for each other creature they control that the spell could target. Each copy targets a different one of those creatures.",
        )
        .id();
    let theirs = scenario.add_vanilla(P1, 1, 1);
    let mine = scenario.add_vanilla(P0, 1, 1);
    let other = scenario.add_vanilla(P0, 2, 2);
    let growth = scenario
        .add_spell_to_hand_from_oracle(
            P0,
            "Growth",
            true,
            "Target creature gets +3/+3 until end of turn. You gain 1 life.",
        )
        .id();
    let mut runner = scenario.build();
    let life = runner.state().players[0].life;
    let outcome = runner.cast(growth).target_object(dragon).resolve();
    let power = |id| outcome.state().objects[&id].power;
    assert_eq!(power(dragon), Some(7));
    assert_eq!(power(mine), Some(4));
    assert_eq!(power(other), Some(5));
    assert_eq!(power(theirs), Some(1), "the caster doesn't control it");
    assert_eq!(outcome.state().players[0].life, life + 3, "the caster owns each copy");
}
''')

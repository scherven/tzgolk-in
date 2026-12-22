exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
Q='phase-parser/src/parser/oracle_effect/sequence.rs'
T='engine/tests/integration/edge_of_eternities_draft_cards.rs'
sub(Q,'''        if !conjugated && next_token_is_count(rest) {
            return true;
        }
''','''        // CR 608.2c: "draw that many cards and lose that much life" (Requiem
        // Monolith) — "that much life" is an amount too.
        let anaphoric_amount = tag::<_, _, OracleError<'_>>("that much life")
            .parse(rest)
            .is_ok();
        if !conjugated && (anaphoric_amount || next_token_is_count(rest)) {
            return true;
        }
''')
sub(Q,'''    #[test]
    fn bare_and_splits_draw_and_lose() {''','''    #[test]
    fn bare_and_splits_draw_and_lose_that_much_life() {
        let chunks = clause_texts("draw that many cards and lose that much life");
        assert_eq!(chunks, vec!["draw that many cards", "lose that much life"]);
    }

    #[test]
    fn bare_and_splits_draw_and_lose() {''')
wr(T,rd(T)+'''
/// CR 608.2c: the ability Requiem Monolith grants draws and drains by the damage dealt.
#[test]
fn requiem_monolith_grant_draws_and_drains_the_damage_dealt() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    let bear = scenario
        .add_creature(P0, "Monolith Bearer", 2, 9)
        .from_oracle_text(
            "Whenever this creature is dealt damage, you draw that many cards and lose that much life.",
        )
        .id();
    for n in 0..5 {
        scenario.add_card_to_library_top(P0, &format!("Library Card {n}"));
    }
    let bolt = scenario
        .add_spell_to_hand_from_oracle(P0, "Shock", true, "Shock deals 2 damage to any target.")
        .id();
    let mut runner = scenario.build();
    let life = runner.state().players[0].life;
    let hand = runner.state().players[0].hand.len();
    runner.cast(bolt).target_object(bear).resolve();
    runner.advance_until_stack_empty();
    assert_eq!(runner.state().players[0].life, life - 2);
    assert_eq!(runner.state().players[0].hand.len(), hand - 1 + 2);
}
''')

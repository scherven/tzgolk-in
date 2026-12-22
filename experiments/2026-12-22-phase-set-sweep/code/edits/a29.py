exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
C='phase-parser/src/parser/oracle_nom/condition.rs'
s=rd(C)
doc='''    /// CR 603.4 + CR 608.2i: Zimone's intervening-if is the look-back entry
    /// tally AND the prime land count, through the existing `And` connective.
'''
assert s.count(doc)==1
s=s.replace(doc,'''    /// CR 608.2c: Earth Rumble Wrestlers' two alternatives stay two conditions.
''')
t='''    #[test]
    fn control_count_quality_conjoins_with_the_entered_this_turn_tally() {'''
assert s.count(t)==1
s=s.replace(t,doc+t)
wr(C,s)
wr('engine/tests/integration/avatar_draft_cards.rs','''//! Avatar: The Last Airbender (TLA) draft-set runtime coverage, driven through
//! the production cast/activate/combat pipeline.

use engine::game::scenario::{GameScenario, P0};
use engine::types::actions::GameAction;
use engine::types::phase::Phase;

/// CR 611.3a + CR 608.2i: Earth Rumble Wrestlers' bonus is on while either
/// alternative holds, and a plain land you already control satisfies neither.
#[test]
fn earth_rumble_wrestlers_counts_a_land_that_entered_this_turn() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    let wrestlers = scenario
        .add_creature(P0, "Earth Rumble Wrestlers", 3, 4)
        .from_oracle_text(
            "Reach\\nThis creature gets +1/+0 and has trample as long as you control a land creature or a land entered the battlefield under your control this turn.",
        )
        .id();
    scenario.add_land(P0, "Old Land");
    let land = scenario.add_land_to_hand(P0, "New Land").id();
    let mut runner = scenario.build();
    assert_eq!(runner.state().objects[&wrestlers].power, Some(3));
    let card_id = runner.state().objects[&land].card_id;
    runner
        .act(GameAction::PlayLand {
            object_id: land,
            card_id,
        })
        .expect("play the land");
    assert_eq!(runner.state().objects[&wrestlers].power, Some(4));
}
''')

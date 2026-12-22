exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
import os
Q='phase-parser/src/parser/oracle_effect/sequence.rs'
H='phase-parser/src/parser/oracle_static/static_helpers.rs'
T='engine/tests/integration/edge_of_eternities_draft_cards.rs'
sub(Q,'''            parse_dig_from_among(&lower, text, ctx)
        }
        // CR 701.33: "[You may] reveal [up to]''','''            parse_dig_from_among(&lower, text, ctx)
        }
        // CR 608.2c: "look at the top two cards of your library. Put one into your
        // hand and the other into your graveyard" (Codecracker Hound, Faerie Snoop)
        // prints the same keep without "of them".
        Effect::Dig { .. } if restore_elided_dig_partitive(&lower).is_some() => {
            let restored = restore_elided_dig_partitive(&lower)?;
            parse_dig_from_among(&restored, &restored, ctx)
        }
        // CR 701.33: "[You may] reveal [up to]''')
sub(Q,'''/// The verb heading a dig keep clause.
''','''/// "put one into your hand and the other/rest …" with its elided "of them"
/// written out, so the keep clause reads like every other one.
fn restore_elided_dig_partitive(lower: &str) -> Option<String> {
    let (tail, _) = (
        tag::<_, _, OracleError<'_>>("put one into "),
        peek((
            alt((tag("your"), tag("their"))),
            tag(" hand and the "),
            alt((tag("other"), tag("rest"))),
        )),
    )
        .parse(lower)
        .ok()?;
    Some(format!("put one of them into {tail}"))
}

/// The verb heading a dig keep clause.
''')
sub(H,'''        TrailingGate::Absent => {}
''','''        TrailingGate::Absent => {
            if definition.condition.is_none() {
                definition.condition = trailing_cost_modifier_window(lower);
            }
        }
''')
sub(H,'''/// CR 601.2f: the typed reading of a cost-modifier gate.
''','''/// CR 601.2f + CR 102.1: "costs {N} less to cast during your turn" (Mental
/// Modulation) / "during your end step" (Closing Statement) \u2014 the time window
/// closing a cost line.
fn trailing_cost_modifier_window(lower: &str) -> Option<StaticCondition> {
    let (_, _, after_verb) = nom_primitives::scan_preceded(lower, |i| {
        alt((
            tag::<_, _, OracleError<'_>>("less to cast"),
            tag("more to cast"),
        ))
        .parse(i)
    })?;
    all_consuming(delimited(
        tag::<_, _, OracleError<'_>>(" during "),
        alt((
            value(StaticCondition::DuringYourTurn, tag("your turn")),
            map(tag("your end step"), |_| StaticCondition::And {
                conditions: vec![
                    StaticCondition::DuringYourTurn,
                    StaticCondition::CurrentPhaseIs {
                        phases: vec![Phase::End],
                    },
                ],
            }),
        )),
        opt(tag(".")),
    ))
    .parse(after_verb.trim_end())
    .ok()
    .map(|(_, condition)| condition)
}

/// CR 601.2f: the typed reading of a cost-modifier gate.
''')
wr(T,'''//! Edge of Eternities (EOE) draft-set runtime coverage, driven through the
//! production cast/activate/combat pipeline.

use engine::game::scenario::{GameScenario, P0, P1};
use engine::types::actions::GameAction;
use engine::types::game_state::WaitingFor;
use engine::types::phase::Phase;
use engine::types::zones::Zone;

/// CR 608.2c: Codecracker Hound's "put one into your hand and the other into your
/// graveyard" keeps one of the two cards looked at.
#[test]
fn codecracker_hound_keeps_one_and_buries_the_other() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    let buried = scenario.add_land_to_library_top(P0, "Buried").id();
    let kept = scenario.add_land_to_library_top(P0, "Kept").id();
    let hound = scenario
        .add_creature_to_hand(P0, "Codecracker Hound", 2, 1)
        .from_oracle_text(
            "When this creature enters, look at the top two cards of your library. Put one into your hand and the other into your graveyard.",
        )
        .id();
    let mut runner = scenario.build();
    runner.cast(hound).resolve();
    for _ in 0..12 {
        let action = match runner.state().waiting_for.clone() {
            WaitingFor::DigChoice { cards, .. } => {
                assert_eq!(cards.len(), 2);
                GameAction::SelectCards { cards: vec![kept] }
            }
            _ if runner.state().stack.is_empty() => break,
            _ => GameAction::PassPriority,
        };
        runner.act(action).expect("resolve the trigger");
    }
    assert_eq!(runner.state().objects[&kept].zone, Zone::Hand);
    assert_eq!(runner.state().objects[&buried].zone, Zone::Graveyard);
}

/// CR 601.2f: Mental Modulation is cheaper on its caster's turn only.
#[test]
fn mental_modulation_is_cheaper_on_your_turn_only() {
    for (active, castable) in [(P0, true), (P1, false)] {
        let mut scenario = GameScenario::new();
        scenario.at_phase(Phase::PreCombatMain);
        scenario.add_vanilla(P1, 1, 1);
        scenario.add_basic_land(P0, engine::types::mana::ManaColor::Blue);
        let spell = scenario
            .add_spell_to_hand(P0, "Mental Modulation", true)
            .from_oracle_text(
                "This spell costs {1} less to cast during your turn.\\nTap target artifact or creature.\\nDraw a card.",
            )
            .with_mana_cost(engine::types::mana::ManaCost::Cost {
                shards: vec![engine::types::mana::ManaCostShard::Blue],
                generic: 1,
            })
            .id();
        let mut runner = scenario.build();
        runner.state_mut().active_player = active;
        runner.state_mut().priority_player = P0;
        runner.state_mut().waiting_for = WaitingFor::Priority { player: P0 };
        let offered = engine::ai_support::legal_actions(runner.state())
            .iter()
            .any(|action| {
                matches!(action, GameAction::CastSpell { object_id, .. } if *object_id == spell)
            });
        assert_eq!(offered, castable, "active player {active:?}");
    }
}
''') if not os.path.exists(T) else None

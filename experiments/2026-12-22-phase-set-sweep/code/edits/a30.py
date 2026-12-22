exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='phase-parser/src/parser/oracle_effect/mod.rs'
O='phase-parser/src/parser/oracle_modal.rs'
sub(M,'''    if let Some(clause) = try_parse_doubles_chosen_objects_triggers(text, ctx) {
        return clause;
    }
''','''    if let Some(clause) = try_parse_doubles_chosen_objects_triggers(text, ctx) {
        return clause;
    }
    if let Some(clause) = try_parse_return_under_an_opponents_control(text, ctx) {
        return clause;
    }
''')
sub(M,'''/// CR 603.2d + CR 611.2c: "if a triggered ability of that creature triggers, that
''','''/// CR 110.2a + CR 608.2d: "return it to the battlefield under an opponent's
/// control" (Sol'Kanar the Tainted; Zuko, Conflicted). The controller chooses the
/// opponent while the ability resolves, then the card enters under that player.
#[inline(never)]
fn try_parse_return_under_an_opponents_control(
    text: &str,
    ctx: &mut ParseContext,
) -> Option<ParsedEffectClause> {
    let lower = text.to_lowercase();
    let (_, head) = terminated(
        preceded(
            peek(tag::<_, _, OracleError<'_>>("return ")),
            take_until(" under an opponent"),
        ),
        (
            tag(" under an opponent"),
            alt((tag("'s control"), tag("\\u{2019}s control"))),
            opt(tag(".")),
            eof,
        ),
    )
    .parse(lower.as_str())
    .ok()?;
    let head = text.get(..head.len())?;
    let mut returned = parse_effect_clause(head, ctx);
    let Effect::ChangeZone {
        destination: Zone::Battlefield,
        enters_under: enters_under @ None,
        ..
    } = &mut returned.effect
    else {
        return None;
    };
    if returned.sub_ability.is_some() {
        return None;
    }
    *enters_under = Some(ControllerRef::ChosenPlayer {
        index: ctx.chosen_player_count,
    });
    let mut clause = parsed_clause(Effect::Choose {
        chooser: ControllerRef::You,
        choice_type: ChoiceType::opponent(),
        persist: false,
        selection: TargetSelectionMode::Chosen,
    });
    clause.sub_ability = Some(Box::new(AbilityDefinition::new(
        AbilityKind::Spell,
        returned.effect,
    )));
    Some(clause)
}

/// CR 603.2d + CR 611.2c: "if a triggered ability of that creature triggers, that
''')

sub(M,'''        tag::<_, _, OracleError<'_>>("return it "),
        tag("return them "),
''','''        tag::<_, _, OracleError<'_>>("return it "),
        tag("return him "),
        tag("return her "),
        tag("return them "),
''')
sub(M,'''pub(crate) fn singular_battlefield_recall(lower: &str) -> bool {
    tag::<_, _, OracleError<'_>>("return it ")
        .parse(lower)
        .is_ok()
        && scan''','''pub(crate) fn singular_battlefield_recall(lower: &str) -> bool {
    alt((
        tag::<_, _, OracleError<'_>>("return it "),
        tag("return him "),
        tag("return her "),
    ))
    .parse(lower)
    .is_ok()
        && scan''')
sub(O,'''            let mut ability = parse_ability_ir_with_context(&mode.body, kind, &mut mode_ctx);
''','''            // CR 608.2c: an instruction in the header is followed before the mode's.
            let body = match header.and_then(|header| modal_header_instruction(&header.raw)) {
                Some(instruction) => format!("{instruction}. {}", mode.body),
                None => mode.body.clone(),
            };
            let mut ability = parse_ability_ir_with_context(&body, kind, &mut mode_ctx);
''')
sub(O,'''fn parse_modal_mode_irs(
''','''/// CR 700.2 + CR 608.2c: the instruction a modal header carries besides the choice,
/// "choose one that hasn't been chosen and you lose 2 life —" (Zuko, Conflicted).
fn modal_header_instruction(header: &str) -> Option<&str> {
    let (rest, _) = (
        take_until::<_, _, OracleError<'_>>("hasn't been chosen and "),
        tag("hasn't been chosen and "),
    )
        .parse(header)
        .ok()?;
    let (_, instruction) = preceded(
        peek(tag::<_, _, OracleError<'_>>("you ")),
        take_until(" \\u{2014}"),
    )
    .parse(rest)
    .ok()?;
    Some(instruction)
}

fn parse_modal_mode_irs(
''')
T='engine/tests/integration/avatar_draft_cards.rs'
sub(T,'''use engine::game::scenario::{GameScenario, P0};
use engine::types::actions::GameAction;
use engine::types::phase::Phase;
''','''use engine::game::scenario::{GameScenario, P0};
use engine::types::actions::GameAction;
use engine::types::game_state::WaitingFor;
use engine::types::phase::Phase;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
''')
wr(T,rd(T)+'''
/// CR 608.2c + CR 110.2a + CR 608.2d: whichever mode is chosen, Zuko's controller
/// loses 2 life; the last mode returns Zuko under the chosen opponent's control.
#[test]
fn zuko_conflicted_costs_life_and_changes_sides() {
    for (mode, controller) in [(0, PlayerId(0)), (3, PlayerId(2))] {
        let mut scenario = GameScenario::new_n_player(3, 42);
        scenario.at_phase(Phase::Upkeep);
        for player in 0..3 {
            scenario.with_library_top(PlayerId(player), &["Island", "Island", "Island"]);
        }
        let zuko = scenario
            .add_creature(P0, "Zuko, Conflicted", 2, 3)
            .from_oracle_text(
                "At the beginning of your first main phase, choose one that hasn't been chosen and you lose 2 life \\u{2014}\\n\\u{2022} Draw a card.\\n\\u{2022} Put a +1/+1 counter on Zuko.\\n\\u{2022} Add {R}.\\n\\u{2022} Exile Zuko, then return him to the battlefield under an opponent's control.",
            )
            .id();
        let mut runner = scenario.build();
        let life = runner.state().players[0].life;
        let mut chosen_mode = false;
        for _ in 0..64 {
            let action = match runner.state().waiting_for.clone() {
                WaitingFor::AbilityModeChoice { .. } => {
                    chosen_mode = true;
                    GameAction::SelectModes {
                        indices: vec![mode],
                    }
                }
                WaitingFor::NamedChoice { player, .. } => {
                    assert_eq!(player, P0);
                    GameAction::ChooseOption {
                        choice: "2".to_string(),
                    }
                }
                _ if chosen_mode && runner.state().stack.is_empty() => break,
                _ => GameAction::PassPriority,
            };
            runner.act(action).expect("advance");
        }
        assert!(chosen_mode);
        assert_eq!(runner.state().players[0].life, life - 2);
        assert_eq!(runner.state().objects[&zuko].zone, Zone::Battlefield);
        assert_eq!(runner.state().objects[&zuko].controller, controller);
    }
}
''')

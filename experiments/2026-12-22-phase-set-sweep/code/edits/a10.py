exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
I='phase-parser/src/parser/oracle_effect/imperative.rs'
sub(I,'''            if let Some(clause) = super::lower::try_parse_prevent_distribute(text) {
                return clause;
            }
            // Fallback: standard prevent''','''            if let Some(clause) = super::lower::try_parse_prevent_distribute(text) {
                return clause;
            }
            if let Some(clause) = try_parse_prevent_dealt_by_counted_targets(text) {
                return clause;
            }
            // Fallback: standard prevent''')
sub(I,'''/// CR 115.1a: the shared recipient marker for declaration classification and counts.
''','''/// CR 615.1a + CR 115.6 + CR 611.2a: "prevent all [combat] damage that would be dealt
/// by up to one target creature" with its window outside the clause ("for as long as
/// this Saga remains on the battlefield", "Old Fat Spider Can't See Me"). The chosen
/// creature carries the prevention of its own damage for exactly the stated window: a
/// continuous effect, so any duration the effect grammar reads bounds it, where a
/// shield has no expiry for a host's departure. A window inside the clause ("this
/// turn") belongs to the shield route and is declined here.
fn try_parse_prevent_dealt_by_counted_targets(text: &str) -> Option<ParsedEffectClause> {
    let lower = text.to_lowercase();
    let (combat, dealers) = nom_on_lower(text, &lower, |i| {
        terminated(
            preceded(
                tag("prevent all "),
                map(opt(tag("combat ")), |combat| combat.is_some()),
            ),
            tag("damage that would be dealt by "),
        )
        .parse(i)
    })?;
    let (declared, multi_target) = strip_leading_quantifier(dealers);
    let multi_target = multi_target?;
    let declared_lower = declared.to_lowercase();
    nom_on_lower(declared, &declared_lower, |i| {
        value((), peek(nom_target::parse_declared_target_prefix)).parse(i)
    })?;
    let (target, rest) = parse_target(declared);
    if !matches!(rest.trim(), "" | ".") {
        return None;
    }
    let mut prevention = ReplacementDefinition::new(ReplacementEvent::DamageDone)
        .damage_source_filter(TargetFilter::SelfRef)
        .prevention_shield(PreventionAmount::All)
        .description(text.to_string());
    if combat {
        prevention = prevention.combat_scope(CombatDamageScope::CombatOnly);
    }
    let mut clause = parsed_clause(Effect::GenericEffect {
        static_abilities: vec![StaticDefinition::continuous()
            .affected(TargetFilter::ParentTarget)
            .modifications(vec![ContinuousModification::GrantReplacement {
                replacement: Box::new(prevention),
            }])
            .description(text.to_string())],
        duration: None,
        target: Some(target),
        end_cost: None,
    });
    clause.multi_target = Some(multi_target);
    Some(clause)
}

/// CR 115.1a: the shared recipient marker for declaration classification and counts.
''')
s=rd(I)
if 'CombatDamageScope' not in s.split('impl ')[0].split('fn try_parse_prevent_dealt_by_counted')[0]:
    s=s.replace('    CardSelectionMode, CategoryChooserScope, ChoiceType, Chooser, CoinFlipResult, CoinFlipRun,\n','    CardSelectionMode, CategoryChooserScope, ChoiceType, Chooser, CoinFlipResult, CoinFlipRun,\n    CombatDamageScope,\n',1)
s=s.replace('    PtValue, QuantityExpr, QuantityRef, ReassembleControlMode, ReturnResultReadSpec,\n','    PtValue, QuantityExpr, QuantityRef, ReassembleControlMode, ReplacementDefinition,\n    ReturnResultReadSpec,\n',1)
wr(I,s)
O='phase-parser/src/parser/oracle_tests.rs'
s=rd(O)
i=s.index("    // Old Fat Spider Can't See Me chapter II has both an unsupported source"); j=s.index("    // … while the two unenforceable wordings fail the line honestly.")
blk=s[i:j]
k=blk.index('    assert!(\n        unimplemented_keys(&saga)')
blk='''    // Old Fat Spider Can't See Me chapter II names the damage's source and a
    // presence lifetime: the chosen creature carries the prevention for that
    // window, never a shield whose lifetime this seam refuses.
'''+blk[blk.index('    let saga ='):k]+'''    assert_eq!(unimplemented_keys(&saga), Vec::<String>::new());
    let chapter = saga.triggers[1].execute.as_deref().expect("chapter II");
    assert_eq!(chapter.duration, Some(Duration::WhileHostOnBattlefield));
    assert_eq!(chapter.multi_target, Some(MultiTargetSpec::up_to_fixed(1)));
    let Effect::GenericEffect {
        static_abilities, ..
    } = &*chapter.effect
    else {
        panic!("{chapter:?}");
    };
    assert!(matches!(
        static_abilities[0].modifications.as_slice(),
        [ContinuousModification::GrantReplacement { replacement }]
            if replacement.damage_source_filter == Some(TargetFilter::SelfRef)
    ));

'''
s=s[:i]+blk+s[j:]; wr(O,s)
E_='engine/tests/integration/parser_oracle_effect.rs'
s=rd(E_)
L=s.split('\n'); n=[x for x in L if not x.strip().startswith('("Old Fat Spider Can\'t See Me"')]; assert len(L)-len(n)==1; wr(E_,'\n'.join(n))
D='engine/tests/integration/modal_saga_chapter_runtime.rs'
s=rd(D)
s=s.rstrip('\n')+'''

const OLD_FAT_SPIDER: &str = "(As this Saga enters and after your draw step, add a lore counter. Sacrifice after IV.)\\nI \\u{2014} Target creature you control gains hexproof for as long as this Saga remains on the battlefield.\\nII \\u{2014} Prevent all damage that would be dealt by up to one target creature for as long as this Saga remains on the battlefield.\\nIII, IV \\u{2014} Draw a card.";

/// CR 615.1a + CR 611.2b: "Old Fat Spider Can't See Me" chapter II prevents the damage
/// the chosen creature deals, not damage dealt to it, until the Saga leaves.
#[test]
fn old_fat_spider_chapter_two_silences_a_creature_while_the_saga_remains() {
    let mut scenario = GameScenario::new();
    scenario.at_phase(Phase::PreCombatMain);
    scenario.with_library_top(P0, &["Forest", "Forest", "Forest"]);
    let saga = scenario
        .add_enchantment_from_oracle(P0, "\\"Old Fat Spider Can't See Me\\"", OLD_FAT_SPIDER)
        .with_subtypes(vec!["Saga"])
        .id();
    let bear = scenario.add_creature(P0, "Bear", 2, 9).id();
    let spider = scenario.add_creature(P1, "Spider", 3, 9).id();
    let mut spell = |text: &str| {
        scenario
            .add_spell_to_hand_from_oracle(P0, "Probe", true, text)
            .with_mana_cost(ManaCost::generic(0))
            .id()
    };
    const FIGHT: &str = "Target creature you control fights target creature you don't control.";
    let fights = [spell(FIGHT), spell(FIGHT)];
    let removal = spell("Destroy target enchantment.");
    let mut runner = scenario.build();
    {
        let state = runner.state_mut();
        state
            .objects
            .get_mut(&saga)
            .unwrap()
            .counters_mut(Reader::Outside)
            .insert(CounterType::Lore, 1);
        state.turn_number = 2;
        state.active_player = P0;
        state.phase = Phase::Upkeep;
        state.priority_player = P0;
        state.waiting_for = WaitingFor::Priority { player: P0 };
    }
    runner.advance_to_phase(Phase::PreCombatMain);
    assert_eq!(lore_count(&runner, saga), 2);
    for _ in 0..32 {
        match runner.state().waiting_for.clone() {
            WaitingFor::TargetSelection { .. } | WaitingFor::TriggerTargetSelection { .. } => {
                runner
                    .act(GameAction::ChooseTarget {
                        target: Some(TargetRef::Object(spider)),
                    })
                    .expect("choose the Spider");
            }
            WaitingFor::Priority { .. } if runner.state().stack.is_empty() => break,
            WaitingFor::Priority { .. } => {
                runner.act(GameAction::PassPriority).expect("pass priority");
            }
            other => panic!("unexpected prompt {other:?}"),
        }
    }
    let damage = |runner: &GameRunner, id: ObjectId| {
        runner.state().objects[&id].damage_marked(Reader::Outside)
    };
    runner
        .cast(fights[0])
        .target_objects(&[bear, spider])
        .resolve();
    assert_eq!(damage(&runner, bear), 0);
    assert_eq!(damage(&runner, spider), 2);
    runner.cast(removal).target_object(saga).resolve();
    assert_eq!(runner.state().objects[&saga].zone, Zone::Graveyard);
    runner
        .cast(fights[1])
        .target_objects(&[bear, spider])
        .resolve();
    assert_eq!(damage(&runner, bear), 3);
    assert_eq!(damage(&runner, spider), 4);
}
'''
s=s.replace('use engine::types::actions::GameAction;','use engine::types::ability::TargetRef;\nuse engine::types::actions::GameAction;',1).replace('use engine::types::phase::Phase;','use engine::types::mana::ManaCost;\nuse engine::types::phase::Phase;',1)
wr(D,s)

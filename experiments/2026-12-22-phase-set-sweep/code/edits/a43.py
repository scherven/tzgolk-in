exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
B='phase-parser/src/parser/oracle_effect/assembly.rs'
T='engine/tests/integration/edge_of_eternities_draft_cards.rs'
sub(B,'''                        if let Some(prev) = defs.last_mut() {
                            prev.sub_ability = Some(Box::new(def));
                        }
                        true
                    }
                }
            } else if let ClauseDisposition::FoldSearchIntoElse''','''                        if let Some(prev) = defs.last_mut() {
                            attach_keyword_override(prev, def);
                        }
                        true
                    }
                }
            } else if let ClauseDisposition::FoldSearchIntoElse''')
sub(B,'''/// The `defs` index an "instead" override binds to as the instruction it replaces.
''','''/// The `defs` index an "instead" override binds to as the instruction it replaces.
''') if False else None
sub(B,'''fn bind_instead_body_to_antecedent(body: &mut AbilityDefinition, antecedent: &AbilityDefinition) {''','''fn bind_instead_body_to_antecedent(body: &mut AbilityDefinition, antecedent: &AbilityDefinition) {''') if False else None
s=rd(B)
k=s.index("fn bind_instead_body_to_antecedent(")
k=s.rindex("\n\n",0,k)+2
s=s[:k]+'''/// CR 608.2c: hang "if that creature has <keyword>, … instead" on the instruction it
/// replaces. "Target creature deals damage to itself equal to its power" (Cut
/// Propulsion) is a target announcement followed by the damage, and the damage is
/// what is replaced. "Twice that much damage" is twice the replaced amount, which is
/// never dealt, so it is written out.
fn attach_keyword_override(prev: &mut AbilityDefinition, mut instead: AbilityDefinition) {
    let announces_only = matches!(*prev.effect, Effect::TargetOnly { .. });
    let host = match prev.sub_ability {
        Some(ref mut replaced) if announces_only => replaced.as_mut(),
        _ => prev,
    };
    if let (
        Effect::DealDamage {
            amount: replaced_amount,
            ..
        },
        Effect::DealDamage {
            amount: QuantityExpr::Multiply { inner, .. },
            ..
        },
    ) = (host.effect.as_ref(), instead.effect.as_mut())
    {
        if matches!(
            **inner,
            QuantityExpr::Ref {
                qty: QuantityRef::EventContextAmount
            }
        ) {
            **inner = replaced_amount.clone();
        }
    }
    host.sub_ability = Some(Box::new(instead));
}

'''+s[k:]
wr(B,s)
wr(T,rd(T)+'''
/// CR 608.2c: Cut Propulsion deals the creature's power once, or twice that to a flyer.
#[test]
fn cut_propulsion_doubles_against_flyers() {
    for (flying, dealt) in [(false, 2), (true, 4)] {
        let mut scenario = GameScenario::new();
        scenario.at_phase(Phase::PreCombatMain);
        let target = {
            let mut builder = scenario.add_creature(P1, "Glider", 2, 9);
            if flying {
                builder.from_oracle_text("Flying");
            }
            builder.id()
        };
        let spell = scenario
            .add_spell_to_hand_from_oracle(
                P0,
                "Cut Propulsion",
                true,
                "Target creature deals damage to itself equal to its power. If that creature has flying, it deals twice that much damage to itself instead.",
            )
            .id();
        let mut runner = scenario.build();
        let outcome = runner.cast(spell).target_object(target).resolve();
        assert_eq!(
            outcome.state().objects[&target].damage_marked,
            dealt,
            "flying: {flying}"
        );
    }
}
''')

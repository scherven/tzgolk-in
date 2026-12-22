import re
H=re.compile(r'<<<<<<< HEAD\n(.*?)=======\n(.*?)>>>>>>> tzgolk/fix-patterns\n',re.S)
G='crates/engine/src/game/'
def f(p,fn,subs=()):
    s=open(p).read(); s,c=H.subn(lambda m:fn(m[1],m[2]),s); assert c==1 and '<<<<<<<' not in s,p
    for a,b in subs: assert s.count(a)==1,(p,a,s.count(a)); s=s.replace(a,b)
    open(p,'w').write(s)
f(G+'casting.rs',lambda o,t:'',[
("""                || casting_costs::cost_has_x(&obj.mana_cost))
    };
    match declaration {""","""                || (casting_costs::cost_has_x(&obj.mana_cost)
                    // CR 601.2b + CR 601.2c: some X the caster can announce must
                    // leave legal targets. The preview announces no optional
                    // cost, so it can't rule out a paid declaration.
                    && (declaration == SpellTargetDeclaration::Paid
                        || x_before_targets_announceable(origin_state, player, object_id))))
    };
    match declaration {"""),
("""            if additional_cost_instead_spell_has_legal_targets(state, &ability_def, obj.id, player)
            {
                return true;
            }
            chosen_x_fallback(&resolved)""","""            // CR 601.2c + CR 601.2h: the paid-cost targets are reachable only
            // when the cast can declare that cost; one it can't pay is never
            // offered, and the spell is then cast with its unpaid targets.
            if additional_cost_instead_spell_has_legal_targets(state, &ability_def, obj.id, player)
                && prepare_spell_cast(origin_state, player, object_id).is_ok_and(|prepared| {
                    casting_costs::paid_instead_additional_cost_declarable(
                        origin_state,
                        player,
                        prepared_declaration_pending(&prepared, player),
                    )
                })
            {
                return true;
            }
            chosen_x_fallback(&resolved)"""),
])
f(G+'casting_costs.rs',lambda o,t:o+'}\n\n'+t,[
("            next_offerable_kicker_option(&mut scratch, player, &mut pending),\n","""            next_offerable_kicker_option(
                &mut scratch,
                player,
                &mut pending,
                KickerOfferContext::PaymentProbe,
            ),
"""),
])
f(G+'engine.rs',lambda o,t:t)
p=G+'effects/deal_damage.rs'; s=open(p).read()
a="""            DamageSource::TriggeringSource
            | DamageSource::EventTarget
            | DamageSource::Referent { .. },
        ) => single_damage_source"""; assert s.count(a)==1
open(p,'w').write(s.replace(a,a.replace("EventTarget\n","EventTarget\n            | DamageSource::BlockedAttacker\n")))

R = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/'
C = R + 'ai_support/candidates.rs'
c = open(C).read()
def once(old, new):
    global c
    assert c.count(old) == 1, (c.count(old), old[:120])
    c = c.replace(old, new)
once("""            let selections = mana_source_selections
                .get_or_init(|| mana_sources::activatable_mana_source_selections(state, player));
            if let Some(payment_mode) = casting::castable_spell_payment_mode_with_probe(
                state, player, object_id, selections, probe,
            ) {
""", """            let selections = || {
                mana_source_selections
                    .get_or_init(|| mana_sources::activatable_mana_source_selections(state, player))
                    .as_slice()
            };
            if let Some(payment_mode) = casting::castable_spell_payment_mode_with_probe(
                state, player, object_id, selections, probe,
            ) {
""")
once("""/// Priority enumeration asks many off-zone keyword questions of one unchanged
/// state, so it runs inside an off-zone keyword scope and shares one gather.
""", """/// Priority enumeration asks many off-zone keyword questions of one unchanged
/// state, so it runs inside an off-zone keyword scope and shares one gather.
/// It also asks whether each card in hand can be paid for, so those payments
/// share one preview of the mana sources.
""")
once("""        WaitingFor::Priority { player } => {
            crate::game::off_zone_characteristics::with_off_zone_keyword_scope(state, || {
                // CR 805.5a""", """        WaitingFor::Priority { player } => {
            let list = || {
                // CR 805.5a""")
i = c.index("            let list = || {\n                // CR 805.5a")
j = c.index("""                    priority_actions_with_probe(state, *player, probe)
                }
            })
        }
""", i)
c = c[:j] + """                    priority_actions_with_probe(state, *player, probe)
                }
            };
            crate::game::off_zone_characteristics::with_off_zone_keyword_scope(state, || {
                casting::with_payment_previews(state, list)
            })
        }
""" + c[j+len("""                    priority_actions_with_probe(state, *player, probe)
                }
            })
        }
"""):]
open(C, 'w').write(c)
P = R + 'game/casting.rs'
s = open(P).read()
old = """                object_id,
                &mana_source_selections,
                None,
            )?;
            Some(PriorityCastSpellAnnouncement::new("""
assert s.count(old) == 1
s = s.replace(old, """                object_id,
                || &mana_source_selections,
                None,
            )?;
            Some(PriorityCastSpellAnnouncement::new(""")
open(P, 'w').write(s)

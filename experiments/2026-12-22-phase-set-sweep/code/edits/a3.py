p='crates/engine/tests/integration/dilemma_real_cards.rs'
s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,a[:70]; s=s.replace(a,b)
a=s.index("/// Open-defect witness for `jett reno"); b=s.index("#[test]",a)
s=s[:a]+'''/// CR 608.2h and the card's 2026-10-07 ruling ("If she's not on the battlefield
/// at that time, use her power as she last existed on the battlefield"): P0
/// attacks with the printed 1/2 Jett so her tap trigger is on the stack, casts
/// Giant Growth on her (+3/+3, now power 4), then returns her to hand with
/// Unsummon, and finally lets the trigger resolve. Her last battlefield power was
/// 4, so P0 draws and doesn't surveil.
'''+s[b:]
r('fn jett_reno_leaving_after_a_pump_resolves_to_one_outcome','fn jett_reno_leaving_after_a_pump_draws_for_her_last_known_power')
a=s.index("    // CR 608.2h: Jett's power as she last"); b=s.index("}\n",s.index('"the trigger resolved to exactly one outcome',a))
s=s[:a]+'''    assert_eq!(surveils, vec![], "the draw replaces the surveil");
    assert_eq!(
        hand_len(&runner, P0),
        hand_before + 1,
        "her last known power (4) selects the draw"
    );
'''+s[b:]
open(p,'w').write(s)

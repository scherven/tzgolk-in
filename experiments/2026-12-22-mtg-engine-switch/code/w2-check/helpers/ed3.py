p='my/src/bend.rs'; s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
r("            candidates = (0..pick(&[2, 3, 8, 20, 70, 260], rng)).map(|_| of(action(&ids, &solid, rng))).collect();",
"""            candidates = (0..pick(&[2, 3, 8, 20, 70, 260], rng)).map(|_| of(action(&ids, &solid, rng))).collect();
            if matches!(s.waiting_for, WaitingFor::AssignBlockerDamage { .. }) {
                // An attacker's damage isn't split at that question.
                candidates.retain(|c| !matches!(c.action, GameAction::AssignCombatDamage { .. }));
            }""")
open(p,'w').write(s)

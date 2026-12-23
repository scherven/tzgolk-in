p='my/src/bend.rs'; s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
r("2 | 3 => o.set_toughness(rng.gen_bool(0.9).then","2 | 3 => o.set_toughness((stays || rng.gen_bool(0.9)).then")
r("/// Changes one thing about a card. `stays`: it is asked about or attacks, so it must\n/// stay a creature of its controller on the battlefield.","/// Changes one thing about a card. `stays`: it is asked about, attacks or is dealt damage,\n/// so it must stay a creature of its controller on the battlefield.")
r("            stay.extend(valid_block_targets.values().flatten());\n        }\n","            stay.extend(valid_block_targets.values().flatten());\n        }\n        WaitingFor::AssignCombatDamage { blockers, .. } => stay.extend(blockers.iter().map(|b| b.blocker_id)),\n")
open(p,'w').write(s)

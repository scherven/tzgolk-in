import re
H=re.compile(r'<<<<<<< HEAD\n(.*?)=======\n(.*?)>>>>>>> tzgolk/fix-khm\n',re.S)
G='crates/engine/src/game/'
def f(p,fn,n):
    s=open(p).read(); s,c=H.subn(lambda m:fn(m[1],m[2]),s); assert c==n and '<<<<<<<' not in s,(p,c); open(p,'w').write(s)
both=lambda o,t:o+t
f(G+'ability_rw.rs',both,1); f(G+'casting.rs',both,1); f(G+'layers.rs',both,1); f(G+'period_confirm.rs',both,1)
f(G+'ability_scan.rs',lambda o,t:o+'        | QuantityRef::EventContextDamageExcess\n',1)
f(G+'effects/deal_damage.rs',lambda o,t:o,1)   # the division forecast no longer lists damage sources
f('crates/phase-ast/src/types/ability.rs',both,4)
f('crates/phase-parser/src/parser/oracle_trigger_tests.rs',lambda o,t:o+'}\n\n'+t,1)
f(G+'triggers.rs',lambda o,t:o+t if 'LifeGained' in o else t+'    }\n'+o,2)

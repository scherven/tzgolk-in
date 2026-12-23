import re
p='/private/tmp/claude-501/s/891920145250/scratchpad/chkW1/tree/mtg/aky/tests/'
L=open(p+'boards.rs').read().split('\n')
# 1-based: 41..387 move (Cards .. end of Both)
mv=L[40:387]; rest=L[:40]+L[388:]
t='\n'.join(mv)
t=t.replace('\nstruct Cards {','\npub struct Cards {').replace('\nstruct Both {','\npub struct Both {').replace('\nenum Stop {','\npub enum Stop {')
t=re.sub(r'^fn ','pub fn ',t,flags=re.M); t=re.sub(r'^    fn ','    pub fn ',t,flags=re.M)
t=re.sub(r'^    (creatures|auras|equipment|others|all|p|there|here|lands|tapped): (?=[A-Z u])',r'    pub \1: ',t,flags=re.M)
if t.startswith('/// The format'): t=t.replace('struct Cards {','pub struct Cards {',1) if 'pub struct Cards' not in t else t
open('/private/tmp/claude-501/s/891920145250/scratchpad/chkW1/moved.rs','w').write(t)
open('/private/tmp/claude-501/s/891920145250/scratchpad/chkW1/rest.rs','w').write('\n'.join(rest))

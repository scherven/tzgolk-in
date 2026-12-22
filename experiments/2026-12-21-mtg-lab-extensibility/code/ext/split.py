# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/split.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Split the loss of the carried net into its parts (paired by deal, bootstrap over deals)."""
import json,os,glob,numpy as np
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'
exec(open(E+'results.py').read().split("R={os.path")[0])
names=('fdn-c08','fdn-c08-forget-mean','fdn-c08-notext','fdn-c08-blind','dsk-c08-mean','dsk-c08-zero','dsk-c08-blind')
g={n:games(n) for n in names}
F=sorted(set.intersection(*[set(g[n]) for n in g if n[0]=='f'])); D=sorted(set.intersection(*[set(g[n]) for n in g if n[0]=='d']))
A={n:np.array([g[n][i] for i in (F if n[0]=='f' else D)]) for n in names}
m=lambda n,i:A[n][i].mean()
parts={'gap at home minus away':lambda f,d:m('fdn-c08',f)-m('dsk-c08-mean',d),
 'gap of the net that knows no cards':lambda f,d:m('fdn-c08-blind',f)-m('dsk-c08-blind',d),
 'missing rows (FDN)':lambda f,d:m('fdn-c08',f)-m('fdn-c08-forget-mean',f),
 'text worth less on DSK':lambda f,d:m('fdn-c08-forget-mean',f)-m('fdn-c08-blind',f)-m('dsk-c08-mean',d)+m('dsk-c08-blind',d),
 'share of the edge kept':lambda f,d:(m('dsk-c08-mean',d)-.5)/(m('fdn-c08',f)-.5),
 'share of the carried edge without card knowledge':lambda f,d:(m('dsk-c08-blind',d)-.5)/(m('dsk-c08-mean',d)-.5),
 'share of the home edge without card knowledge':lambda f,d:(m('fdn-c08-blind',f)-.5)/(m('fdn-c08',f)-.5)}
rng=np.random.default_rng(1); I=[(rng.integers(0,len(F),len(F)),rng.integers(0,len(D),len(D))) for _ in range(4000)]
print(len(F),'and',len(D),'deals')
for k,f in parts.items(): lo,hi=np.percentile([f(a,b) for a,b in I],[2.5,97.5]); print('%-50s %+.3f [%+.3f, %+.3f]'%(k,f(np.arange(len(F)),np.arange(len(D))),lo,hi))

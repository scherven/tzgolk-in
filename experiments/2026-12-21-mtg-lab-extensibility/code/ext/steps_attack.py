# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/steps_attack.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Attack declarations in the stepwise combat: how many of the creatures that could attack were sent (3 or more could)."""
import json, sys, numpy as np
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from pathlib import Path
from shards import load_iteration
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'
spec=json.load(open(E+'steps/spec.json'))
for net in sys.argv[1:]:
    b=load_iteration(Path(E+'steps/'+net),spec); n=len(b['act']); start=np.concatenate([[0],np.cumsum(b['nlegal'])[:-1]])
    F=b['afeat'][:,72:].astype(int); c=F[start+b['act']]; k=b['kind']
    if net==sys.argv[1]: print({x:(v.shape if hasattr(v,'shape') else v) for x,v in b.items()})
    for ki,nm in ((1,'attack'),(2,'block')):
        out=[]; i=0
        while i<n:
            if k[i]!=ki: i+=1; continue
            j=i; left=F[start[i],13]
            while j+1<n and k[j+1]==ki and F[start[j+1],13]<F[start[j],13]: j+=1
            asked=left+1; out.append((asked,c[j,12],j-i+1)); i=j+1
        o=np.array(out); s=o[o[:,0]>=3]; m=len(s)
        f=lambda x:'%.3f ±%.3f'%(x.mean(),1.96*x.std()/len(x)**.5)
        print(net,nm,'declarations with 3+ creatures asked: %d; nobody %s, one %s, some %s, all %s; ended early (creatures not asked) %.2f'%(m,f(s[:,1]==0),f(s[:,1]==1),f((s[:,1]>1)&(s[:,1]<s[:,0])),f(s[:,1]>=s[:,0]),(s[:,2]<s[:,0]).mean()))

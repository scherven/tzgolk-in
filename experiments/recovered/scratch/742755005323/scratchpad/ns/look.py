import sys, json
from pathlib import Path
import numpy as np
R=Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in')
sys.path.insert(0,str(R/'selfplay/train'))
from shards import load_iteration
spec=json.loads((R/'mtg/data.nosync/lab/sp-c08/spec.json').read_text())
b=load_iteration(R/'mtg/data.nosync/lab/sp-c08/c000',spec)
N=len(b['act']); print('records',N,'games',b['n_games'])
for k in ('nsp','nhsp','nlegal'):
    print(k,'mean',b[k].mean(),'pct',np.percentile(b[k],[1,25,50,75,95,99,99.9,100]))
print('kinds',np.bincount(b['kind'],minlength=5)/N)
o=b['obs']; print('cols never nonzero',(o.max(0)==0).sum(), np.flatnonzero(o.max(0)==0)[:80])
s=b['score_rel']; print('scores',np.unique(s[:,0],return_counts=True))
g=np.bincount(b['game']); print('records per game',np.percentile(g,[0,5,25,50,75,95,100]))
t=o[:,0]; print('turn',np.percentile(t,[1,25,50,75,95,99,100]))
slots=np.bincount(b['sp']%14,minlength=14)/N; print('ids per slot',slots.round(2))
print('distinct ids used',len(np.unique(b['sp'])),'cards',len(np.unique(b['sp']//14)))
print('logp mean',b['logp'].mean(), 'first record turn dist',np.unique(t[np.r_[0,np.flatnonzero(np.diff(b['game']))+1]],return_counts=True))

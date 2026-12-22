"""How often are two legal moves the same thing to the net? (identical action features; both on list-order ids or same id)"""
import sys, json
from pathlib import Path
import numpy as np
R=Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in')
sys.path.insert(0,str(R/'selfplay/train'))
from shards import load_iteration, Ragged
spec=json.loads((R/'mtg/data.nosync/lab/sp-c08/spec.json').read_text())
KIND=spec['kind_names']
G=['pass','land','cast','activate','attack','block','target','select','keep','mull','mana','cancel','option','other']
from collections import Counter, defaultdict
tot=Counter(); al=Counter(); al_h=Counter(); chosen=Counter(); pair=Counter(); nleg=defaultdict(list)
grp=Counter(); sizes=Counter()
for c in range(4):
    b=load_iteration(R/f'mtg/data.nosync/lab/sp-c08/c{c:03d}',spec)
    off=np.r_[0,np.cumsum(b['nlegal'])]
    af=b['afeat'].copy(); idx=af[:,70].copy(); heur=af[:,66].copy()
    a2=af.copy(); a2[:,70]=0; a2[:,71]=0       # without list position
    a3=a2.copy(); a3[:,66]=0                    # also without the heuristic's score
    leg=b['legal']; sem=leg>=64
    h2=np.array([hash(x.tobytes()) for x in a2]); h3=np.array([hash(x.tobytes()) for x in a3])
    for i in range(len(b['act'])):
        s,e=off[i],off[i+1]; k=KIND[b['kind'][i]]
        tot[k]+=1; nleg[k].append(e-s)
        # same features; one may carry a semantic (card) id, which another copy of the card could not get
        u3=len(set(h3[s:e])); u2=len(set(h2[s:e]))
        if u3<e-s: al_h[k]+=1
        if u2<e-s: al[k]+=1
        j=s+b['act'][i]
        if (h3[s:e]==h3[j]).sum()>1: chosen[k]+=1
        for g in np.flatnonzero(af[s:e,:14].any(0)): grp[(k,G[g])]+=1
n=sum(tot.values())
print('decisions',n)
print(f"{'kind':10s} {'share':>6s} {'legal':>6s}  same features (heuristic score, position ignored)   same incl. heuristic score   chosen move has a twin")
for k in KIND:
    print(f"{k:10s} {tot[k]/n:6.3f} {np.mean(nleg[k]):6.2f}  {al_h[k]/tot[k]:.3f}   {al[k]/tot[k]:.3f}   {chosen[k]/tot[k]:.3f}")
print('all', sum(al_h.values())/n, sum(al.values())/n, sum(chosen.values())/n)

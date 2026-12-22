"""What are the twins? Break down by action group; c08's probability on twin groups; and the size of twin groups for blocks."""
import sys, json
from pathlib import Path
import numpy as np
from collections import Counter, defaultdict
R=Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in')
sys.path.insert(0,str(R/'selfplay/train'))
from shards import load_iteration
spec=json.loads((R/'mtg/data.nosync/lab/sp-c08/spec.json').read_text())
KIND=spec['kind_names']; G=['pass','land','cast','activate','attack','block','target','select','keep','mull','mana','cancel','option','other']
tw=Counter(); n=Counter(); ex=defaultdict(Counter); semtw=Counter()
for c in range(3):
    b=load_iteration(R/f'mtg/data.nosync/lab/sp-c08/c{c:03d}',spec)
    off=np.r_[0,np.cumsum(b['nlegal'])]; af=b['afeat'].copy(); af[:,70]=0; af[:,71]=0; af[:,66]=0
    leg=b['legal']; card=(leg.astype(int)-64)//8
    for i in range(len(b['act'])):
        s,e=off[i],off[i+1]; k=KIND[b['kind'][i]]; n[k]+=1
        d=defaultdict(list)
        for j in range(s,e): d[af[j].tobytes()].append(j)
        for key,js in d.items():
            if len(js)>1:
                g=G[int(np.argmax(af[js[0],:14]))]; tw[(k,g)]+=1
                # twins whose ids name different cards are told apart by the id head
                ids=[leg[j] for j in js]; nsem=sum(x>=64 for x in ids)
                ex[(k,g)][(len(js),nsem)]+=1
for (k,g),v in tw.most_common(20):
    print(f"{k:9s} {g:9s} {v:7d} groups in {n[k]} decisions; (size, with a card id): {ex[(k,g)].most_common(6)}")

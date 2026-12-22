# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/blind_shards.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""In c08's recorded FDN self-play: decisions where two options are the same to the net except for their
place in the list and the heuristic's score, and which of them it takes. usage: blind_shards.py CHUNKS"""
import sys,json,collections,numpy as np
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from pathlib import Path
import shards
R=Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/sp-c08'); spec=json.load(open(R/'spec.json'))
keep=[k for k in range(72) if k not in (66,70)]
kinds=spec['kind_names']; dec=collections.Counter(); same=collections.Counter(); inside=collections.Counter(); top=collections.Counter(); chance=collections.Counter(); games=0; pg=collections.defaultdict(collections.Counter)
sizes=collections.Counter(); grp=collections.Counter()
for c in range(int(sys.argv[1])):
    for s in sorted((R/f'c{c:03d}').glob('s[0-9]*')):
        b=shards.load_shard(s,spec); ends=np.cumsum(b['nlegal']); off=ends-b['nlegal']; games+=len(b['gn'])
        for i in range(len(b['act'])):
            f=b['afeat'][off[i]:ends[i]]; k=kinds[b['kind'][i]]; dec[k]+=1
            key=[r.tobytes() for r in f[:,keep]]
            n=collections.Counter(key)
            if max(n.values())<2: continue
            # only groups whose options the heuristic scores differently, so they are really different
            g=collections.defaultdict(list)
            for j,q in enumerate(key): g[q].append(j)
            real=[v for v in g.values() if len(v)>1 and len({int(f[j,66]) for j in v})>1]
            if not real: continue
            same[k]+=1; pg[k][(c,s.name,int(b['game'][i]))]+=1
            what='sets of cards' if f[real[0][0],7] and f[real[0][0],56]>1 else ['pass','land','cast','ability','attack','block','target','select','keep','mull','mana','cancel','mode','other','?','?'][int(np.argmax(f[real[0][0],:16]))]
            grp[k,what]+=1
            a=int(b['act'][i])
            for v in real:
                if a in v:
                    inside[k]+=1; sc=f[v,66].astype(int); top[k]+=f[a,66]==sc.max(); chance[k]+=(sc==sc.max()).mean()
print('games',games,'decisions',sum(dec.values()),dict(dec))
for k in same:
    x=np.zeros(games); v=np.array(list(pg[k].values()),float); x[:len(v)]=v
    p=top[k]/max(inside[k],1); print(f"{k:9s} decisions with look-alikes: {same[k]} = {same[k]/dec[k]:.3f} of them, {100*x.mean():.0f} ±{196*x.std()/games**.5:.0f} per 100 games; games with one {(x>0).mean():.3f}; pick inside a look-alike group {inside[k]}, of these the heuristic's best of the group {p:.3f} ±{1.96*(p*(1-p)/max(inside[k],1))**.5:.3f} (a blind pick would give {chance[k]/max(inside[k],1):.3f})")
print(dict(grp))

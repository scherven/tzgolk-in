# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/overlap.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How much of an unseen set's rules text do K training sets already cover?"""
import json, os, random, numpy as np, scipy.sparse as sp
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; P='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data/draft-pools.json'
date={c['code']:c['date'] for c in json.load(open(E+'coverage.json'))}
T={f[:-4]:sp.load_npz(E+'tables/'+f) for f in sorted(os.listdir(E+'tables')) if f.endswith('.npz')}
pools={k.upper():{c['name'] for s in v['sheets'].values() for c in s['cards']} for k,v in json.load(open(P)).items()}
B={"Plains","Island","Swamp","Mountain","Forest"}
TOK=slice(40+256,5382)       # the listed tokens only (after 40 features and 256 hash buckets)
seen={c:np.asarray((t[:,TOK]!=0).sum(0)).ravel() for c,t in T.items()}
def cover(held,train):
    n=sum(seen[c] for c in train); t=(T[held][:,TOK]!=0).astype(np.float32); m=np.asarray(t.sum(1)).ravel(); keep=m>0
    r=[]
    for least in (1,5,20):
        ok=np.asarray(t@(n>=least).astype(np.float32)).ravel(); r.append(((ok[keep]/m[keep]).mean(), (ok[keep]>=m[keep]-1e-6).mean()))
    names=pools[held]-B; have=set().union(*[pools[c] for c in train]); return r,len(names&have)/len(names)
rng=random.Random(1); all_=[c for c in T]
print('sets with tables',len(T))
for held in ('DSK','KTK','M10','KHM','ISD','BLB'):
    print(held)
    others=[c for c in all_ if c not in (held,'FDN')]
    for K in (1,2,4,8,16,32,60):
        rows=[]
        for d in range(1 if K==1 else 8):
            tr=['FDN']+rng.sample(others,min(K-1,len(others))); r,s=cover(held,tr); rows.append([r[0][0],r[0][1],r[1][0],r[2][0],s])
        m=np.mean(rows,0); print('  K=%2d  tokens seen %.3f  in 5+ cards %.3f  in 20+ cards %.3f   cards with every token seen %.3f   same card %.3f'%(K,m[0],m[2],m[3],m[1],m[4]))

# Recovered verbatim from /private/tmp/claude-501/s/619014157578/scratchpad/rlcheck.py (via experiments/recovered/scratch) (uncommitted scratch); copied into this record 2026-12-21.
import json,numpy as np
S='/private/tmp/claude-501/s/619014157578/scratchpad/'
H='data.nosync/human/'
D=json.load(open(H+'fdn-deck-model.json')); M=D['model']
cards=json.load(open(H+'fdn-cards.json'))
field=np.array([v['s'] for v in D['decks'].values()])
def s(deck):
    m=0; t=0
    for c in deck:
        info=cards.get(c,{})
        if info.get('basic'): t+=M['weights']['#lands']; continue
        t+=M['weights'].get(c,0)
        if not info.get('land'): m|=info.get('colors',0)
    k=bin(m).count('1'); return t+M['colors'][str(min(k,5))], k, t
print('human field s: mean %.3f  p90 %.3f  p99 %.3f'%(field.mean(),np.quantile(field,.9),np.quantile(field,.99)))
for i in ['00000','00100','01000','02131']:
    rows=[json.loads(l) for l in open(S+f'st{i}.jsonl')]
    ss=[];ks=[];cp=[];sc=[]
    for r in rows:
        for st in r['game']['seats']:
            a,k,t=s(st['deck']); ss.append(a);ks.append(k);cp.append(t);sc.append(st['score'])
    ss=np.array(ss);ks=np.array(ks);cp=np.array(cp)
    print(f'i{i}: seats {len(ss)} s mean {ss.mean():+.3f} (cards {cp.mean():+.3f}) | above human p90 {np.mean(ss>np.quantile(field,.9)):.2f} | colours 1:{np.mean(ks==1):.2f} 2:{np.mean(ks==2):.2f} 3+:{np.mean(ks>=3):.2f} | S vs field {np.mean([np.mean(1/(1+np.exp(-(x-field)))) for x in ss[:400]]):.3f} | seat score mean {np.mean(sc):.3f}')
    for k in (1,2):
        mk=ks==k
        if mk.any(): print(f'     {k}c: s {ss[mk].mean():+.3f} cards-only {cp[mk].mean():+.3f}')

# Recovered verbatim from /private/tmp/claude-501/s/619014157578/scratchpad/v2check.py (via experiments/recovered/scratch) (uncommitted scratch); copied into this record 2026-12-21.
import json,numpy as np,sys
S='/private/tmp/claude-501/s/619014157578/scratchpad/'
D=json.load(open('data.nosync/human/fdn-deck-model.v2.json')); M=D['model']
cards=json.load(open(S+'cards-new.json'))
field=np.array([v['s'] for v in D['decks'].values()]); sup=M['support']
B=("Plains","Island","Swamp","Mountain","Forest")
def feats(deck):
    c={'creatures':0,'cheap':0,'expensive':0,'lands':0}; m=0; w=0
    for n in deck:
        i=cards.get(n,{})
        if n in B: c['lands']+=1; continue
        w+=M['weights'].get(n,0)
        if i.get('land'): c['lands']+=1; continue
        m|=i['colors']; c['creatures']+=i['creature']; c['cheap']+=i['mv']<=2; c['expensive']+=i['mv']>=5
    k=bin(m).count('1'); s=w+M['colors'][str(k)]
    for g in M['shape']: s+=g['w'][int(np.searchsorted(g['upper'],c[g['feature']],side='left'))]
    return s,c,k
def S_(s): return np.mean(1/(1+np.exp(-(s-field))))
for tag in ['00000','02131']:
    old=[json.loads(l) for l in open(S+f'st{tag}.jsonl')]; new=[json.loads(l) for l in open(S+f'v2st{tag}.jsonl')]
    err=[];inside=0;cs=[];ks=[];newS=[];oldfeat=[]
    for r in new:
        for st in r['game']['seats']:
            deck=st['deck']+['Plains']*(40-len(st['deck']))
            s,c,k=feats(deck); ok=all(sup[f][0]<=c[f]<=sup[f][1] for f in ('creatures','cheap','expensive'))
            inside+=ok; cs.append(c); ks.append(k); newS.append(st['score'])
            if ok: err.append(abs(S_(s)-st['score']))
    for r in old:
        for st in r['game']['seats']:
            s,c,k=feats(st['deck']+['Plains']*(40-len(st['deck']))); oldfeat.append(c)
    n=len(newS)
    print(f'i{tag}: v2 S* mean {np.mean(newS):.3f} | in support {inside/n:.2f} | python/Rust max |dS| {max(err):.2e} | mono {np.mean(np.array(ks)==1):.2f}')
    for f in ('creatures','cheap','expensive','lands'):
        print(f'   {f}: old-builder mean {np.mean([c[f] for c in oldfeat]):.1f} (outside support {np.mean([not(sup[f][0]<=c[f]<=sup[f][1]) for c in oldfeat]):.2f}) -> v2 {np.mean([c[f] for c in cs]):.1f}')
new=[json.loads(l) for l in open(S+'v2st02131.jsonl')]
rows=[]
for r in new:
    for st in r['game']['seats']:
        deck=st['deck']+['Plains']*(40-len(st['deck'])); s,c,k=feats(deck); rows.append((abs(S_(s)-st['score']),S_(s),st['score'],len(st['deck']),c,k,st['deck']))
rows.sort(key=lambda x:-x[0])
for r in rows[:3]: print(r[:6]); print(sorted(r[6]))
print(np.mean([r[0] for r in rows]), np.mean([r[0]<1e-3 for r in rows]))
full=[r for r in rows if r[3]-sum(1 for x in r[6] if cards.get(x,{}).get('land'))>=23]
print('full decks',len(full),'/',len(rows),'max |dS| on full decks %.2e'%max(r[0] for r in full))
full.sort(key=lambda r:-r[0])
for r in full[:2]: print(r[:6], sorted(r[6]))
print(np.mean([r[0]>1e-3 for r in full]))
ins=[r for r in full if all(sup[f][0]<=r[4][f]<=sup[f][1] for f in ('creatures','cheap','expensive'))]
print('full & in support',len(ins),'max |dS| %.2e'%max(r[0] for r in ins))

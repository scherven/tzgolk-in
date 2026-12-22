# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/split_share.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
import json
P='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
pools=json.load(open(P+'data/draft-pools.json')); out=[]
for code,p in pools.items():
    sh={}
    for sn,s in p['sheets'].items():
        t=sum(c['weight'] for c in s['cards']); sh[sn]=sum(c['weight'] for c in s['cards'] if ' // ' in c['name'])/t if t else 0
    g=n=0
    for v in p['pack_variants']:
        for c in v['contents']:
            tw=sum(x['weight'] for x in c['choices'])
            g+=v['weight']*c['count']*sum(x['weight']/tw*sh[x['sheet']] for x in c['choices']); n+=v['weight']*c['count']
    if g: out.append((g/n,code.upper(),sum(' // ' in c['name'] for c in {c['name']:c for s in p['sheets'].values() for c in s['cards']}.values())))
out.sort(reverse=True); print(len(out),'sets; share of pack slots:',[(c,round(x,3),n) for x,c,n in out[:16]]); 
d={c:(round(x,3),n) for x,c,n in out}; print({k:d.get(k) for k in ('DSK','ISD','WOE','ELD','ZNR','MID','VOW','NEO','KHM','XLN','SOI','AKH','RTR','CHK','MKM')}); print('sets above 5%:',sum(x>.05 for x,_,_ in out))
names={c['name'] for p in pools.values() for s in p['sheets'].values() for c in s['cards'] if ' // ' in c['name']}
print('distinct two-part names',len(names))

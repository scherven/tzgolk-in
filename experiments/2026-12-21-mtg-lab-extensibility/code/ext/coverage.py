# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/coverage.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Supported share of every set in the draft pools, by the same rule as mtg/room/src/format.rs."""
import json, collections, sys
P='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
cov=json.load(open(P+'phase.nosync/client/public/coverage-data.json'))
S={}
for r in cov['cards']:
    for f in r['card_name'].split(' // '): S.setdefault(f,r['supported'])
    S[r['card_name']]=r['supported']
def ok(n): return S.get(n, S.get(n.split(' // ')[0], False))
pools=json.load(open(P+'data/draft-pools.json'))
rows=[]; union=set(); usup=set()
for code,p in pools.items():
    basics=set(p.get('basic_lands',[]))
    names=set(); bad=set(); empty=[]
    share={}
    for sn,sh in p['sheets'].items():
        good=0; tot=0
        for c in sh['cards']:
            names.add(c['name']); tot+=c['weight']
            if c['name'] in basics or ok(c['name']): good+=c['weight']
            else: bad.add(c['name'])
        share[sn]=good/tot if tot else 1
        if good==0: empty.append(sn)
    # share of card slots in an average pack that hold a supported card
    w=0; g=0; n=0; sizes=set()
    for v in p['pack_variants']:
        k=0
        for c in v['contents']:
            tw=sum(x['weight'] for x in c['choices'])
            for x in c['choices']:
                g+=v['weight']*c['count']*x['weight']/tw*share[x['sheet']]
            k+=c['count']
        sizes.add(k); n+=v['weight']*k
    union|=names; usup|={x for x in names if ok(x) or x in basics}
    rows.append(dict(code=code.upper(),name=p['name'],date=p['release_date'],cards=len(names),missing=len(bad),share=1-len(bad)/len(names),pack=g/n,split=sum(' // ' in x for x in names),empty=empty,sizes=sorted(sizes)))
json.dump(rows,open('/private/tmp/claude-501/s/742755005323/scratchpad/ext/coverage.json','w'))
print('sets',len(rows),'union of names',len(union),'supported',len(usup))
runs=[r for r in rows if not r['empty'] and len(r['sizes'])==1]
print('load without error:',len(runs),' empty sheet:',[(r['code'],r['empty']) for r in rows if r['empty']][:40],' unequal packs:',[(r['code'],r['sizes']) for r in rows if len(r['sizes'])>1][:20])
for t in (.99,.97,.95,.9,.85): print('pack share >=',t,':',sum(r['pack']>=t for r in runs))
print('sets with "A // B" cards:',sum(r['split']>0 for r in rows), 'sum',sum(r['split'] for r in rows))
for r in sorted(rows,key=lambda r:-r['pack'])[:400]:
    if r['code'] in ('FDN','DSK','KHM','KTK','M10','M11','ISD','RTR','ROE','BLB','WOE','MKM','OTJ','LTR','ONE','BRO','DMU','SNC','NEO','VOW','MID','AFR','STX','ZNR','IKO','THB','ELD','WAR','DOM','LEA','LEB','2ED','ICE','MIR','TMP','USG','INV','ODY','ONS','MRD','CHK','RAV','TSP','LRW','ALA','ZEN','SOM','GTC','THS','BFZ','SOI','KLD','AKH','XLN','DFT','TDM','FIN','EOE','VMA','MH1','MH2','MH3'):
        print(r['code'],r['date'],r['cards'],'missing',r['missing'],'share %.3f pack %.3f'%(r['share'],r['pack']),'split',r['split'],'EMPTY' if r['empty'] else '',r['sizes'])

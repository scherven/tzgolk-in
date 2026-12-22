# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/phase_free2.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""phase:hard's recorded games: attacks and blocks outside the list, per game, with intervals; and the decisions with a choice."""
import json,collections,numpy as np
R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/heur-lab/'
for name,f in (('FDN','sp/sp-phase.jsonl'),('DSK','r3/sp-dsk-phase.jsonl'),('KTK','r3/sp-ktk-phase.jsonl')):
    rows=[]; sel=collections.Counter(); seat=[]
    for line in open(R+f):
        r=json.loads(line)
        for m in r['matches']:
            for g in m['games']:
                c=collections.Counter()
                for x in g['decisions']:
                    a=x['c']
                    if isinstance(a,int): continue
                    if a['type']=='DeclareAttackers': c['attack']+=1
                    elif a['type']=='DeclareBlockers':
                        by=collections.Counter(y[1] for y in a['data']['assignments']); most=max(by.values(),default=0)
                        c['block']+=1; c['gang' if most>1 else 'several']+=1
                    elif a['type']=='SelectCards': c['select']+=1; sel[len(a['data']['cards'])]+=1
                    else: c['other '+a['type']]+=1
                c['combat']=c['attack']+c['block']
                rows.append(c)
    n=len(rows); print(name,n,'games')
    for k in ('attack','block','several','gang','combat','select'):
        y=np.array([p[k] for p in rows],float); print('  %-8s per 100 games %6.1f ±%.1f   games with one %.3f ±%.3f'%(k,100*y.mean(),196*y.std(ddof=1)/n**.5,(y>0).mean(),1.96*((y>0).mean()*(1-(y>0).mean())/n)**.5))
    print('   sizes of the card sets outside the list (another order of a listed set):',dict(sel),{k for c in rows for k in c if k.startswith('other')},flush=True)

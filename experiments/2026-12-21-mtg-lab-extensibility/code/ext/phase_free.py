# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/phase_free.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""phase:hard's recorded games: how often did it choose something our agents are never offered?"""
import json,collections,sys,numpy as np
for name,f in (('FDN','sp/sp-phase.jsonl'),('DSK','r3/sp-dsk-phase.jsonl'),('KTK','r3/sp-ktk-phase.jsonl')):
    kinds=collections.Counter(); per=[]; sizes=collections.Counter(); att=collections.Counter(); blk=collections.Counter(); first=None; dec=0
    for line in open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/heur-lab/'+f):
        r=json.loads(line)
        for m in r['matches']:
            for g in m['games']:
                c=collections.Counter()
                for x in g['decisions']:
                    dec+=1
                    a=x['c']
                    if isinstance(a,int): continue
                    if first is None: first=json.dumps(a)[:400]
                    k=a.get('type') or next(iter(a)); c[k]+=1
                    d=a.get('data') or a.get(k) or a
                    if k=='DeclareAttackers': att[len(d['attacks'])]+=1
                    if k=='DeclareBlockers':
                        by=collections.Counter(y[1] for y in d['assignments']); blk['gang' if max(by.values(),default=0)>1 else 'several single blocks']+=1
                kinds.update(c); per.append(c)
    n=len(per); print(name,n,'games',dec,'decisions; first:',first)
    for k,v in kinds.most_common():
        y=np.array([p[k] for p in per],float); print('  ',k,v,'per 100 games %.1f ±%.1f'%(100*y.mean(),196*y.std(ddof=1)/n**.5),'games with %.3f'%(y>0).mean())
    print('   attackers in those attacks',sorted(att.items())[:12],' blocks',dict(blk),flush=True)

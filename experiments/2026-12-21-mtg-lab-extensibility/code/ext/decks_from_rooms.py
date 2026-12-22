# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/decks_from_rooms.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""First N rooms of an event file -> {"deck": [...]} lines + a few facts about the decks."""
import collections, itertools, json, sys
f, out, n, fmt = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'
info=json.load(open(E+f'cards-{fmt}.json'))
B={"Plains","Island","Swamp","Mountain","Forest"}
k=0; lands=collections.Counter(); cols=collections.Counter(); split=0; cards=0; nonb=0; cre=0; mv=0; sp=0
with open(f) as h, open(out+'.tmp','w') as o:
    for line in itertools.islice(h,n):
        r=json.loads(line)
        for d in r['decks']:
            o.write(json.dumps({"deck":d})+"\n"); k+=1
            nl=[c for c in d if not info.get(c,{}).get('land')]
            lands[len(d)-len(nl)]+=1; nonb+=sum(1 for c in d if info.get(c,{}).get('land') and c not in B)
            split+=sum(' // ' in c for c in d); cards+=len(d); sp+=len(nl)
            cre+=sum(info[c]['creature'] for c in nl if c in info); mv+=sum(info[c]['mv'] for c in nl if c in info)
            m=0
            for c in nl: m|=info.get(c,{}).get('colors',0)
            cols[bin(m).count('1')]+=1
import os; os.replace(out+'.tmp',out)
print(fmt,'decks',k,'lands',lands.most_common(4),'nonbasic lands/deck %.2f'%(nonb/k),'"A // B" cards per deck %.2f'%(split/k),'creatures %.1f mean mv %.2f'%(cre/k,mv/sp),'colours',dict(cols))

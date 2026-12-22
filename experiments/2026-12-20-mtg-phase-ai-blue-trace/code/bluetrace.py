# Copied verbatim from the session scratchpad (recovered/scratch/619014157578/scratchpad/bluetrace.py), 2026-12-20 23:07-23:10 local; never committed.
import json,sys,collections
KEY=sys.argv[2].split('|')
out=collections.defaultdict(list)
def bf(t): return collections.Counter((o['name'],o['controller']) for o in t['battlefield'])
def summ(t):
    P=t['players']
    return 'life %d/%d hand %d/%d gy %s | %s' % (P[0]['life'],P[1]['life'],len(P[0]['hand']),len(P[1]['hand']),
        [p['graveyard'][-3:] for p in P], [p['exile'][-2:] for p in P])
for line in open(sys.argv[1]):
    r=json.loads(line)
    for m in r['matches']:
        for g in m['games']:
            D=[d for d in g['decisions'] if d.get('t')]
            for i,d in enumerate(D):
                t=d['t']; ch=t['options'][d['c']] if isinstance(d['c'],int) and d['c']<len(t['options']) else json.dumps(d['c'])[:80]
                for k in KEY:
                    if k in ch and ch.split(':')[0] in ('CastSpell','ActivateAbility','CastFlashback','CastSpellAs') or (k in ch and 'Cast' in ch):
                        # find step where stack no longer contains the card
                        j=i+1
                        while j<len(D) and any(k in s for s in D[j]['t']['stack']): j+=1
                        before=D[i]['t']; mid=D[i+1]['t'] if i+1<len(D) else None; after=D[j]['t'] if j<len(D) else None
                        lines=[f"room {r['room']} seed {g['seed']} turn {t['turn']} {t['phase']} seat{d['p']} → {ch}",
                               f"  stack before: {before['stack']}", f"  before: {summ(before)}"]
                        if mid: lines.append(f"  stack next: {mid['stack']}  options next: {mid['options'][:6]}")
                        if after:
                            b0,b1=bf(before),bf(after)
                            lines.append(f"  after ({after['turn']} {after['phase']}): {summ(after)}")
                            lines.append(f"  board -: {dict(b0-b1)}  +: {dict(b1-b0)}")
                        out[k].append('\n'.join(lines))
for k in KEY:
    print(f'===== {k}: {len(out[k])} casts')
    for s in out[k][:int(sys.argv[3]) if len(sys.argv)>3 else 4]: print(s)

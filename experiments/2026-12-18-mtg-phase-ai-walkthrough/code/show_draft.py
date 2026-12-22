# Copied verbatim from the session scratchpad (experiments/recovered/scratch/619014157578/scratchpad/walk/show_draft.py), written 2026-12-18 23:20 local; never committed.
import json, sys
d = json.loads(open(sys.argv[1]).readline()); seat = int(sys.argv[2])
R = json.load(open('data.nosync/human/fdn-17l-reference.json'))['cards']
F = json.load(open('data.nosync/human/fdn-cards.json'))
COL = {1:'W',2:'U',4:'B',8:'R',16:'G'}
def col(n):
    c = F.get(n, {}).get('colors', 0); return ''.join(v for k, v in COL.items() if c & k) or 'C'
def g(n): return R.get(n, {}).get('gih_wr') or 0
def tag(n):
    f = F.get(n, {}); return f"{n} [{col(n)}{f.get('mv','')}{' cr' if f.get('creature') else ''}] gih={g(n):.3f} ata={R.get(n,{}).get('ata',0):.1f}"
for p in d['picks'][seat]:
    seen, w = p['seen'], p['weights']
    order = sorted(range(len(seen)), key=lambda i: -w[i])
    best = max(seen, key=g)
    mark = '' if p['card'] == best else f"   | human-best: {tag(best)}"
    print(f"P{p['pack']+1}p{p['pick']+1:<2} took {tag(p['card'])} w={w[p['index']]:.2f}  2nd: {seen[order[1]] if len(order)>1 else ''} {w[order[1]] if len(order)>1 else 0:.2f}{mark}")
deck = d['decks'][seat]
from collections import Counter
c = Counter(deck); spells = [n for n in deck if not F.get(n, {}).get('land')]
print('\nDECK', d['builds'][seat].get('note'))
for n, k in sorted(c.items(), key=lambda x: (F.get(x[0],{}).get('mv',0), x[0])): print(f"  {k}x {tag(n)}")
curve = Counter(min(F.get(n,{}).get('mv',0),7) for n in spells)
print('curve', [curve.get(i,0) for i in range(8)], 'creatures', sum(F.get(n,{}).get('creature',False) for n in spells), 'lands', len(deck)-len(spells), 'mean gih', round(sum(map(g,spells))/len(spells),4))
pool = [p['card'] for p in d['picks'][seat]]
side = [n for n in pool if n not in deck]
print('SIDEBOARD (by gih):', ', '.join(f"{n} {col(n)} {g(n):.3f}" for n in sorted(side, key=lambda n:-g(n))[:12]))
print('standings', d['standings'][seat])

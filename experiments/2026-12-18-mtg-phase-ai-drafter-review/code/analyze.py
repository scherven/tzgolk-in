# Copied verbatim from the session scratchpad (experiments/recovered/scratch/619014157578/scratchpad/phase/analyze.py), written 2026-12-18 23:28 local; never committed.
import json, sys, statistics as st
from collections import Counter
M = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/human/'
R = json.load(open(M+'fdn-17l-reference.json')); C = R['cards']
F = json.load(open(M+'fdn-cards.json'))
COL = {1:'W',2:'U',4:'B',8:'R',16:'G'}
def col(n): c = F.get(n,{}).get('colors',0); return ''.join(v for k,v in COL.items() if c&k)
def g(n): return C.get(n,{}).get('gih_wr')
def deckstats(deck):
    spells = [n for n in deck if not F.get(n,{}).get('land')]
    lands = [n for n in deck if F.get(n,{}).get('land')]
    cols = Counter(ch for n in spells for ch in col(n))
    main = [k for k,v in cols.items() if v >= 3]
    curve = Counter(min(F.get(n,{}).get('mv',0),7) for n in spells)
    gs = [g(n) for n in spells if g(n)]
    return dict(n=len(deck), lands=len(lands), nonbasic=sum(not F.get(n,{}).get('basic') for n in lands),
                creatures=sum(bool(F.get(n,{}).get('creature')) for n in spells),
                two=curve.get(2,0), one=curve.get(1,0), six=curve.get(6,0)+curve.get(7,0),
                colours=len(main), splash=sum(1 for k,v in cols.items() if 0<v<3),
                gih=st.mean(gs) if gs else 0, worst=min(gs) if gs else 0)
def load(p): return [json.loads(l) for l in open(p)]
for path in sys.argv[1:]:
    rooms = load(path); rows=[]; picks=[]; pool_side=[]
    for d in rooms:
        for s, deck in enumerate(d['decks']):
            if not deck: continue
            r = deckstats(deck); r['agent'] = d['agents'][s]; r['wins'] = d['standings'][s]['match_wins']; r['losses']=d['standings'][s]['match_losses']; rows.append(r)
            # sideboarded cards better than the worst main-deck spell (by gih)
            pool = [p['card'] for p in d['picks'][s]]; side = Counter(pool) - Counter(deck)
            dc = set(ch for n in deck if not F.get(n,{}).get('land') for ch in col(n))
            Cs = Counter(ch for n in deck if not F.get(n,{}).get('land') for ch in col(n)); dc = {k for k,v in Cs.items() if v >= 3}
            onc = lambda n: set(col(n)) <= dc
            worst = r['worst']; pool_side.append(sum(k for n,k in side.items() if g(n) and onc(n) and g(n) > worst + 0.02 and not F.get(n,{}).get('land')))
            for p in d['picks'][s]:
                cand = p['seen'] if (p['pack'] == 0 and p['pick'] < 5) else [n for n in p['seen'] if onc(n)] or p['seen']
                gg = [g(n) or 0 for n in cand]; picks.append((p['pack'], p['pick'], (g(p['card']) or 0) - max(gg), (g(p['card']) or 0) >= max(gg)))
    print(f"\n### {path.split('/')[-1]}  ({len(rooms)} rooms, {len(rows)} decks)")
    by = {}
    for r in rows: by.setdefault(r['agent'].split(':')[0], []).append(r)
    for a, rs in by.items():
        m = lambda k: st.mean(r[k] for r in rs)
        w = sum(r['wins'] for r in rs); l = sum(r['losses'] for r in rs)
        print(f"{a:10} decks {len(rs):3}  match W-L {w}-{l} ({w/max(1,w+l):.3f})  lands {m('lands'):.1f} (nonbasic {m('nonbasic'):.1f})  creatures {m('creatures'):.1f}  1-drops {m('one'):.1f}  2-drops {m('two'):.1f}  6+ {m('six'):.1f}  colours {m('colours'):.2f} splash {m('splash'):.2f}  deck gih {m('gih'):.4f}  worst {m('worst'):.3f}")
    print('  on-colour sideboard cards better than the worst main-deck spell by 2+ pts, per deck:', round(st.mean(pool_side),2))
    for pk in range(3):
        sub = [x for x in picks if x[0]==pk]
        early = [x for x in sub if x[1] < 5]
        print(f"  pack {pk+1}: took the best card by 17Lands GIH (P1p1-5: whole pack; later: cards in its final colours) {sum(x[3] for x in sub)/len(sub):.2f} of picks (picks 1-5: {sum(x[3] for x in early)/len(early):.2f}); mean gih given up {st.mean(x[2] for x in sub):+.4f}")
print('\nhuman reference: lands', R['mean_lands'], 'curve (mv0..7)', R['curve'])

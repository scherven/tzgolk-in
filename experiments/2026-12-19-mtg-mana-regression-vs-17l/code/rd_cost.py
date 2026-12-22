# Recovered verbatim from the session scratchpad (experiments/recovered/scratch/619014157578/scratchpad/rd_cost.py), 2026-12-19 08:50 local.
"""R&D cost model: regress printed mana value on structural text features over
every card phase knows (test sets' cards held out), then value = predicted mv -
actual mv (how undercosted a card is). No win rates or picks used."""
import sys, json, numpy as np
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
import text_value as tv
from collections import Counter
D = tv.D
allc = json.load(open(D.parent / 'phase.nosync/client/public/card-data.json'))
test = set()
ref = {}
for s in tv.SETS:
    ref[s] = {n: v for n, v in json.load(open(D / f'human/{s}-gih.json'))['cards'].items()
              if n not in tv.BASICS and v['gih_wr'] is not None and v['gih_games'] >= 500}
    test |= {n.lower() for n in ref[s]}
kind = sys.argv[1] if len(sys.argv) > 1 else 'all'
rows = []
for key, f in allc.items():
    if key in test or not isinstance(f, dict): continue
    t = tv.types(f)
    if 'Land' in t or not f.get('mana_cost') or f['mana_cost'].get('type') != 'Cost': continue
    if kind == 'creature' and 'Creature' not in t: continue
    if 'Creature' not in t and not ({'Instant','Sorcery','Enchantment','Artifact'} & set(t)): continue
    if 'X' in json.dumps(f['mana_cost']) or tv.mana_value(f) > 16: continue
    rows.append(f)
print('training cards', len(rows))
vocab = Counter()
toks = [tv.tokens(f) for f in rows]
for c in toks: vocab.update(set(c))
V = sorted(k for k, c in vocab.items() if c >= 15); vi = {k: i for i, k in enumerate(V)}
def feat(f, tk=None):
    tk = tk or tv.tokens(f); x = np.zeros(len(V) + 4)
    for k, c in tk.items():
        if k in vi: x[vi[k]] = min(c, 3)
    cr = 'Creature' in tv.types(f)
    x[-4] = tv.num(f.get('power')) if cr else 0; x[-3] = tv.num(f.get('toughness')) if cr else 0; x[-2] = cr
    x[-1] = sum(1 for s in f['mana_cost'].get('shards') or [])
    return x
X = np.array([feat(f, tk) for f, tk in zip(rows, toks)]); y = np.array([tv.mana_value(f) for f in rows], float)
X = np.minimum(X, 20); keep = X.std(0) > 0.02; print('dropped', int((~keep).sum()), 'constant features')
_feat = feat
feat = lambda f, tk=None: np.minimum(_feat(f, tk), 20)[keep]
X = X[:, keep]
# leave-out check of the cost model itself
idx = np.random.default_rng(0).permutation(len(y)); cut = len(y) // 5
m = tv.ridge(X[idx[cut:]], y[idx[cut:]], 30.0); pr = m(X[idx[:cut]])
print('cost model: held-out MAE', round(float(np.abs(pr - y[idx[:cut]]).mean()), 3), 'R2', round(1 - float(((pr - y[idx[:cut]])**2).mean() / y[idx[:cut]].var()), 3), 'features', len(V))
m = tv.ridge(X, y, 30.0)
for s in tv.SETS:
    names = [n for n in ref[s] if tv.face(n) and (kind != 'creature' or 'Creature' in tv.types(tv.face(n)))]
    names = [n for n in names if 'Land' not in tv.types(tv.face(n)) or 'Creature' in tv.types(tv.face(n))]
    P = m(np.array([feat(tv.face(n)) for n in names]))
    mv = np.array([tv.mana_value(tv.face(n)) for n in names], float)
    g = [ref[s][n]['gih_wr'] for n in names]
    under = P - mv
    r2 = [tv.rules2(tv.face(n))[0] for n in names]
    def z(v): v = np.asarray(v, float); return (v - v.mean()) / (v.std() + 1e-9)
    print(f"{s} n={len(names)}  undercosted rho={tv.spearman(under, g):.3f}  ratio rho={tv.spearman(P/np.maximum(mv,1), g):.3f}  rules2 rho={tv.spearman(r2, g):.3f}  rules2+undercosted rho={tv.spearman(z(r2)+z(under), g):.3f}")

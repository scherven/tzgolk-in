import json, glob
from collections import Counter
R = 'mtg/data.nosync/runs/floor-round2/games/'
for a in ('old', 'new', 'new-off-cancel', 'soft', 'final'):
    ends, ms, nd, big = Counter(), [], [], []
    for f in glob.glob(R + a + '.?.jsonl'):
        for l in open(f):
            e = json.loads(l); g = e['matches'][0]['games'][0]; ends[json.dumps(g['end'])[:60]] += 1; ms.append(g['ms']); nd.append(len(g['decisions'])); big.append((len(g['decisions']), e['seed'], f[-10:], g['ms'], g['turns']))
    ms.sort(); print(a, len(ms), dict(ends), 'mean ms', round(sum(ms) / len(ms)), 'median', ms[len(ms) // 2], 'decisions mean', round(sum(nd) / len(nd), 1), 'top', sorted(big)[-3:])
g = None
for l in open(R + 'soft.3.jsonl'):
    e = json.loads(l)
    if e['seed'] == 3289875402375823943: g = e['matches'][0]['games'][0]
print(g.keys()); print(json.dumps(g['decisions'][-6:])[:1200])

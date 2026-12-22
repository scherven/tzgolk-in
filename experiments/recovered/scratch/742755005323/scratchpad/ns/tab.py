import json, sys
from collections import defaultdict
rows=[json.loads(x) for x in open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/net-study/combat/fit.jsonl')]
d=defaultdict(list)
for r in rows: d[r['kind'],r['inputs'],r['games']].append(r)
m=lambda v,k: sum(r[k] for r in v)/len(v)
for k,v in d.items(): print('%-7s %-14s %6d x%d  R2 %.3f  gain_v %.3f  gain_y %.3f  kl %.3f  steps %d' % (*k, len(v), m(v,'r2'), m(v,'gain_v'), m(v,'gain_y'), m(v,'kl'), m(v,'steps')))

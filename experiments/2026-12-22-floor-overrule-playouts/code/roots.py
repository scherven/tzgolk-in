import json,sys
from collections import defaultdict
why=sys.argv[2]; R=[]
for l in open(sys.argv[1]):
    r=json.loads(l)
    if r.get('why')==why: R.append((50*(sum(r['z'][1])-sum(r['z'][0]))/len(r['z'][0]),r))
R.sort(key=lambda x:x[0])
for d,r in R[:int(sys.argv[3])]+[(None,None)]+R[-int(sys.argv[3]):]:
    if r is None: print('   ...'); continue
    a=r['at']; print(f"{d:+6.1f} p{r['prior'][0]:.2f}/{r['prior'][1]:.2f} | NET {r['net'][:70]} | FLOOR {r['floor'][:60]} | {'my' if a['mine'] else 'their'} {a['phase']} t{a['turn']} {a['waiting']} life {a['life']} hand {a['hand']}")

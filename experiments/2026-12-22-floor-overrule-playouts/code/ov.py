import json,sys
from collections import defaultdict
R=defaultdict(lambda:defaultdict(list)); n=0; C=defaultdict(int); ex=defaultdict(list)
for l in open(sys.argv[1]):
    r=json.loads(l)
    if r.get('done'):
        n+=1
        for k,v in r['overruled'].items(): C[k]+=v
    else:
        a,b=r['z']; d=50*(sum(b)-sum(a))/len(a); R[r['why']][r['game']].append(d); ex[r['why']].append((d,r))
def st(g):
    N=sum(len(x) for x in g.values()); m=sum(sum(x) for x in g.values())/N
    k=len(g); se=(k/(k-1)*sum((sum(x)-m*len(x))**2 for x in g.values()))**.5/N if k>1 else float('nan')
    return N,m,se
print(n,'games finished. Points of win chance: floor option minus net option')
tot=v=0
for k,g in sorted(R.items(),key=lambda x:-C[x[0]]):
    N,m,se=st(g); f=C[k]/n; tot+=f*m; v+=(f*se)**2
    print(f'{k:14s} per game {f:5.2f}  tried {N:5d}  each {m:+6.2f} ± {se:4.2f}  per game {f*m:+6.2f} ± {f*se:4.2f}')
print(f'all, per seat-pair game {tot:+.2f} ± {v**.5:.2f}')

import re
from collections import Counter
l=[x for x in open('../prof4.txt') if x.startswith('FLOORPROF')][-1]
T=Counter();n=Counter();X=Counter()
for r in l.split(': ',1)[1].split(' | '):
    m=re.match(r'(.+) (\d+) ([\d.]+)s (\d+)$',r.strip()); k,c,s,_=m.groups(); s=float(s)
    if k.startswith('X:'): X[re.sub(r'X:\d:','',k)]+=s; continue
    g='priority' if k.startswith('P:') else k
    T[g]+=s;n[g]+=int(c)
tot=sum(T.values()); print('total s',round(tot,1),'rows',len(l.split('|')))
for k,v in T.most_common(): print(f'{k:24} {n[k]:6} {v:.2f}s {v/tot:.3f}')
print('explored options by kind', [(k,round(v,2)) for k,v in X.most_common()])

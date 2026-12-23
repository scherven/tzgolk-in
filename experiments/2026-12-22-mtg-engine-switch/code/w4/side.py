import json,sys,math
W='/private/tmp/claude-501/s/891920145250/scratchpad/w4fin/'
d={}
for e in ['aky','phase']:
    for l in open(W+f'games-{sys.argv[1]}-{e}.txt'):
        if l.startswith('{"a"'): d[e]=json.loads(l)
a,p=d['aky'],d['phase']
print(a['games'],p['games'],a['ends'],p['ends'],'asked',a['asked'],p['asked'])
for k in a['per_game']:
    x,y=a['per_game'][k],p['per_game'][k]; z=(x[0]-y[0])/max(1e-9,math.hypot(x[1],y[1]))
    print(f'{k:22} {x[0]:8.3f} {y[0]:8.3f}  z {z:5.1f}')
for k in sorted(set(a['kinds'])|set(p['kinds'])):
    f=lambda q:' '.join(f"{q[i]:8.3f}" for i in ('per_game','options','open')) if q else ' '*26
    print(f'{k:26}',f(a['kinds'].get(k)),'|',f(p['kinds'].get(k)))
fa,fp=a.get('floor_per_game',{}),p.get('floor_per_game',{})
for k in sorted(set(fa)|set(fp)): print(f'{k:28} {fa.get(k,0):8.3f} {fp.get(k,0):8.3f}')

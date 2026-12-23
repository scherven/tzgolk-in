import json,glob,math
W='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/engines/whole/'
def L(f): return [json.loads(l) for l in open(f) if l.startswith('{')][-1]
def add(fs):
    ds=[L(f) for f in sorted(fs)]; n=sum(d['games'] for d in ds)
    return n,{k:(sum(d['per_game'][k][0]*d['games'] for d in ds)/n, math.sqrt(sum((d['per_game'][k][1]*d['games'])**2 for d in ds))/n) for k in ds[0]['per_game']},[d['per_game']['a_wins'][0] for d in ds]
sets={'aky':add(glob.glob(W+'net-aky-*.json')),'phase':add(glob.glob(W+'net-phase-*.json')),'phase, no take-back':add(glob.glob(W+'notake/no-*.json'))}
for k,(n,m,p) in sets.items(): print(k,n,p,[round(x,4) for x in m['a_wins']])
for a,b in (('phase, no take-back','aky'),('phase, no take-back','phase'),('aky','phase')):
    print('\n',a,'against',b)
    for k in sets[a][1]:
        x,y=sets[a][1][k],sets[b][1][k]; se=math.hypot(x[1],y[1]); z=(x[0]-y[0])/se if se else 0
        if k=='a_wins' or abs(z)>2: print(f'  {k:26}{x[0]:9.3f}{y[0]:9.3f}  z {z:5.1f}')
for n,o in (('yes-0','net-phase-0'),('aky-0','net-aky-0')):
    x,y=L(W+'notake/'+n+'.json'),L(W+o+'.json'); print(n,'repeats',o,x['per_game']==y['per_game'],x['per_game']['a_wins'],y['per_game']['a_wins'])

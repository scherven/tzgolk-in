import json,sys
# trace.py FILE NAME: seat 0's choices with the weights
def walk(x,out):
    if isinstance(x,dict):
        if isinstance(x.get('decisions'),list): out.append(x)
        for v in x.values(): walk(v,out)
    elif isinstance(x,list):
        for v in x: walk(v,out)
for l in open(sys.argv[1]):
    if sys.argv[2] not in l: continue
    g=[]; walk(json.loads(l),g)
    for d in g[0]['decisions']:
        t=d.get('t',{})
        if d.get('p')!=0: continue
        acts=t.get('options') or t.get('candidates') or t.get('actions') or t.get('cands')
        print(t.get('phase'),'life',[p['life'] for p in t.get('players',[])],str(t.get('waiting'))[:40],'n',d.get('n'),'chose',d.get('c'),'w',d.get('w'),'|',json.dumps(acts)[:230] if acts else [k for k in list(d)+list(t)], {k:t[k] for k in t if k in('floor','audit','notes')})
    break

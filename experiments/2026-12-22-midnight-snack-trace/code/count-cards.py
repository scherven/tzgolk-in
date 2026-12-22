import json,glob,os
d=json.load(open('phase.nosync/client/public/card-data.json'))
def tgt(a):
    t=(a.get('effect') or {}).get('target')
    return isinstance(t,dict) and t.get('type')=='Typed' and not t.get('type_filters') and not t.get('properties')
n=sorted(c for c,v in d.items() if isinstance(v,dict) and any(a.get('kind')=='Activated' and tgt(a) for a in v.get('abilities') or []))
print(len(n)); 
p=[f for f in glob.glob('phase.nosync/client/public/*')+glob.glob('phase.nosync/data/*')+glob.glob('data.nosync/*') if 'pool' in os.path.basename(f)]
print(p)
for f in p[:1]:
    j=json.load(open(f)); print(type(j),list(j)[:5])
    j=j.get('sets',j) if isinstance(j,dict) else j
    for s in('FDN','ORI','DSK'):
        t=json.dumps(j.get(s) or j.get(s.lower()) or '').lower()
        print(s,len(t),[c for c in n if '"%s"'%c in t])
hx=[c for c,v in d.items() if isinstance(v,dict) and 'you have hexproof' in (v.get('oracle_text') or '').lower()]
print('you have hexproof:',len(hx))

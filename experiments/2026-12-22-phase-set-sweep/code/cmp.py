import json,sys
S=sys.argv[0].rsplit('/',1)[0]
def load(d):
    c=json.load(open(f'{S}/{d}/coverage-data.json')); return {x['card_name']:x for x in c['cards']}
a,b=load('base'),load(sys.argv[1])
l=[n for n in a if a[n].get('supported') and not b.get(n,{}).get('supported')]
g=[n for n in b if b[n].get('supported') and not a.get(n,{}).get('supported')]
print(len(a),len(b),'lost',len(l),'gained',len(g))
for n in l:
    print('LOST',n,[x for x in json.dumps(b.get(n,{}).get('gap_details') or b.get(n,{}).get('missing') or {})[:300:1]] and json.dumps(b.get(n,{}).get('gap_details') or b.get(n,{}))[:300])
print('GAINED',g)

import json,collections
R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
d=json.load(open(R+'phase.nosync/client/public/card-data.json'))
f=json.load(open(R+'data.nosync/human/fdn-cards.json'))
miss=[n for n in f if n.lower() not in d]; print('missing',miss)
SK={'metadata','legalities','printings','rulings','oracle_text','description','rarities','color_identity','scryfall_oracle_id','name','flavor_name'}
top=collections.Counter(); K=collections.defaultdict(lambda:collections.defaultdict(set))
def w(o,k,n):
    if isinstance(o,dict):
        if 'type' in o and isinstance(o['type'],str): K[k+'.type'][o['type']].add(n)
        for a,b in o.items():
            if a in SK: continue
            if b is None or b is False or b==[] : continue
            if a!='type': w(b,a,n)
            if not isinstance(b,(dict,list)) and a!='type': K['='+a][str(b)].add(n)
    elif isinstance(o,list):
        for x in o:
            if isinstance(x,str): K['[]'+k][x].add(n)
            w(x,k,n)
for n in f:
    c=d.get(n.lower())
    if not c: continue
    for k,v in c.items():
        if k in SK or v in (None,[],{},False): continue
        top[k]+=1; w(v,k,n)
print(top)
for k in sorted(K):
    v=K[k]; print(k,len(v),' '.join(f'{a}:{len(b)}' for a,b in sorted(v.items(),key=lambda x:-len(x[1]))[:60]))

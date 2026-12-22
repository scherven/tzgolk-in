import json,sys,textwrap
R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
pub=sys.argv[1]; sets=sys.argv[2:]
pools=json.load(open(R+'data.nosync/draft-pools.json'))
cov={c['card_name']:c for c in json.load(open(pub+'/coverage-data.json'))['cards']}
low={k.lower():c for k,c in cov.items()}
for s in sets:
  p=pools[s.lower()]; r={}
  for sh,v in p['sheets'].items():
    if sh.lower() in('basic','land','foil','foilland'): continue
    for c in v['cards']:
      n=c['name'] if isinstance(c,dict) else c
      r.setdefault(n,(c.get('rarity') if isinstance(c,dict) else None) or sh)
  bad=[];miss=[]
  for n,q in r.items():
    c=low.get(n.lower()) or low.get(n.split(' // ')[0].lower())
    if not c: miss.append(n);continue
    faces=[c]+[low[f.lower()] for f in n.split(' // ')[1:] if f.lower() in low]
    for f in faces:
      if not f['supported']: bad.append((q,f))
  print('##',s,len(r),'pool; flagged',len(bad),'; not in data',len(miss),miss[:20])
  o={'common':0,'uncommon':1,'rare':2,'mythic':3}
  for q,c in sorted(bad,key=lambda t:o.get(t[0],9)):
    print(f"\n[{q}] {c['card_name']}\n{c['oracle_text']}")
    for g in c['gap_details']: print('   XX',g['handler'],'|',g.get('source_text','')[:160])

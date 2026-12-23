import json,re
d=json.load(open('mtg/data.nosync/draft-pools.json'))['fdn']
names=set()
for s in d['sheets'].values():
    for c in s['cards']: names.add(c['name'])
o=json.load(open('mtg/phase.nosync/data/card-data.json'))
print(len(names), type(o), len(o))
it=o if isinstance(o,dict) else {c['name'].lower():c for c in o}
k=list(it)[0]; print(k, str(it[k])[:600])
pats={'vehicle':r'\bVehicle\b|Crew \d','mustattack':r'attacks each combat if able|attack.* if able','cantalone':r"can't attack or block alone|can't attack alone",'mustblock':r'blocks? .*if able|must be blocked','free':r'without paying','fb':r'Flashback|flashback|Evoke|evoke|Escape','firststrike':'x^','choosetype':r'[Cc]hoose a creature type','name':r'choose a card name','menace':'x^','two':r'can block (an additional|any number)','convoke':r'[Cc]onvoke','copy':r'\bcopy\b','control player':r'control target player','facedown':r'face down','cost2':r'As an additional cost','scry':r'\b[Ss]cry [2-9]|[Ss]urveil [3-9]'}
hits={p:[] for p in pats}
for n in sorted(names):
    c=it.get(n.lower()) or it.get(n)
    if not c: print('missing',n); continue
    t=json.dumps(c.get('oracle_text') or c.get('text') or '')
    ty=json.dumps(c.get('card_type') or '')
    for p,r in pats.items():
        if re.search(r,t+(ty if p=='vehicle' else '')): hits[p].append(n)
for p,v in hits.items(): print(p,len(v),v[:25])

import json
c=json.load(open('mtg/phase.nosync/data/card-data.json'))
for n in ['Juggernaut','Flamewake Phoenix','Burst Lightning','Bulk Up','Think Twice','Omniscience']:
    print(n, repr(c[n.lower()].get('oracle_text'))[:300])
import re
for l in ['equip','flying']:
    pass
d=json.load(open('mtg/data.nosync/draft-pools.json'))['fdn']
ns={x['name'] for s in d['sheets'].values() for x in s['cards']}
print('equipment',sorted(n for n in ns if 'Equipment' in json.dumps(c.get(n.lower(),{}).get('card_type'))))
print('menace',sorted(n for n in ns if re.search(r'\b[Mm]enace\b',c.get(n.lower(),{}).get('oracle_text') or '')))

import json,sys,glob,re
R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
d=json.load(open(R+'phase.nosync/client/public/card-data.json'))
for n in sys.argv[1:]:
    c=d.get(n.lower()); print('##',n,'|',(c or {}).get('oracle_text'))
    s=re.sub(r"[^a-z0-9]+",'-',n.lower()).strip('-')
    for f in glob.glob(R+f'antikythera.nosync/cards/{s[0]}/{s}*.card'):
        print(''.join(l for l in open(f) if not re.match(r'  (oracle_id|cost|pt|type|keywords)',l)))

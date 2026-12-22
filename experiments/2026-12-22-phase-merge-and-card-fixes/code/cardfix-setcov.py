import json,sys
d=json.load(open(sys.argv[1]+'/coverage-data.json'))
for s in sys.argv[2:]:
    cs=[c for c in d['cards'] if s in c.get('printings',[])]
    ok=[c for c in cs if c['supported']]
    print(s, f"{len(ok)}/{len(cs)}", f"{100*len(ok)/max(1,len(cs)):.2f}%")
    print('  unsupported:', sorted(c['card_name'] for c in cs if not c['supported']))

import json,sys
want=sys.argv[2:]
for l in open(sys.argv[1]):
    if l.startswith(('phase {','here  {','phase  {','here {')):
        k,j=l.split('{',1); v=json.loads('{'+j)
        print('---',k,'me',v['me'],'turn',v['turn'],'active',v['active'],v['step'],v['ask']['waiting'] if isinstance(v['ask'],dict) else '',[ (p['life'],p['graveyard']) for p in v['players']],'stack',[(e.get('name'),e.get('controller')) for e in v['stack']])
        for o in v['objs']:
            if o['zone'] in ('Graveyard',) or o['name'] in want: print('   ',o['zone'],o['controller'],o['name'],o['power'],o['toughness'],'T' if o['tapped'] else '',o['counters'],'keys',o['keys'])
        print('   untapped lands',[ (o['controller'],o['name']) for o in v['objs'] if o['zone']=='Battlefield' and o['types']&1 and not o['tapped']])
        print('   battlefield',[ (o['controller'],o['name'],o['power'],o['toughness']) for o in v['objs'] if o['zone']=='Battlefield' and not o['types']&1])
        print('   options',str(v['options'])[:600])

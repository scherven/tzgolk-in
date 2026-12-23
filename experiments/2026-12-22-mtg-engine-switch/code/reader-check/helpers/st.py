import json,sys
for l in open('one.txt'):
    if l.startswith(('phase {','here  {')):
        v=json.loads(l[6:]); print('---',l[:5],'me',v['me'],'turn',v['turn'],v['step'],'life',[p['life'] for p in v['players']],'ask',v['ask'])
        for z in ('Battlefield',)+tuple(sys.argv[1:]):
            for k in (0,1): print(z,k,', '.join(f"{o['name']}#{o['id']}{'(T)' if o['tapped'] else ''}{'+%d'%o['counters'] if o['counters'] else ''}" for o in v['objs'] if o['zone']==z and o['controller']==k and o['basics']==0))
        print('stack',v['stack'],'combat',v['combat'])

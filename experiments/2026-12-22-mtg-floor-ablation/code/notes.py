import json,sys,collections
for path in sys.argv[1:]:
    c=collections.Counter(); tot=collections.Counter()
    for line in open(path,encoding='utf-8'):
        r=json.loads(line)
        for m in r['matches']:
            for g in m['games']:
                seats=g['seats']
                for d in g['decisions']:
                    if d['p']!=0: continue
                    w=d['t']['waiting'].split(' ')[0]
                    note=d.get('a') or ''
                    k=note.split(':')[0] if note else '-'
                    if d['n']>=2: tot[w]+=1; c[(w,k)]+=1
    print(path.split('/')[-1])
    for w in ['TriggerTargetSelection','AbilityModeChoice','TargetSelection','Priority']:
        print('  ',w,tot[w],{k:v for (ww,k),v in c.items() if ww==w})

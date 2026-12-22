# Copied verbatim from the session scratchpad (recovered/scratch/619014157578/scratchpad/timing.py), 2026-12-20 23:07-23:10 local; never committed.
import json,sys,collections
sys.path.insert(0,'tools'); import text_value as tv
M={'White':'W','Blue':'U','Black':'B','Red':'R','Green':'G'}
info={}
def I(n):
    if n not in info:
        f=tv.face(n) or {}
        ct=(f.get('card_type') or {}).get('core_types',[])
        info[n]=(''.join(sorted(M[x] for x in f.get('color_identity') or [])), 'Instant' in ct, 'Creature' in ct and '"Flash"' in json.dumps(f.get('keywords')))
    return info[n]
T=collections.defaultdict(collections.Counter)
for fn in sys.argv[1:]:
  for line in open(fn):
    r=json.loads(line)
    for m in r['matches']:
        for g in m['games']:
            for d in g['decisions']:
                t=d.get('t')
                if not t or not isinstance(d['c'],int): continue
                ch=t['options'][d['c']]
                if not ch.startswith('CastSpell: '): continue
                n=ch[len('CastSpell: '):].split(', ')[0]
                col,inst,flash=I(n)
                if not (inst or flash): continue
                own = t['active']==d['p']
                stack = bool(t['stack'])
                ph=t['phase']
                when = ('own' if own else 'opp')+('-stack' if stack else '')+('-main' if 'Main' in ph else ('-combat' if 'Combat' in ph or 'Attack' in ph or 'Block' in ph or 'Damage' in ph else '-other'))
                T[n][when]+=1; T[n]['all']+=1
                T['ALL-'+(col if len(col)==1 else 'multi')+('-flash' if flash else '-inst')][when]+=1
                T['ALL-'+(col if len(col)==1 else 'multi')+('-flash' if flash else '-inst')]['all']+=1
json.dump(T,open('/private/tmp/claude-501/s/619014157578/scratchpad/timing.json','w'))
def show(k):
    c=T[k]; a=c['all']
    top=', '.join('%s %d%%'%(w,100*v/a) for w,v in c.most_common() if w!='all')[:150]
    print('%-28s n=%4d  %s'%(k,a,top))
for k in sorted(x for x in T if x.startswith('ALL')): show(k)
print()
for k in sorted((x for x in T if not x.startswith('ALL') and I(x)[0]=='U'), key=lambda x:-T[x]['all']): show(k)

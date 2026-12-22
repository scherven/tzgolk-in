"""What the floor strikes in traced floor-agent games, by card (weight 0 = struck)."""
import json,sys,re
from collections import Counter,defaultdict
src,out=sys.argv[1],sys.argv[2]
strike,seen=Counter(),Counter(); ex=defaultdict(list)
land=Counter(); landex=[]; mull=Counter(); ends=Counter(); games=0; forced=Counter()
name=lambda o: o.split(': ',1)[1] if ': ' in o else o
for line in open(src,encoding='utf-8'):
    ev=json.loads(line); ag=ev['agents']
    for m in ev['matches']:
        for g in m['games']:
            games+=1; ends[str(g['end'])[:60]]+=1
            for d in g['decisions']:
                if ag[g['seats'][d['p']]]!='floor' or d['n']<2 or not d.get('t'): continue
                t=d['t']; a=d.get('a') or ''; ops=t['options']; w=d.get('w') or []; p=d['p']
                if len(w)!=len(ops): continue
                me=t['players'][p]
                if t['waiting'].startswith('Mulligan'):
                    mull[(len(me['hand']),a, ops[d['c']])]+=1
                if a.startswith('floor:'):
                    forced[a]+=1; continue
                lands=[i for i,o in enumerate(ops) if o.startswith('PlayLand')]
                if lands:
                    names={name(ops[i]).split(', ')[0] for i in lands}
                    st={name(ops[i]).split(', ')[0] for i in lands if w[i]==0}
                    if len(names)>1:
                        land['choices']+=1
                        for s in st:
                            land['struck '+s]+=1
                        for s in names: land['offered '+s]+=1
                        if st: landex.append(dict(turn=t['turn'],struck=sorted(st),kept=sorted(names-st),hand=me['hand'],bf=[(o['name'],o['tapped']) for o in t['battlefield'] if o['controller']==p]))
                    continue
                if not t['waiting'].startswith('Priority'):
                    kind=re.split(r'[ {]',t['waiting'])[0]
                    for i,o in enumerate(ops):
                        k=(kind,re.split(r'[:, ]',o)[0]); seen[k]+=1
                        if w[i]==0: strike[k]+=1
                    if kind=='OptionalEffectChoice' or kind=='OptionalCostChoice' or kind=='AbilityModeChoice' or kind=='ModeChoice':
                        if 0 in w and len(ex[kind])<40: ex[kind].append(dict(turn=t['turn'],ops=ops,w=w,stack=t['stack'],waiting=t['waiting'][:300]))
                    continue
                for i,o in enumerate(ops):
                    if o.startswith(('CastSpell','ActivateAbility')):
                        k=o[:90] if o.startswith('Act') else 'Cast '+name(o).split(', type=')[0]
                        k=re.sub(r'\d{2,}','#',k)
                        seen[k]+=1
                        if w[i]==0:
                            strike[k]+=1
                            if len(ex[k])<3: ex[k].append(dict(turn=t['turn'],phase=t['phase'],mine=t['active']==p,stack=t['stack'],life=[x['life'] for x in t['players']],hand=me['hand'],lib=me['library'],
                              bf=[(o2['controller']==p,o2['name'],o2.get('pt'),o2['tapped']) for o2 in t['battlefield'] if o2['types']!='Land']))
json.dump(dict(games=games,ends=ends,forced=forced,land=land,landex=landex,mull=[[*k,v] for k,v in mull.items()],
  strike=[[str(k),v,seen[k]] for k,v in strike.most_common()],ex={str(k):v for k,v in ex.items()}),open(out,'w'))

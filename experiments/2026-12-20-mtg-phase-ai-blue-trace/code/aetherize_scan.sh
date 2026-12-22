# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-21T04:10:18.548Z UTC).
# Scan of every Aetherize / Time Stop cast in t1+t2.
nice -n 15 python3.12 - <<'EOF'
import json,collections
n=0
for fn in ('data.nosync/blue-trace/t1.jsonl','data.nosync/blue-trace/t2.jsonl'):
  for line in open(fn):
    if 'Aetherize' not in line and 'Time Stop' not in line: continue
    r=json.loads(line)
    for m in r['matches']:
      for g in m['games']:
        D=[d for d in g['decisions'] if d.get('t')]
        for i,d in enumerate(D):
            t=d['t']
            if not isinstance(d['c'],int): continue
            ch=t['options'][d['c']]
            for k in ('Aetherize','Time Stop'):
              if ch.startswith('CastSpell: '+k):
                j=i+1
                while j<len(D) and any(k in s for s in D[j]['t']['stack']): j+=1
                j=min(j+1,len(D)-1)
                me=d['p']
                def mine(tt): return collections.Counter(o['name'] for o in tt['battlefield'] if o['controller']==me and o['types']!='Land')
                def theirs(tt): return collections.Counter(o['name'] for o in tt['battlefield'] if o['controller']!=me and o['types']!='Land')
                a=D[j]['t']
                print(k,'turn',t['turn'],t['phase'],'own' if t['active']==me else 'opp','stack',t['stack'],'| mine lost',dict(mine(t)-mine(a)),'| theirs lost',dict(theirs(t)-theirs(a)))
EOF

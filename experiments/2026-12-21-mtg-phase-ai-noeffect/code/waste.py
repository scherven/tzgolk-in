# Copied verbatim from the session scratchpad (recovered/scratch/619014157578/scratchpad/waste.py), 2026-12-21 00:12 local; never committed.
"""Instant-speed casts (instants, flash creatures) whose resolution changed nothing
visible: same creatures/permanents (non-land, ignoring tapped lands), same P/T,
same life, same libraries/hands of the opponent, same graveyards except the spell.
Usage: waste.py FILE.jsonl [AGENT_SUBSTR]  -> per agent: casts, wasted, rate, top wasted cards."""
import json,sys,collections
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools'); import text_value as tv
cache={}
def kind(n):
    if n not in cache:
        f=tv.face(n) or {}; s=json.dumps(f.get('card_type'))+json.dumps(f.get('keywords'))
        cache[n]='inst' if 'Instant' in s else ('flash' if 'Flash' in s and 'Creature' in s else None)
    return cache[n]
def snap(t,me):
    bf=sorted((o['name'],o['controller'],tuple(o.get('pt') or ()),o['tapped'] if 'Land' not in o['types'] else 0) for o in t['battlefield'])
    P=t['players']
    return (bf,[p['life'] for p in P],[p['library'] for p in P],len(P[1-me]['hand']),[len(p['graveyard'])+len(p['exile']) for p in P])
tot=collections.Counter(); waste=collections.Counter(); wc=collections.defaultdict(collections.Counter)
for line in open(sys.argv[1]):
    r=json.loads(line)
    for m in r['matches']:
        for g in m['games']:
            D=[d for d in g['decisions'] if d.get('t')]
            for i,d in enumerate(D):
                t=d['t']; c=d['c']
                if not isinstance(c,int) or c>=len(t['options']): continue
                ch=t['options'][c]
                if not ch.startswith('CastSpell'): continue
                name=ch.split(':',1)[1].split(',')[0].strip(); k=kind(name)
                if not k: continue
                agent=r['agents'][g['seats'][d['p']]] if 'seats' in g else '?'
                agent=agent.split(':play=')[0][:40]
                n0=len(t['stack']); j=i+1
                while j<len(D) and len(D[j]['t']['stack'])>n0: j+=1
                if j>=len(D) or j==i+1: continue
                me=d['p']; a=snap(t,me); b=snap(D[j]['t'],me)
                # spell itself to graveyard: own gy +1; flash creature enters bf -> effect
                a=list(a); a[4]=list(a[4]); a[4][me]+=1 if k=='inst' else 0
                tot[(agent,k)]+=1
                if tuple(a)==b: waste[(agent,k)]+=1; wc[agent][name]+=1
for key in sorted(tot):
    print(f"{key[0]:42s} {key[1]:5s} casts {tot[key]:5d} wasted {waste[key]:4d} ({waste[key]/tot[key]:.1%})")
for a,c in wc.items(): print(a, c.most_common(8))

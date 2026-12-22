"""Where the floor would override the plain net (its missed:/broke: notes), and
whether games with such a note go worse for the net."""
import json,sys,collections
path,who=sys.argv[1],sys.argv[2]   # who: substring of the agent to study
per=collections.Counter(); games=0; score=0
cond=collections.defaultdict(lambda:[0,0.0])   # rule -> [games with it, score in them]
turn=collections.defaultdict(collections.Counter)
for line in open(path,encoding='utf-8'):
    ev=json.loads(line); agents=ev['agents']
    for m in ev['matches']:
        for g in m['games']:
            sa=[agents[s].split(' | ')[0] for s in g['seats']]
            mine=[p for p in (0,1) if sa[p].endswith(who) ]
            if len(mine)!=1: continue
            p=mine[0]; games+=1
            s=0.5 if g.get('winner') is None else float(g['winner']==g['seats'][p]); score+=s
            seen=set()
            for d in g['decisions']:
                a=d.get('a') or ''
                if d['p']==p and (a.startswith('missed:') or a.startswith('broke:')):
                    per[a]+=1; seen.add(a); turn[a][min(d['t']['turn'],12) if d.get('t') else -1]+=1
            for a in seen: cond[a][0]+=1; cond[a][1]+=s
print(f'{games} games, score {score/games:.3f}')
for a,k in per.most_common():
    n,sc=cond[a]; rest=games-n; rs=(score-sc)/rest if rest else float('nan')
    tt=turn[a]; early=sum(v for t,v in tt.items() if 0<=t<=5)
    print(f'{a:24s} per100g {100*k/games:6.1f}  games {n:4d}  score with {sc/n:.3f} without {rs:.3f}  turn<=5 {early/k:.0%}')

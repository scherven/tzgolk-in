# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-19T08:57:02.626Z UTC).
# Scores the round-2 drafting arms (pod game win rate of the variant seats).
cat /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/4a81ad7f-9073-40bc-a519-02e939b02a63/tasks/bx9wqq93m.output | grep -v setpgid; cat data.nosync/runs/heur-lab-r2/status.json; echo; python3 - <<'EOF'
import json, glob, math
from collections import defaultdict
for f in sorted(glob.glob('data.nosync/heur-lab/r2/draft-*.jsonl')):
    w=l=0; dk=defaultdict(list)
    for line in open(f):
        d=json.loads(line)
        ag=d['agents']
        for m in d['matches']:
            a,b=m['seats'] if 'seats' in m else (m['a'],m['b'])
            for g in m['games']:
                if g.get('winner') is None: continue
                wa=g['winner']==a
                if ag[a]!=ag[b]:
                    var = a if ag[a]!='heuristic' else b
                    if g['winner']==var: w+=1
                    else: l+=1
    n=w+l; p=w/max(n,1)
    print(f"{f.split('/')[-1][6:-6]:22} {p:.3f} ±{1.96*math.sqrt(p*(1-p)/max(n,1)):.3f}  games={n}")
EOF

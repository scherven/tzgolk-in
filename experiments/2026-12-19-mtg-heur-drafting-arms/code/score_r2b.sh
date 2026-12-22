# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-19T11:38:30.888Z UTC).
# Scores the round-2b follow-up arms. REDACTED: the trailing trainctl status lines (they read the trainctl token) were removed.
cat /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/4a81ad7f-9073-40bc-a519-02e939b02a63/tasks/btmbwlbu5.output; python3 - <<'EOF'
import json, math
F=json.load(open('data.nosync/human/fdn-cards.json'))
for arm in ['oracle17l-nl','oracle17l-nl-quota','rules2-nl-quota','sp-comb-iwd','sp-heur-quota']:
    w=l=0; lands=cr=n=0
    for line in open(f'data.nosync/heur-lab/r2/draft-{arm}.jsonl'):
        d=json.loads(line); ag=d['agents']
        for s,a in enumerate(ag):
            if a!='heuristic':
                dk=d['decks'][s]; n+=1; lands+=sum(1 for c in dk if F.get(c,{}).get('land')); cr+=sum(1 for c in dk if F.get(c,{}).get('creature'))
        for m in d['matches']:
            a,b=m['seats']
            for g in m['games']:
                if g.get('winner') is None or ag[a]==ag[b]: continue
                var=a if ag[a]!='heuristic' else b
                w+= g['winner']==var; l+= g['winner']!=var
    p=w/(w+l); print(f"{arm:20} {p:.3f} ±{1.96*math.sqrt(p*(1-p)/(w+l)):.3f} games={w+l} lands={lands/n:.1f} creatures={cr/n:.1f}")
EOF
# [removed: trainctl status query of the PC bridge runs, which read the trainctl token]

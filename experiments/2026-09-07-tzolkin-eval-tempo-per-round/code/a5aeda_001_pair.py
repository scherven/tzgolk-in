# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a5aeda26ce411a023.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T17:37:09.354Z Bash -> /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/pair.py
cat > /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/pair.py <<'EOF'
import json,sys,math,statistics as st
def load(p):
    seen={}
    for line in open(p):
        line=line.strip()
        if not line: continue
        try: b=json.loads(line)
        except: continue
        seen.setdefault(b['seed'], b)
    return seen
def summ(vals):
    n=len(vals); m=st.mean(vals); sd=st.stdev(vals) if n>1 else float('nan')
    ci=1.96*sd/math.sqrt(n) if n>1 else float('nan')
    t=m/(sd/math.sqrt(n)) if n>1 and sd>0 else float('nan')
    p=math.erfc(abs(t)/math.sqrt(2)) if t==t else float('nan')
    return n,m,ci,p,sd
key=sys.argv[1] if sys.argv[1] in ('centred','win','vs_base') else 'centred'
files=sys.argv[2:] if sys.argv[1] in ('centred','win','vs_base') else sys.argv[1:]
ds={f:load(f) for f in files}
print(f"--- absolute ({key}) ---")
for f in files:
    v=[b[key] for b in ds[f].values()]
    n,m,ci,p,sd=summ(v)
    print(f"{f.split('/')[-1].replace('.jsonl',''):<28} n={n:<5} {m:+7.3f} ({m-ci:+7.3f},{m+ci:+7.3f}) sd={sd:.2f}")
if len(files)>1:
    print(f"--- paired differences vs {files[0].split('/')[-1].replace('.jsonl','')} ---")
    base=ds[files[0]]
    for f in files[1:]:
        d=ds[f]
        common=sorted(set(base)&set(d))
        diff=[d[s][key]-base[s][key] for s in common]
        if len(diff)<2: continue
        n,m,ci,p,sd=summ(diff)
        star='  **' if abs(m)>ci else ''
        print(f"{f.split('/')[-1].replace('.jsonl',''):<28} n={n:<5} {m:+7.3f} ({m-ci:+7.3f},{m+ci:+7.3f}) p={p:.4f} sd={sd:.2f}{star}")
EOF
cd /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/ && python3 pair.py centred ab-tempoB-0.52.jsonl ab-tempoB-0.45.jsonl ab-tempoB-0.38.jsonl && echo && python3 pair.py centred ab-tempo-0.45.jsonl ab-tempo-0.30.jsonl ab-tempo-0.60.jsonl ab-tempo-0.65.jsonl ab-tempo-0.92.jsonl
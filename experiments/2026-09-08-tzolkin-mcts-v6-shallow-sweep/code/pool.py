# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a162a80f17c9e919f.jsonl
# line 449, 2026-09-08T04:47:50.568Z (UTC); written by heredoc to $S/mc/pool.py
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Paired contrast between two GROUPS of arena runs that share a baseline and a
# seed sequence. Per seed, mean(group A) - mean(group B); the block is the unit.
# Usage: pool.py A1,A2,A3 -- B1,B2
import json,sys,math,os
R="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/mc/runs/"
def t95(df):
    tab={1:12.706,2:4.303,3:3.182,4:2.776,5:2.571,6:2.447,7:2.365,8:2.306,9:2.262,
         10:2.228,12:2.179,15:2.131,20:2.086,25:2.060,30:2.042,40:2.021,60:2.000,120:1.980}
    for k in sorted(tab):
        if df<=k: return tab[k]
    return 1.96
def load(n):
    p=n if os.path.exists(n) else R+n+".jsonl"
    return {json.loads(l)['seed']:json.loads(l)['centred'] for l in open(p) if l.startswith('{')}
args=" ".join(sys.argv[1:]).split("--")
A=[load(x) for x in args[0].split(",") if x.strip()]
B=[load(x) for x in args[1].split(",") if x.strip()] if len(args)>1 else []
seeds=set(A[0])
for d in A[1:]+B: seeds &= set(d)
seeds=sorted(seeds)
d=[sum(x[s] for x in A)/len(A) - (sum(x[s] for x in B)/len(B) if B else 0.0) for s in seeds]
n=len(d)
if n<3: print(f"only {n} shared blocks"); sys.exit()
m=sum(d)/n; var=sum((x-m)**2 for x in d)/(n-1); se=math.sqrt(var/n); ci=t95(n-1)*se
p=math.erfc(abs(m/se)/math.sqrt(2)) if se>0 else 1.0
print(f"{args[0].strip()} vs {args[1].strip() if len(args)>1 else 'the shared baseline'}: "
      f"{m:+.2f}  95% CI ({m-ci:+.2f}, {m+ci:+.2f})  {n} paired blocks  p={p:.2g}")

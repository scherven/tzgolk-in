# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a162a80f17c9e919f.jsonl
# line 139, 2026-09-08T04:10:10.300Z (UTC); written by heredoc to $S/mc/pair.py
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Paired-on-seed difference between two arena runs sharing a baseline and seed.
# The block is the unit; only seeds present in both files are used.
import json,sys,math
def t95(df):
    tab={1:12.706,2:4.303,3:3.182,4:2.776,5:2.571,6:2.447,7:2.365,8:2.306,9:2.262,
         10:2.228,12:2.179,15:2.131,20:2.086,25:2.060,30:2.042,40:2.021,60:2.000,120:1.980}
    for k in sorted(tab):
        if df<=k: return tab[k]
    return 1.96
def load(p):
    R="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/mc/runs/"
    import os
    for c in (p, R+p, R+p+".jsonl"):
        if os.path.exists(c): p=c; break
    return {json.loads(l)['seed']:json.loads(l) for l in open(p) if l.strip().startswith('{')}
a,b=load(sys.argv[1]),load(sys.argv[2])
key=sys.argv[3] if len(sys.argv)>3 else 'centred'
common=sorted(set(a)&set(b))
d=[a[s][key]-b[s][key] for s in common]
n=len(d)
if n<3: print(f"only {n} shared blocks"); sys.exit()
m=sum(d)/n; var=sum((x-m)**2 for x in d)/(n-1); se=math.sqrt(var/n); ci=t95(n-1)*se
t=m/se if se>0 else 0.0
p=math.erfc(abs(t)/math.sqrt(2))
print(f"{sys.argv[1]} - {sys.argv[2]}  {key}: {m:+.2f}  95% CI ({m-ci:+.2f}, {m+ci:+.2f})  {n} paired blocks  p={p:.2g}")

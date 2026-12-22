# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a93f06512b13dfdf0.jsonl
# line 442, 2026-09-07T18:19:21.106Z (UTC); written by heredoc to /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/summ.py
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
import json, math, sys, glob, os
def tcrit(df):
    if df < 1: return float('inf')
    z=1.959963985; z2=z*z; z3=z2*z; z5=z3*z2; z7=z5*z2; v=df
    return z+(z3+z)/(4*v)+(5*z5+16*z3+3*z)/(96*v*v)+(3*z7+19*z5+17*z3-15*z)/(384*v**3)
def erf(x):
    s=1 if x>=0 else -1; x=abs(x)
    t=1/(1+0.3275911*x)
    y=1-(((((1.061405429*t-1.453152027)*t)+1.421413741)*t-0.284496736)*t+0.254829592)*t*math.exp(-x*x)
    return s*y
def ncdf(x): return 0.5*(1+erf(x/math.sqrt(2)))
for path in sys.argv[1:]:
    xs=[]; wins=[]
    for line in open(path):
        line=line.strip()
        if not line: continue
        d=json.loads(line); xs.append(d['centred']); wins.append(d['win'])
    n=len(xs)
    if n<2:
        print(f"{os.path.basename(path):32s} n={n} (too few)"); continue
    m=sum(xs)/n
    sd=math.sqrt(sum((x-m)**2 for x in xs)/(n-1))
    ci=tcrit(n-1)*sd/math.sqrt(n)
    t=m/(sd/math.sqrt(n)) if sd>0 else 0
    p=2*(1-ncdf(abs(t)))
    w=sum(wins)/n
    verdict="STRONGER" if m-ci>0 else ("WEAKER" if m+ci<0 else "not distinguishable")
    print(f"{os.path.basename(path).replace('.jsonl',''):26s} n={n:3d} blocks/{n*4:4d} games  centred {m:+7.2f}  95% CI ({m-ci:+6.2f}, {m+ci:+6.2f})  p={p:.4f}  win {w:.3f}  {verdict}")

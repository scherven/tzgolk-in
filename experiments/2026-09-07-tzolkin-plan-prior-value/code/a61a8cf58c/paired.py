# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a61a8cf58ce1374a3.jsonl
# line 78, 2026-09-07T18:51:55.349Z (UTC); written by heredoc to $SP/plan/paired.py; version 1 of 1
# (scratchpad file, never committed)
"""Paired difference between two planlab duel progress files, joined on block seed.

Both runs face the same three baselines on the same deal, so the seed is a
matched pair and differencing removes most of the deal variance. Null is 0.
"""
import json, math, sys, os
def tcrit(df):
    if df < 1: return float('inf')
    z=1.959963985; z2=z*z; z3=z2*z; z5=z3*z2; z7=z5*z2; v=df
    return z+(z3+z)/(4*v)+(5*z5+16*z3+3*z)/(96*v*v)+(3*z7+19*z5+17*z3-15*z)/(384*v**3)
def erf(x):
    s=1 if x>=0 else -1; x=abs(x); t=1/(1+0.3275911*x)
    y=1-(((((1.061405429*t-1.453152027)*t)+1.421413741)*t-0.284496736)*t+0.254829592)*t*math.exp(-x*x)
    return s*y
def ncdf(x): return 0.5*(1+erf(x/math.sqrt(2)))
def load(p):
    d={}
    for line in open(p):
        line=line.strip()
        if not line: continue
        j=json.loads(line); d[j['seed']]=j['centred']
    return d
a,b=load(sys.argv[1]),load(sys.argv[2])
common=sorted(set(a)&set(b))
xs=[a[s]-b[s] for s in common]
n=len(xs)
if n<2: print("too few"); sys.exit()
m=sum(xs)/n; sd=math.sqrt(sum((x-m)**2 for x in xs)/(n-1)); ci=tcrit(n-1)*sd/math.sqrt(n)
t=m/(sd/math.sqrt(n)) if sd>0 else 0.0
p=2*(1-ncdf(abs(t)))
v="A>B" if m-ci>0 else ("A<B" if m+ci<0 else "indistinguishable")
na=os.path.basename(sys.argv[1]).replace('.jsonl',''); nb=os.path.basename(sys.argv[2]).replace('.jsonl','')
print(f"{na:22s} - {nb:22s}  n={n:4d} paired blocks  diff {m:+6.2f}  95% CI ({m-ci:+6.2f}, {m+ci:+6.2f})  p={p:.4f}  {v}")

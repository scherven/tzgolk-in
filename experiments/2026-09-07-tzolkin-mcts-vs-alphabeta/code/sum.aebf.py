# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-aebf491f225386f55.jsonl
# line 177, 2026-09-07T15:25:42.772Z (UTC); written by heredoc to $SP/sum.py
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
import json,sys,math,statistics as st
def load(p):
    out=[]
    for line in open(p):
        line=line.strip()
        if not line: continue
        try: out.append(json.loads(line))
        except: pass
    # dedup by seed, keep first
    seen={}
    for b in out:
        seen.setdefault(b['seed'], b)
    return seen
def summ(vals):
    n=len(vals); m=st.mean(vals); sd=st.stdev(vals) if n>1 else float('nan')
    ci=1.96*sd/math.sqrt(n) if n>1 else float('nan')
    t=m/(sd/math.sqrt(n)) if n>1 and sd>0 else float('nan')
    # two-sided p via normal approx
    p=math.erfc(abs(t)/math.sqrt(2)) if t==t else float('nan')
    return n,m,ci,p,sd
for path in sys.argv[1:]:
    d=load(path)
    v=[b['centred'] for b in d.values()]
    w=[b['win'] for b in d.values()]
    n,m,ci,p,sd=summ(v)
    n2,m2,ci2,p2,_=summ(w)
    name=path.split('/')[-1].replace('.jsonl','')
    print(f"{name:<34} n={n:<4} centred {m:+7.2f} ({m-ci:+7.2f},{m+ci:+7.2f})  p={p:.4f}   win {m2:.3f} +/-{ci2:.3f}   sd={sd:.1f}")

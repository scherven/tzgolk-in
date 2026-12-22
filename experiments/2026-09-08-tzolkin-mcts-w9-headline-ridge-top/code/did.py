# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2302a516aea81354.jsonl
# line 148, 2026-09-09T00:23:12.417Z (UTC); written by heredoc to $S/mc/did.py
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Difference-in-differences on seeds shared by all four runs.
#
#   did.py A_hi A_lo B_hi B_lo
# reports (A_hi - A_lo) - (B_hi - B_lo) over the seeds present in ALL FOUR
# files, which is the interaction term: does the flag that separates *_hi from
# *_lo pay more at A's budget than at B's? All four must share one baseline,
# one seed sequence and one binary, or this means nothing.
import json,sys,math,os
R=os.path.dirname(os.path.abspath(__file__))+"/runs/"
def t95(df):
    tab={1:12.706,2:4.303,3:3.182,4:2.776,5:2.571,6:2.447,7:2.365,8:2.306,9:2.262,
         10:2.228,12:2.179,15:2.131,20:2.086,25:2.060,30:2.042,40:2.021,60:2.000,120:1.980}
    for k in sorted(tab):
        if df<=k: return tab[k]
    return 1.96
def load(p):
    for c in (p, R+p, R+p+".jsonl"):
        if os.path.exists(c): p=c; break
    return {json.loads(l)['seed']:json.loads(l)['centred'] for l in open(p)
            if l.strip().startswith('{') and json.loads(l)['seed']>=2000000}
def report(name,d):
    n=len(d)
    if n<3: print(f"{name}: only {n} shared blocks"); return
    m=sum(d)/n; var=sum((x-m)**2 for x in d)/(n-1); se=math.sqrt(var/n); ci=t95(n-1)*se
    t=m/se if se>0 else 0.0; p=math.erfc(abs(t)/math.sqrt(2))
    print(f"{name}: {m:+.2f}  95% CI ({m-ci:+.2f}, {m+ci:+.2f})  {n} blk  p={p:.2g}")
ah,al,bh,bl=[load(x) for x in sys.argv[1:5]]
common=sorted(set(ah)&set(al)&set(bh)&set(bl))
A=sys.argv[1]; 
report(f"  {sys.argv[1]} - {sys.argv[2]} (on common seeds)", [ah[s]-al[s] for s in common])
report(f"  {sys.argv[3]} - {sys.argv[4]} (on common seeds)", [bh[s]-bl[s] for s in common])
report("DiD  (first increment minus second)", [(ah[s]-al[s])-(bh[s]-bl[s]) for s in common])

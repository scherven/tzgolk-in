# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a6061644412431003.jsonl
# line 257, 2026-09-07T18:57:07.699Z (UTC); written by heredoc to $SP/an.py; version 1 of 1
# (scratchpad file, never committed)
import json,sys,math
def t95(df):
    # Same table shape the arena uses; normal approx above 30.
    tab={1:12.706,2:4.303,3:3.182,4:2.776,5:2.571,6:2.447,7:2.365,8:2.306,9:2.262,
         10:2.228,12:2.179,15:2.131,20:2.086,25:2.060,30:2.042,40:2.021,60:2.000,120:1.980}
    ks=sorted(tab)
    for k in ks:
        if df<=k: return tab[k]
    return 1.96
def summ(xs,null=0.0):
    n=len(xs)
    if n<2: return (n,float('nan'),float('nan'),float('nan'),float('nan'))
    m=sum(xs)/n
    var=sum((x-m)**2 for x in xs)/(n-1); sd=math.sqrt(var); se=sd/math.sqrt(n)
    ci=t95(n-1)*se
    t=(m-null)/se if se>0 else float('inf')
    # two-sided p via normal approx
    p=math.erfc(abs(t)/math.sqrt(2))
    return (n,m,ci,sd,p)
for path in sys.argv[1:]:
    rows=[json.loads(l) for l in open(path) if l.strip().startswith('{')]
    if not rows: print(path,"empty"); continue
    print(f"--- {path.split('/')[-1]}  ({len(rows)} blocks, {sum(r['games'] for r in rows)} games)")
    for k,null in (("centred",0.0),("vs_base",0.0),("win",0.25)):
        n,m,ci,sd,p=summ([r[k] for r in rows],null)
        print(f"   {k:<8} {m:+8.3f}  95% CI ({m-ci:+7.3f}, {m+ci:+7.3f})  sd {sd:5.2f}  p={p:.2e}  null {null}")

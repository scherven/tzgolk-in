# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a1f60361f3e219e2c.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T23:36:31.840Z Bash -> $SP/sum.py
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $SP/sum.py <<'PY'
import json,sys,glob,math,os
def t95(df):
    # matches record::t_crit_95 closely enough for reporting
    import math
    tbl={1:12.706,2:4.303,3:3.182,4:2.776,5:2.571,10:2.228,20:2.086,30:2.042,60:2.000,120:1.980}
    ks=sorted(tbl)
    for k in ks:
        if df<=k: return tbl[k]
    return 1.960
def summ(path):
    xs=[];ws=[];cs=[];bs=[]
    for l in open(path):
        try: d=json.loads(l)
        except: continue
        xs.append(d["centred"]);ws.append(d["win"]);cs.append(d["cand"]);bs.append(d["base"])
    n=len(xs)
    if n<2: return None
    m=sum(xs)/n
    sd=math.sqrt(sum((x-m)**2 for x in xs)/(n-1))
    ci=t95(n-1)*sd/math.sqrt(n)
    wm=sum(ws)/n
    wsd=math.sqrt(sum((x-wm)**2 for x in ws)/(n-1)); wci=t95(n-1)*wsd/math.sqrt(n)
    return n,m,ci,wm,wci,sum(cs)/n,sum(bs)/n
print(f"{'run':<32} {'blk':>4} {'centred':>8} {'95% CI':>18} {'win':>6} {'sig':>4}")
for p in sorted(sys.argv[1:]):
    r=summ(p)
    if not r: continue
    n,m,ci,wm,wci,c,b=r
    name=os.path.basename(p).replace('.jsonl','')
    sig = "***" if abs(m)>ci else ""
    print(f"{name:<32} {n:>4} {m:>+8.2f} [{m-ci:+7.2f},{m+ci:+7.2f}] {wm:>6.3f} {sig:>4}")
PY
python3 $SP/sum.py $SP/ab/*.jsonl
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a162a80f17c9e919f.jsonl
# line 526, 2026-09-08T04:53:26.339Z (UTC); written by heredoc to $S/mc/sum.py
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Summarise arena run files WITHOUT running the arena.
#
# Two earlier summarisers did run it, and both appended games to the files they
# were reading: the first used the default --seed so every block on file looked
# missing, the second filled the gaps a killed run had left. The block is the
# unit and the statistic is a mean over blocks, so there is nothing here the
# arena needs to compute. Read-only, by construction.
import json,sys,math,os
R="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/mc/runs/"
def t95(df):
    tab={1:12.706,2:4.303,3:3.182,4:2.776,5:2.571,6:2.447,7:2.365,8:2.306,9:2.262,
         10:2.228,12:2.179,15:2.131,20:2.086,25:2.060,30:2.042,40:2.021,60:2.000,120:1.980}
    for k in sorted(tab):
        if df<=k: return tab[k]
    return 1.96
def stat(v):
    n=len(v); m=sum(v)/n
    if n<2: return m,float('inf'),n
    var=sum((x-m)**2 for x in v)/(n-1); se=math.sqrt(var/n)
    return m,t95(n-1)*se,n
print(f"{'run':<26} {'blk':>4} {'centred':>8} {'95% CI':>19} {'win':>6} {'vs_base':>8}")
for f in sys.argv[1:]:
    p=f if os.path.exists(f) else R+f+".jsonl"
    if not os.path.exists(p): print(f"{f:<26}  MISSING"); continue
    # Seeds below 2e6 are junk two broken summarisers appended; see the header.
    b=[json.loads(l) for l in open(p) if l.startswith('{') and json.loads(l)['seed']>=2000000]
    if len(b)<2: print(f"{f:<26} {len(b):>4}  (too few)"); continue
    m,ci,n=stat([x['centred'] for x in b])
    w,_,_=stat([x['win'] for x in b]); vb,_,_=stat([x['vs_base'] for x in b])
    print(f"{os.path.basename(f).replace('.jsonl',''):<26} {n:>4} {m:>+8.2f}   ({m-ci:>+6.2f},{m+ci:>+7.2f}) {w:>6.3f} {vb:>+8.2f}")

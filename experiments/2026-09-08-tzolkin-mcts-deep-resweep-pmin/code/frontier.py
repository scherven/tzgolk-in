# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-ae043faafcbd8e8a9.jsonl
# line 239, 2026-09-08T08:49:28.675Z (UTC); written by heredoc to $S/mc/frontier.py
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Assemble the "best spec at each CPU budget" table.
#   frontier.py  RUN=SPEC=MSPERTURN ...
# Strength is read from the run file the same way mc/sum.py reads it (block is
# the unit, seeds below 2e6 dropped); cost is the measured user CPU passed in.
import json,sys,math,os
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),"runs")
def t95(df):
    tab={1:12.706,2:4.303,3:3.182,4:2.776,5:2.571,6:2.447,7:2.365,8:2.306,9:2.262,
         10:2.228,12:2.179,15:2.131,20:2.086,25:2.060,30:2.042,40:2.021,60:2.000,120:1.980}
    for k in sorted(tab):
        if df<=k: return tab[k]
    return 1.96
def blocks(run):
    p=os.path.join(R,run+".jsonl")
    by={}
    for l in open(p):
        if l.startswith('{'):
            d=json.loads(l)
            if d['seed']>=2000000: by[d['seed']]=d
    return by
rows=[]
for a in sys.argv[1:]:
    run,spec,ms=a.split('=',2)
    b=blocks(run); v=[x['centred'] for x in b.values()]; n=len(v)
    m=sum(v)/n; var=sum((x-m)**2 for x in v)/(n-1); ci=t95(n-1)*math.sqrt(var/n)
    w=sum(x['win'] for x in b.values())/n
    rows.append((float(ms),spec,run,n,m,ci,w))
rows.sort()
ref=rows[0][0]
print(f"{'spec':<34}{'ms/turn':>8}{'x':>7}{'blk':>5}{'centred':>9}{'95% CI':>17}{'win':>7}")
for ms,spec,run,n,m,ci,w in rows:
    print(f"{spec:<34}{ms:>8.1f}{ms/ref:>7.1f}{n:>5}{m:>+9.2f}   ({m-ci:>+5.2f},{m+ci:>+6.2f}){w:>7.3f}")

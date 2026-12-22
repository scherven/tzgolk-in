# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a6061644412431003.jsonl
# line 301, 2026-09-07T19:01:20.291Z (UTC); written by heredoc to $SP/paired.py; version 1 of 1
# (scratchpad file, never committed)
import json,sys,math
def t95(df):
    tab={1:12.706,2:4.303,3:3.182,4:2.776,5:2.571,6:2.447,7:2.365,8:2.306,9:2.262,
         10:2.228,12:2.179,15:2.131,20:2.086,25:2.060,30:2.042,40:2.021,60:2.000,120:1.980}
    for k in sorted(tab):
        if df<=k: return tab[k]
    return 1.96
a={json.loads(l)['seed']:json.loads(l) for l in open(sys.argv[1]) if l.strip().startswith('{')}
b={json.loads(l)['seed']:json.loads(l) for l in open(sys.argv[2]) if l.strip().startswith('{')}
key=sys.argv[3] if len(sys.argv)>3 else 'centred'
common=sorted(set(a)&set(b))
d=[a[s][key]-b[s][key] for s in common]
n=len(d); m=sum(d)/n
var=sum((x-m)**2 for x in d)/(n-1); sd=math.sqrt(var); se=sd/math.sqrt(n); ci=t95(n-1)*se
t=m/se if se>0 else 0
p=math.erfc(abs(t)/math.sqrt(2))
print(f"paired {key}: A-B = {m:+.3f}  95% CI ({m-ci:+.3f}, {m+ci:+.3f})  n={n} shared seeds  p={p:.3f}")

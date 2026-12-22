#!/usr/bin/env python3
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-acd4a7d1c73e153c8.jsonl
# line 241, 2026-09-07T22:46:39.630Z (UTC); written by heredoc to $D/an.py; version 1 of 1
# (scratchpad file, never committed)
"""Block-level summary of an arena JSONL. The block is the independent unit."""
import json, math, sys

def summ(path):
    rows=[]
    for line in open(path):
        line=line.strip()
        if not line or not line.startswith('{'): continue
        try: rows.append(json.loads(line))
        except Exception: pass
    if not rows: return None
    n=len(rows)
    out={'n':n,'games':sum(r.get('games',4) for r in rows)}
    for k in ('centred','vs_base','win','days'):
        v=[r[k] for r in rows if k in r]
        if not v: continue
        m=sum(v)/len(v)
        sd=math.sqrt(sum((x-m)**2 for x in v)/(len(v)-1)) if len(v)>1 else 0.0
        se=sd/math.sqrt(len(v)) if len(v) else 0.0
        out[k]=(m,m-1.96*se,m+1.96*se,sd,se)
    return out

for p in sys.argv[1:]:
    s=summ(p)
    name=p.split('/')[-1]
    if not s: print(f"{name:<34} (no blocks yet)"); continue
    c=s.get('centred'); w=s.get('win')
    # A z on the block mean; blocks are the independent unit, so n is blocks.
    z = c[0]/c[4] if c and c[4]>0 else 0.0
    # two-sided normal p
    p2 = math.erfc(abs(z)/math.sqrt(2))
    print(f"{name:<34} n={s['n']:>4} blocks ({s['games']:>4} games)  "
          f"centred {c[0]:+7.3f} [{c[1]:+7.3f},{c[2]:+7.3f}]  sd {c[3]:5.2f}  z={z:+6.2f} p={p2:.2g}  "
          f"win {100*w[0]:5.1f}% [{100*w[1]:5.1f},{100*w[2]:5.1f}] (null 25.0)")

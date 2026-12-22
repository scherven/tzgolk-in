#!/usr/bin/env python3
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a4ed4fe3d8833e5fe.jsonl
# line 256, 2026-09-08T04:53:14.925Z (UTC); written by heredoc to $SC/arenabench.py
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
"""Interleaved user-CPU comparison of pinned arena binaries at a fixed spec.

Generation output is bit-identical across these builds, so the games played are
the same games; the only thing that can differ is how long they take.
"""
import subprocess, sys, os, statistics, re, json, time
rounds=int(sys.argv[1]); bins=sys.argv[2:]
games=os.environ.get("GAMES","8")
spec=os.environ.get("SPEC","mcts:512:heuristic:quality")
base=os.environ.get("BASE","heuristic:32")
thr=os.environ.get("THREADS","4")
out={b:[] for b in bins}
log=os.environ["SC"]+"/arena_cpu.jsonl"
for r in range(rounds):
    for b in bins:
        o=os.environ["SC"]+f"/ab_{os.path.basename(b)}_{r}.jsonl"
        if os.path.exists(o): os.remove(o)
        p=subprocess.run(["/usr/bin/time",b,"--candidate",spec,"--baseline",base,
                          "--games",games,"--threads",thr,"--quiet","--out",o],
                         cwd="/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs",
                         capture_output=True,text=True)
        t=p.stdout+p.stderr
        m=re.search(r"([\d.]+)\s+user",t)
        u=float(m.group(1)) if m else float("nan")
        sc=re.search(r"centred[^\n]*",t)
        out[b].append(u)
        print(f"r{r+1} {os.path.basename(b)} user={u}", flush=True)
        open(log,"a").write(json.dumps({"bin":os.path.basename(b),"user":u,"spec":spec,"games":games})+"\n")
print("---- summary (user CPU s) ----")
first=None
for b in bins:
    v=out[b]; m=statistics.median(v)
    if first is None: first=m
    print(f"{os.path.basename(b):12s} n={len(v)} median={m:.2f} min={min(v):.2f} max={max(v):.2f} vs-first={first/m:.3f}x")

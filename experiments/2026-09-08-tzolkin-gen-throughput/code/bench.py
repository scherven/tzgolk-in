#!/usr/bin/env python3
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a4ed4fe3d8833e5fe.jsonl
# line 200, 2026-09-08T04:26:07.407Z (UTC); written by heredoc to $SC/bench.py
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
"""Interleaved user-CPU A/B of pinned movestats binaries.

Wall clock is a lie on this box (docs/OVERNIGHT.md); /usr/bin/time user CPU is
the number. Variants run round-robin so any drift in machine load hits all of
them equally, and the checksum is printed so a variant that changed the answer
is impossible to miss.
"""
import subprocess, sys, os, statistics, re, json
rounds = int(sys.argv[1]); bins = sys.argv[2:]
env = dict(os.environ, GENBENCH="1", DESCENTS=os.environ.get("DESCENTS","4"),
           REPS=os.environ.get("REPS","120"))
games = os.environ.get("GAMES","24")
acc = {b: [] for b in bins}
cks = {b: set() for b in bins}
state = "/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/gen/bench_state.jsonl"
for r in range(rounds):
    for b in bins:
        p = subprocess.run(["/usr/bin/time", b, games, "heuristic:32"],
                           cwd="/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs",
                           capture_output=True, text=True, env=env)
        out = p.stdout + p.stderr
        m = re.search(r"([\d.]+)\s+user", out)
        u = float(m.group(1)) if m else float("nan")
        ck = re.search(r"cfw=([0-9a-f]+) cat=([0-9a-f]+)", out)
        ckv = ck.group(0) if ck else "??"
        acc[b].append(u); cks[b].add(ckv)
        line = f"r{r+1} {os.path.basename(b)} user={u} {ckv}"
        print(line, flush=True)
        with open(state, "a") as f:
            f.write(json.dumps({"bin": os.path.basename(b), "user": u, "ck": ckv})+"\n")
print("---- summary (user CPU s) ----")
base = None
for b in bins:
    v = acc[b]; m = statistics.median(v)
    if base is None: base = m
    print(f"{os.path.basename(b):10s} n={len(v)} median={m:.2f} mean={statistics.mean(v):.2f} "
          f"min={min(v):.2f} max={max(v):.2f} vs-first={base/m:.3f}x  ck={'|'.join(sorted(cks[b]))}")

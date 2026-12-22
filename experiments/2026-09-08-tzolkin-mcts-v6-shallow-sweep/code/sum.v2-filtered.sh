#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a162a80f17c9e919f.jsonl
# line 498, 2026-09-08T04:51:03.967Z (UTC); written by heredoc to $S/mc/sum.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Summarise arena run files. NEVER points the arena at the real file: an earlier
# version passed the live path with --resume and the default --seed, so the
# arena decided the blocks on file were not the ones it wanted and APPENDED a
# fresh `random` vs `random` run to every file it was asked to read. Summarise a
# filtered copy, and keep only this project's own seed range.
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
T=$(mktemp -d)
printf "%-30s %6s %8s  %-20s %7s\n" run blk centred "95% CI" win
for f in "$@"; do
  p="$S/mc/runs/$f.jsonl"; [ -f "$p" ] || p="$f"
  n0=$(basename "$f" .jsonl)
  [ -f "$p" ] || { printf "%-30s  MISSING\n" "$n0"; continue; }
  c="$T/$n0.jsonl"
  python3 -c "
import json,sys
out=open('$c','w')
for l in open('$p'):
    if l.startswith('{') and json.loads(l)['seed']>=2000000: out.write(l)
"
  n=$(grep -c '^{' "$c" 2>/dev/null || echo 0)
  [ "$n" -gt 1 ] || { printf "%-30s %6s (too few)\n" "$n0" "$n"; continue; }
  $S/mc/bin/arena_v1 --candidate random --baseline random --games $((n*4)) --seed 3000000 \
    --resume --quiet --out "$c" 2>/dev/null > "$T/out.txt"
  python3 - "$n0" "$T/out.txt" <<'PY'
import re,sys
name=sys.argv[1]; t=open(sys.argv[2]).read()
def g(p):
    m=re.search(p,t); return m.groups() if m else None
c=g(r'mean centred score\s+([-\d.]+)\s+\(\s*([-+\d.a-z]+),\s*([-+\d.a-z]+)\)')
w=g(r'win rate\s+([\d.]+)\s+\('); b=g(r'(\d+) blocks /')
print(f"{name:<30} {b[0] if b else '?':>6} {c[0] if c else '?':>8}  ({c[1]:>7},{c[2]:>8})  {w[0] if w else '?':>7}")
PY
done
rm -rf "$T"

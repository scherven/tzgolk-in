#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a162a80f17c9e919f.jsonl
# line 110, 2026-09-08T04:06:50.279Z (UTC); written by heredoc to $S/mc/sum.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Summarise arena run files: blocks, centred score with CI, win rate.
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
printf "%-30s %6s %8s  %-20s %7s\n" run blk centred "95% CI" win
for f in "$@"; do
  p="$S/mc/runs/$f.jsonl"; [ -f "$p" ] || p="$f"
  [ -f "$p" ] || { printf "%-30s  MISSING\n" "$f"; continue; }
  n=$(grep -c '^{' "$p"); [ "$n" -gt 1 ] || { printf "%-30s %6s (too few)\n" "$(basename $f .jsonl)" "$n"; continue; }
  $S/mc/bin/arena_v1 --candidate random --baseline random --games $((n*4)) --resume --quiet --out "$p" 2>/dev/null > /tmp/sum.$$
  python3 - "$(basename $f .jsonl)" /tmp/sum.$$ <<'PY'
import re,sys
name=sys.argv[1]; t=open(sys.argv[2]).read()
def g(pat):
    m=re.search(pat,t); return m.groups() if m else None
c=g(r'mean centred score\s+([-\d.]+)\s+\(\s*([-+\d.a-z]+),\s*([-+\d.a-z]+)\)')
w=g(r'win rate\s+([\d.]+)\s+\(')
b=g(r'(\d+) blocks /')
print(f"{name:<30} {b[0] if b else '?':>6} {c[0] if c else '?':>8}  ({c[1]:>7},{c[2]:>8})  {w[0] if w else '?':>7}")
PY
  rm -f /tmp/sum.$$
done

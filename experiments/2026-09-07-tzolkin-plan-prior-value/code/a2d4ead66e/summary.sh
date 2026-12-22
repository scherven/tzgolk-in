#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 317, 2026-09-07T23:34:55.392Z (UTC); written by heredoc to $R/summary.sh; version 1 of 1
# (scratchpad file, never committed)
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/runs
printf "%-22s %6s %9s %20s %8s\n" arm blocks centred CI win
for f in "$@"; do
  [ -f "$R/$f.jsonl" ] || continue
  ./target/release/planlab duel --blocks 0 --resume --out "$R/$f.jsonl" 2>/dev/null \
  | awk -v n="$f" '
    /blocks /      {b=$2}
    /centred score/{c=$3; ci=$6}
    /win rate/     {w=$3}
    END {printf "%-22s %6s %9s %20s %8s\n", n, b, c, ci, w}'
done

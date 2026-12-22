#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a4ed4fe3d8833e5fe.jsonl
# line 196, 2026-09-08T04:25:16.775Z (UTC); written by heredoc to $SC/bench.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Interleaved user-CPU A/B of pinned movestats binaries.
# usage: bench.sh <rounds> <bin...>
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
R=$1; shift
declare -A acc
for r in $(seq 1 $R); do
  for b in "$@"; do
    o=$( { GENBENCH=1 REPS=${REPS:-120} DESCENTS=4 /usr/bin/time "$b" 24 heuristic:32 >/tmp/gb_$$.txt; } 2>&1 | tail -1 )
    u=$(echo "$o" | awk '{print $3}')
    ck=$(grep -o 'cfw=[0-9a-f]*' /tmp/gb_$$.txt)
    echo "r$r $(basename $b) user=$u $ck"
    acc[$b]="${acc[$b]} $u"
  done
done
echo "---- summary (user CPU s) ----"
for b in "$@"; do
  echo "${acc[$b]}" | tr ' ' '\n' | grep -v '^$' | awk -v n="$(basename $b)" '{s+=$1; a[NR]=$1; if(NR==1||$1<mn)mn=$1; if($1>mx)mx=$1} END {printf "%-8s n=%d mean=%.2f min=%.2f max=%.2f\n", n, NR, s/NR, mn, mx}'
done
rm -f /tmp/gb_$$.txt

#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2302a516aea81354.jsonl
# line 190, 2026-09-09T00:37:00.696Z (UTC); written by heredoc to $S/mc/serial.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Run a set of deep arms ONE AT A TIME, in short chunks, round-robin.
#
# Two 32,768-simulation arenas alive at once get jetsam-killed on this machine
# within 90 s -- and so do system daemons, so it is real pressure and not a
# per-process cap. One at a time survives (a foreground block completed clean).
# Chunking with --resume keeps both arms growing on the SAME seed prefix, which
# is what the paired statistic needs; a killed chunk costs the blocks in flight.
#
#   serial.sh CHUNK OUT1:SPEC1 OUT2:SPEC2 ...
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd $S/mc
CHUNK=$1; shift
LOG=jobs/serial.log
BASE="mcts:2048:heuristic:quality"
say(){ echo "[$(date +%H:%M:%S)] $*" >> $LOG; }
say "SERIAL START chunk=$CHUNK arms: $*"
while true; do
  for arm in "$@"; do
    out="runs/${arm%%:*}.jsonl"; spec="${arm#*:}"
    have=$(grep -c '^{' "$out" 2>/dev/null); have=${have:-0}
    target=$(( have + CHUNK ))
    say "RUN ${arm%%:*} $have -> $target"
    ./bin/arena_v9 --candidate "$spec" --baseline "$BASE" \
      --games $(( target * 4 )) --seed 3000000 --resume --quiet --concurrency 1 \
      --out "$out" >> logs/${arm%%:*}.log 2>&1
    now=$(grep -c '^{' "$out" 2>/dev/null); now=${now:-0}
    say "  -> ${arm%%:*} now $now blocks (exit $?)"
    [ "$now" -le "$have" ] && { say "  no progress; pausing 60s"; sleep 60; }
  done
done

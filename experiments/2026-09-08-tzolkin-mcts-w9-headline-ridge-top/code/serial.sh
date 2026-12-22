#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2302a516aea81354.jsonl
# line 318, 2026-09-09T04:13:14.463Z (UTC); written by heredoc to serial.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Run deep arms ONE AT A TIME on a shared target ladder, so a lagging arm catches
# up and both grow along the SAME seed prefix -- which is what the paired
# statistic needs. Two 32,768-simulation arenas alive at once are jetsam-killed
# on this machine inside 90 s; one at a time survives.
#
#   serial.sh BINARY CHUNK RUNNAME:SPEC ...
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd $S/mc
BIN=$1; CHUNK=$2; shift 2
LOG=jobs/serial.log
BASE="mcts:2048:heuristic:quality"
say(){ echo "[$(date +%H:%M:%S)] $*" >> $LOG; }
blocks(){ local n; n=$(grep -c '^{' "$1" 2>/dev/null); echo "${n:-0}"; }
say "SERIAL START bin=$BIN chunk=$CHUNK arms: $*"
while true; do
  # one ladder for every arm: the target is the leader's count rounded up a chunk
  hi=0
  for arm in "$@"; do h=$(blocks "runs/${arm%%:*}.jsonl"); [ "$h" -gt "$hi" ] && hi=$h; done
  target=$(( (hi / CHUNK + 1) * CHUNK ))
  for arm in "$@"; do
    out="runs/${arm%%:*}.jsonl"; spec="${arm#*:}"
    have=$(blocks "$out")
    [ "$have" -ge "$target" ] && continue
    if pgrep -f -- "--out $out" > /dev/null; then say "ALREADY RUNNING $out"; continue; fi
    say "RUN ${arm%%:*} $have -> $target"
    ./bin/$BIN --candidate "$spec" --baseline "$BASE" \
      --games $(( target * 4 )) --seed 3000000 --resume --quiet --concurrency 2 \
      --out "$out" >> logs/${arm%%:*}.log 2>&1
    now=$(blocks "$out"); say "  -> ${arm%%:*} now $now"
    [ "$now" -le "$have" ] && { say "  no progress; pausing 60s"; sleep 60; }
  done
done

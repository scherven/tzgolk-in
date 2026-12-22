#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2302a516aea81354.jsonl
# line 165, 2026-09-09T00:25:10.469Z (UTC); written by heredoc to $S/mc/supervise.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Keep a set of arena runs alive. Every arm is --resume-safe, so a jetsam kill
# costs the blocks in flight and nothing else; this loop notices the death and
# restarts from the JSONL. One writer per --out, enforced by pgrep.
#
#   supervise.sh JOBFILE       # JOBFILE: one full arena command per line
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd $S/mc
JOBS="$1"; LOG="${JOBS%.txt}.sup.log"
say() { echo "[$(date +%H:%M:%S)] $*" >> "$LOG"; }
avail() { vm_stat | awk '/Pages (free|inactive|speculative|purgeable)/{gsub(/\./,"",$NF); s+=$NF} END{printf "%d", s*16384/1048576}'; }
say "SUPERVISOR START on $JOBS"
while true; do
  pending=0
  while IFS= read -r line; do
    case "$line" in ''|'#'*) continue;; esac
    out=$(sed -n 's/.*--out \([^ ]*\).*/\1/p' <<<"$line")
    games=$(sed -n 's/.*--games \([0-9]*\).*/\1/p' <<<"$line")
    want=$(( games / 4 ))
    have=$(grep -c '^{' "$out" 2>/dev/null); have=${have:-0}
    [ "$have" -ge "$want" ] && continue
    pending=$((pending+1))
    pgrep -f -- "--out $out" > /dev/null && continue
    a=$(avail)
    if [ "$a" -lt 1200 ]; then say "HOLD (avail ${a}MB) $out"; continue; fi
    say "START ($have/$want blocks, avail ${a}MB) $out"
    eval "nohup $line > logs/$(basename ${out%.jsonl}).log 2>&1 &"
    sleep 25
  done < "$JOBS"
  [ "$pending" -eq 0 ] && { say "ALL JOBS COMPLETE"; break; }
  sleep 45
done

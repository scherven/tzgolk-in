#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2302a516aea81354.jsonl
# line 128, 2026-09-09T00:20:04.303Z (UTC); written by heredoc to $S/mc/supervise.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Keep a set of arena runs alive. Every run is --resume-safe, so a jetsam kill
# costs the blocks in flight and nothing else; this loop notices the death and
# restarts from the JSONL. One writer per --out is enforced by pgrep.
#
#   supervise.sh JOBFILE       # JOBFILE: one full arena command per line
# Writes supervise.log. Exits when every job's --games target is on file.
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd $S/mc
JOBS="$1"; LOG="${JOBS%.txt}.sup.log"
say() { echo "[$(date +%H:%M:%S)] $*" >> "$LOG"; }
say "SUPERVISOR START on $JOBS"
while true; do
  alive=0; pending=0
  while IFS= read -r line; do
    case "$line" in ''|'#'*) continue;; esac
    out=$(sed -n 's/.*--out \([^ ]*\).*/\1/p' <<<"$line")
    games=$(sed -n 's/.*--games \([0-9]*\).*/\1/p' <<<"$line")
    want=$(( games / 4 ))
    have=$(grep -c '^{' "$out" 2>/dev/null || echo 0)
    if [ "$have" -ge "$want" ]; then continue; fi
    pending=$((pending+1))
    if pgrep -f -- "--out $out" > /dev/null; then alive=$((alive+1)); continue; fi
    # Free memory gate: do not start a new deep run into a wall.
    free=$(vm_stat | awk '/Pages free/{gsub(/\./,"",$3); print $3*16384/1048576}')
    if [ "${free%.*}" -lt 250 ]; then say "HOLD (free ${free%.*}MB) $out"; continue; fi
    say "START ($have/$want blocks, free ${free%.*}MB) $out"
    eval "nohup $line > logs/$(basename ${out%.jsonl}).log 2>&1 &"
    sleep 20
  done < "$JOBS"
  if [ "$pending" -eq 0 ]; then say "ALL JOBS COMPLETE"; break; fi
  sleep 60
done

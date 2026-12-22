#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a162a80f17c9e919f.jsonl
# line 130, 2026-09-08T04:09:13.926Z (UTC); written by heredoc to $S/mc/lane.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Run a job file (one shell command per line; blank and #-lines skipped) with a
# job-level concurrency limit. macOS xargs -I caps the replacement string at
# ~255 chars and these lines are 600, so this is a plain bash semaphore.
# Every job is --resume-safe: a kill loses at most the blocks in flight.
JOBS="$1"; PAR="${2:-2}"; LOG="${JOBS%.txt}.log"
run() { echo "[$(date +%H:%M:%S)] START $1" >> "$LOG"; eval "$1"; echo "[$(date +%H:%M:%S)] DONE  $1" >> "$LOG"; }
n=0
while IFS= read -r line; do
  case "$line" in ''|'#'*) continue;; esac
  while [ "$(jobs -rp | wc -l)" -ge "$PAR" ]; do wait -n 2>/dev/null || sleep 5; done
  run "$line" &
  n=$((n+1))
done < "$JOBS"
wait
echo "[$(date +%H:%M:%S)] LANE COMPLETE $JOBS ($n jobs)" >> "$LOG"

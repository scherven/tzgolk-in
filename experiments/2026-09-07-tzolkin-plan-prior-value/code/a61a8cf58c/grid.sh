#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a61a8cf58ce1374a3.jsonl
# line 249, 2026-09-07T19:18:26.997Z (UTC); written by heredoc to $SP/grid.sh; version 1 of 1
# (scratchpad file, never committed)
# The three-way split: value head, prior head, both. One pinned binary, one
# seed range, one simulation count on both sides of every duel.
set -u
SP="$(cd "$(dirname "$0")" && pwd)"
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
B=$SP/planlab-pinned
N=${N:-400}
S=${S:-256}
T=${T:-}
run() { name=$1; shift; echo "[$(date +%T)] $name"; $B duel --sims $S --blocks $N --seed 3000000 --resume --out $SP/out/$name.jsonl "$@" >> $SP/out/$name.log 2>&1; }
run ${T}value  --cand-ev plan      --sched refit --reach
run ${T}prior  --cand-ev heuristic --bias 16
run ${T}both   --cand-ev plan      --sched refit --reach --bias 16
run ${T}op-h   --cand-ev heuristic --sched identity --bias-1ply 4
run ${T}op-p   --cand-ev plan      --sched refit --reach --bias-1ply 4
run ${T}null   --cand-ev heuristic
echo "[$(date +%T)] done"

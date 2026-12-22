#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a443ddff75102dbb9.jsonl
# line 260, 2026-09-07T22:50:54.138Z (UTC); written by heredoc to $SP/p2/focus.sh; version 1 of 1
# (scratchpad file, never committed)
# The focus sweep, WITH its null. The earlier sweep ran 0.25/0.5/1.0/2.0 and
# never ran 0, so it could only say which non-zero weight was least bad -- it
# could not say whether the term belongs in the sum at all.
#
# Greedy rather than MCTS on purpose: `focus` is a value-head term and the
# greedy harness has no priors, so this isolates it. The MCTS arm is run
# separately because MCTS is now the primary search.
set -u
SP="$(cd "$(dirname "$0")" && pwd)"
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
B=$SP/planlab-pinned
# Wait out the duel grid: two rayon pools on one machine only costs wall clock,
# but the machine is shared with two other agents' builds.
while pgrep -f "p2/grid.sh" > /dev/null; do sleep 15; done
N=${N:-300}
run() { name=$1; shift; echo "[$(date +%T)] $name"; $B duel --blocks $N --seed 3000000 --resume --out $SP/out/$name.jsonl "$@" >> $SP/out/$name.log 2>&1; }
for f in 0 0.25 0.5 1.0; do
  run gfoc-$f --sims 0 --sched refit --reach --focus $f
done
# And the same question where the search actually is.
for f in 0 0.25 1.0; do
  run mfoc-$f --sims 256 --cand-ev plan --sched refit --reach --focus $f
done
echo "[$(date +%T)] focus done"

#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a443ddff75102dbb9.jsonl
# line 252, 2026-09-07T22:50:04.029Z (UTC); written by heredoc to $SP/p2/grid.sh; version 1 of 1
# (scratchpad file, never committed)
# Every arm on one pinned binary, one seed range, one simulation count on both
# sides. `eval.rs` and `mcts.rs` are being edited under this run, so a rebuild
# mid-grid would make the arms incomparable.
set -u
SP="$(cd "$(dirname "$0")" && pwd)"
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
B=$SP/planlab-pinned
N=${N:-400}
S=${S:-256}
run() { name=$1; shift; echo "[$(date +%T)] $name"; $B duel --blocks $N --seed 3000000 --resume --out $SP/out/$name.jsonl "$@" >> $SP/out/$name.log 2>&1; }

# --- the three-way split, re-measured at HEAD -------------------------------
run null   --sims $S --cand-ev heuristic
run value  --sims $S --cand-ev plan      --sched refit --reach
run prior  --sims $S --cand-ev heuristic --bias 16
run both   --sims $S --cand-ev plan      --sched refit --reach --bias 16

# --- naming the temple: the cheap track -------------------------------------
run prior-named --sims $S --cand-ev heuristic --bias 16 --bias-named
run both-named  --sims $S --cand-ev plan --sched refit --reach --bias 16 --bias-named

# --- naming the temple: the EffectPrice track -------------------------------
run priced-grad  --sims $S --cand-ev heuristic --priced grad
run priced-flat  --sims $S --cand-ev heuristic --priced flat  --priced-w 4
run priced-named --sims $S --cand-ev heuristic --priced named --priced-w 4

echo "[$(date +%T)] done"

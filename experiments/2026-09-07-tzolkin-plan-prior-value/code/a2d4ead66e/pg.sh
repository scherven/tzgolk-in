#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 217, 2026-09-07T23:27:04.618Z (UTC); written by heredoc to $R/pg.sh; version 1 of 1
# (scratchpad file, never committed)
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
B=500
$R/run.sh g-identity   --sims 0 --sched identity --blocks $B
$R/run.sh g-fitted     --sims 0 --sched fitted   --blocks $B
$R/run.sh g-half       --sims 0 --sched half     --blocks $B
$R/run.sh g-refit      --sims 0 --sched refit    --blocks $B
$R/run.sh g-refit-flat --sims 0 --sched refit --flat --blocks $B
# The focus grid, on the value head that wins: `focus` is a term of `raw`, so
# the greedy harness is where it is isolated from every prior.
for F in 0.5 1 2 4 8 16; do
  $R/run.sh g-refit-f$F --sims 0 --sched refit --focus $F --blocks $B
done
$R/run.sh g-refit-reach --sims 0 --sched refit --reach --blocks $B
$R/run.sh g-refit-f4-reach --sims 0 --sched refit --focus 4 --reach --blocks $B

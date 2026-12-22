#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 299, 2026-09-07T23:34:21.515Z (UTC); written by heredoc to $R/p3.sh; version 1 of 1
# (scratchpad file, never committed)
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
# Does the prior's gain survive a bigger budget?  A prior's job is to aim a
# small number of simulations, so the honest generalisation question is whether
# it still pays when PUCT has enough visits to find the edge on its own.
B=100
$R/run.sh s1024-value  --sims 1024 --cand-ev plan --sched refit --blocks $B
$R/run.sh s1024-priors --sims 1024 --cand-ev heuristic --bias 32 --blocks $B
$R/run.sh s1024-both   --sims 1024 --cand-ev plan --sched refit --bias 32 --blocks $B
$R/run.sh s1024-shuf   --sims 1024 --cand-ev heuristic --bias 32 --bias-shuffled --blocks $B
$R/run.sh s64-priors   --sims 64   --cand-ev heuristic --bias 32 --blocks 240
$R/run.sh s64-shuf     --sims 64   --cand-ev heuristic --bias 32 --bias-shuffled --blocks 240

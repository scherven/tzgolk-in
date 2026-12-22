#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 482, 2026-09-07T23:44:25.128Z (UTC); written by heredoc to $R/p6.sh; version 2 of 2
# (scratchpad file, never committed)
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
# The priced arms' two confounds, swept. `--bias K` was swept over 8 rungs, so
# comparing a swept `PlanBias` against a gradient prior at one arbitrary
# temperature and one arbitrary width gate would be a statement about those two
# numbers rather than about either prior.
for T in 8 2 1 0.5 0.25; do
  $R/run.sh priced-grad-t$T --sims 256 --cand-ev heuristic --priced grad --priced-temp $T --blocks 120
done
$R/run.sh priced-grad-m2      --sims 256 --cand-ev heuristic --priced grad --priced-min 2 --blocks 120
$R/run.sh priced-grad-t1-m2   --sims 256 --cand-ev heuristic --priced grad --priced-temp 1 --priced-min 2 --blocks 120
$R/run.sh priced-nam4-t1-m2   --sims 256 --cand-ev heuristic --priced named --priced-w 4 --priced-temp 1 --priced-min 2 --blocks 120

#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 299, 2026-09-07T23:34:21.515Z (UTC); written by heredoc to $R/p4.sh; version 1 of 1
# (scratchpad file, never committed)
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
B=500
for T in 0.25 0.5 0.75 1.25; do
  $R/run.sh g-refit-shrink$T --sims 0 --sched refit --shrink $T --blocks $B
done
$R/run.sh g-fitted-shrink0.25 --sims 0 --sched fitted --shrink 0.25 --blocks $B

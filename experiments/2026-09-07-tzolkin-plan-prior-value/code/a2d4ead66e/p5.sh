#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 321, 2026-09-07T23:35:09.510Z (UTC); written by heredoc to $R/p5.sh; version 1 of 1
# (scratchpad file, never committed)
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
B=500
# Which term of the schedule carries the +18.97?  `--only T` leaves every other
# term at identity, so these six sum to the whole if the terms are separable
# and do not if they are not.
for T in held temple engine board monument starvation; do
  $R/run.sh g-refit-only-$T --sims 0 --sched refit --only $T --blocks $B
done

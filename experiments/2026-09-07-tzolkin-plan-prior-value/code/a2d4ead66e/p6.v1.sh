#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 470, 2026-09-07T23:42:37.353Z (UTC); written by heredoc to $R/p6.sh; version 1 of 2
# (scratchpad file, never committed)
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
# The priced arms' strength knob. `--bias K` was swept over 8 rungs; comparing
# a swept PlanBias against a gradient prior at one arbitrary temperature would
# be a statement about the temperature.
for T in 8 2 1 0.5 0.25; do
  $R/run.sh priced-grad-t$T --sims 256 --cand-ev heuristic --priced grad --priced-temp $T --blocks 120
done

#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 138, 2026-09-07T23:08:02.603Z (UTC); written by heredoc to $R/ksweep.sh; version 1 of 1
# (scratchpad file, never committed)
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
for K in 1 2 4 8 16 32; do
  $R/run.sh bias-h-k$K --sims 256 --cand-ev heuristic --bias $K --blocks 80
done

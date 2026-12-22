#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 267, 2026-09-07T23:32:18.922Z (UTC); written by heredoc to $R/p2.sh; version 1 of 1
# (scratchpad file, never committed)
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
B=240
# --- the three-way split -------------------------------------------------
$R/run.sh sched-refit      --sims 256 --cand-ev plan --sched refit --blocks $B
$R/run.sh bias-h-k32       --sims 256 --cand-ev heuristic --bias 32 --blocks $B
$R/run.sh split-both-k32   --sims 256 --cand-ev plan --sched refit --bias 32 --blocks $B
# --- the two controls on the prior ---------------------------------------
$R/run.sh blind-h-k32      --sims 256 --cand-ev heuristic --bias 32 --bias-blind    --blocks $B
$R/run.sh shuf-h-k32       --sims 256 --cand-ev heuristic --bias 32 --bias-shuffled --blocks $B
# --- naming the temple, through the cheap seam ---------------------------
$R/run.sh named-h-k32      --sims 256 --cand-ev heuristic --bias 32 --bias-named --blocks $B
$R/run.sh place-h-k32      --sims 256 --cand-ev heuristic --bias 32 --bias-place --blocks $B
# --- naming the temple, against the gradient -----------------------------
$R/run.sh priced-grad      --sims 256 --cand-ev heuristic --priced grad --blocks $B
$R/run.sh priced-flat4     --sims 256 --cand-ev heuristic --priced flat  --priced-w 4 --blocks $B
$R/run.sh priced-nam4      --sims 256 --cand-ev heuristic --priced named --priced-w 4 --blocks $B
$R/run.sh priced-nam12     --sims 256 --cand-ev heuristic --priced named --priced-w 12 --blocks $B
$R/run.sh oneply-t4        --sims 256 --cand-ev heuristic --bias-1ply 4 --blocks $B

#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 191, 2026-09-07T23:26:07.164Z (UTC); written by heredoc to $R/p1.sh; version 1 of 1
# (scratchpad file, never committed)
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
B=120
$R/run.sh bias-h-k64   --sims 256 --cand-ev heuristic --bias 64  --blocks $B
$R/run.sh bias-h-k128  --sims 256 --cand-ev heuristic --bias 128 --blocks $B
$R/run.sh blind-h-k8   --sims 256 --cand-ev heuristic --bias 8  --bias-blind --blocks $B
$R/run.sh blind-h-k32  --sims 256 --cand-ev heuristic --bias 32 --bias-blind --blocks $B
$R/run.sh priced-grad  --sims 256 --cand-ev heuristic --priced grad  --blocks $B
$R/run.sh priced-flat4 --sims 256 --cand-ev heuristic --priced flat  --priced-w 4 --blocks $B
$R/run.sh priced-nam4  --sims 256 --cand-ev heuristic --priced named --priced-w 4 --blocks $B
$R/run.sh oneply-t4    --sims 256 --cand-ev heuristic --bias-1ply 4 --blocks $B

#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a93f06512b13dfdf0.jsonl
# line 172, 2026-09-07T17:44:46.342Z (UTC); written by heredoc to /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/run_arena.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# One arena run per line of the matrix, sequential so wall-clock budgets mean
# something. $1 = tag, $2 = candidate spec, $3 = baseline spec, $4 = games
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
D=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/arena
tag=$1; cand=$2; base=$3; games=$4
echo "############ $tag : $cand  vs  $base ############"
./target/release/arena --candidate "$cand" --baseline "$base" \
  --games "$games" --mode solo --concurrency 12 --quiet \
  --out "$D/$tag.jsonl" --resume 2>&1 | tail -32
echo

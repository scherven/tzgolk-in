#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-aebf491f225386f55.jsonl
# line 129, 2026-09-07T15:11:17.326Z (UTC); written by heredoc to $SP/run.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# usage: run.sh NAME CANDIDATE BASELINE GAMES [CONC]
set -u
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
N=$1; C=$2; B=$3; G=$4; CONC=${5:-12}
./target/release/arena --candidate "$C" --baseline "$B" --games "$G" \
  --concurrency "$CONC" --out "$SP/arena/$N.jsonl" --resume --quiet \
  > "$SP/arena/$N.txt" 2>&1
echo "== $N ($C vs $B) =="
grep -E "blocks /|mean centred|points vs|win rate|STRONGER|WEAKER|NOT DIST|p for centred" "$SP/arena/$N.txt"

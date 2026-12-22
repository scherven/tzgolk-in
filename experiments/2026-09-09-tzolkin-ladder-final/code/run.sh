#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4.jsonl
# line 3779, 2026-09-09T09:04:08.567Z (UTC); written by heredoc to $SP/final/run.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# The headline, on one binary pinned at HEAD, run serially: two 32k arenas
# cannot coexist (measured -- jetsam kills both), and serialising is the only
# thing that works.
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd $SP/final
run () { # name candidate baseline games conc
  echo "=== $1 : $2 vs $3 ($4 games) $(date '+%H:%M') ==="
  ./arena_final --candidate "$2" --baseline "$3" --games "$4" --concurrency "$5" \
    --quiet --resume --out "$SP/final/$1.jsonl" 2>&1 \
    | grep -E "metric|centred|points vs|win rate|candidate mean|STRONGER|WEAKER|NOT DISTING|----|p for centred"
  echo
}
run control     heuristic:full                  heuristic:full 400 6
run champ8192   mcts:8192:heuristic:deeper      heuristic:full 800 6
run champ32768  mcts:32768:heuristic:deeper     heuristic:full 400 2
run champ_vs_old mcts:8192:heuristic:deeper mcts:2048:heuristic:quality 400 6
echo "=== ALL DONE $(date '+%H:%M') ==="

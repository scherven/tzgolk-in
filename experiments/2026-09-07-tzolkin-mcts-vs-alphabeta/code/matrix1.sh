#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a93f06512b13dfdf0.jsonl
# line 228, 2026-09-07T18:02:05.389Z (UTC); written by heredoc to /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/matrix1.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
BAR='minimax:8:200::greedy'
run () {  # tag, candidate
  echo "################ $1 ################"
  $S/bin/arena --candidate "$2" --baseline "$BAR" --games 240 --mode solo \
    --concurrency 12 --quiet --out "$S/arena/$1.jsonl" --resume 2>&1 \
    | grep -E 'candidate :|baseline  :|blocks /|mean centred|points vs|win rate|STRONGER|WEAKER|NOT DISTIN|straddles|excludes|entirely below|would resolve|mean game length'
  echo
}
run d16          'minimax:16:200::greedy'
run capw25       'minimax:8:200::greedy:capw=25'
run d16capw25    'minimax:16:200::greedy:capw=25'
run ownwidth     'minimax:8:200::greedy:ownwidth'
echo "ALL DONE"

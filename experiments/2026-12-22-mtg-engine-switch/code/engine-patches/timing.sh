#!/bin/bash
# timing.sh BIN...: aky-time of each in turn, 9 rounds, one thread; the lowest user time per game of each
S=/private/tmp/claude-501/s/891920145250/scratchpad/engine2; cd $S; rm -f tm.*
for r in 1 2 3 4 5 6 7 8 9; do for b in "$@"; do
  for w in "games random random 3000 1 5" "games greedy greedy 400 1 5" "look 150 5"; do
    k=$(echo $w | tr ' ' '-'); bin/$b d200.jsonl $w >> "tm.$b.$k" 2>&1; done; done; done

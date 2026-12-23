#!/bin/bash
# instr.sh BIN...: instructions retired (not disturbed by other work on the computer), same games each
cd /private/tmp/claude-501/s/891920145250/scratchpad/engine2; rm -f instr.txt
for w in "games random random 1000 1 5" "games greedy greedy 150 1 5" "look 150 5"; do for b in "$@"; do
  /usr/bin/time -l bin/$b d200.jsonl $w > instr.tmp 2>&1
  n=$(awk '/instructions retired/{print $1/1e9}' instr.tmp)
  echo "$b $w $n" >> instr.txt
done; done

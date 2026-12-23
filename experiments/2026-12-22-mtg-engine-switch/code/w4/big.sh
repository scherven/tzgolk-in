#!/bin/bash
# big.sh: the checks of a few thousand games, in parts, floor players too
export DECKS=/private/tmp/claude-501/s/891920145250/scratchpad/w4game/decks-clean.jsonl
. /private/tmp/claude-501/s/891920145250/scratchpad/w4fin/env.sh
P=$W/aky-play-big; [ -x $P ] || cp $W/aky-play $P
T=$W/${1:-big}; mkdir -p $T
one() { # NAME ARGS
  local n=$1; shift
  [ -s $T/$n.done ] && return
  ( time $SL 1 $P check "$@" --threads 1 ) > $T/$n.txt 2>&1; echo "exit $?" > $T/$n.done
}
one replay-a replay --games 600 --seed 61000
one leaks-a leaks --games 300 --seed 62000
for k in 0 1 2 3 4 5; do one sound-$k sound --games 1000 --seed $((70000 + 1000 * k)); done
one replay-b replay --games 600 --seed 63000 --bots floor_random
one leaks-b leaks --games 300 --seed 64000 --bots floor_random
( $SL 1 $P check reader ) > $T/reader.txt 2>&1
echo ALL >> $T/all.done

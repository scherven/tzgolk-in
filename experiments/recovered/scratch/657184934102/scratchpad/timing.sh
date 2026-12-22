#!/bin/bash
# Replays the same logged games with existing binaries, one process at a time, low priority.
# Each finished run is appended to timing.tsv; a rerun skips what is already there.
OUT=/private/tmp/claude-501/s/657184934102/scratchpad/timing.tsv
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$R/mtg/data.nosync/runs/bridge/decks/current.jsonl MTG_PHASE=$R/mtg/phase.nosync
ITER=$R/mtg/data.nosync/heur-lab/bin/mtg-play7; REL=$R/mtg/target.nosync/release/mtg-play
LOG=$R/mtg/data.nosync/lab/sp-c08/c000/games-01.bin.zst
trap 'kill $P 2>/dev/null; exit 130' INT TERM
run() { # name, binary, args...
  grep -q "^$1	" $OUT 2>/dev/null && return
  T=$(mktemp); O=$(mktemp); n=$1; shift
  nice -n 10 /usr/bin/time -l "$@" > $O 2> $T & P=$!; wait $P
  printf "%s\t%s\t%s\t%s\t%s\n" "$n" "$(awk '/instructions retired/{print $1}' $T)" "$(awk '/cycles elapsed/{print $1}' $T)" "$(awk '/ user /{print $3} / real /{}' $T | head -1)" "$(tr '\n' ' ' < $O | cut -c1-160)" >> $OUT
}
run iter-start-1 $ITER spec
run rel-start-1 $REL spec
run iter-1 $ITER replay-check --log $LOG
run rel-1 $REL replay-check --log $LOG
run iter-nocollect-1 env MIMALLOC_GENERIC_COLLECT=1000000 MIMALLOC_PURGE_DELAY=10000 $ITER replay-check --log $LOG
run iter-2 $ITER replay-check --log $LOG
run rel-2 $REL replay-check --log $LOG
echo finished >> $OUT

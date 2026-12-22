#!/bin/bash
# Arena search:c08@sims=S vs net:c08 on the ladder's seed (9300), few deals,
# with per-game results and game logs (actions) so runs can be diffed.
# usage: run.sh OUTDIR DEALS TAG:SIMS [TAG:SIMS ...]   (runs in sequence)
set -u
REPO=/Users/simonchervenak/Documents/GitHub/tzgolk-in
OUT=$1; DEALS=$2; shift 2
NET=$REPO/mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$REPO/mtg/data.nosync/runs/bridge/decks/current.jsonl
# mtg-play7 can't read phase's card data after the 12-21 22:14 merge; this is the pre-merge copy.
export MTG_PHASE=$REPO/mtg/data.nosync/lab/phase-data-1216
unset MTG_DECK_MODEL MTG_HUMAN_POOLS MTG_GUESS_DECKS
for ts in "$@"; do
  tag=${ts%%:*}; s=${ts##*:}
  [ -s $OUT/$tag.json ] && continue
  echo "$(date +%T) start $tag sims=$s" >> $OUT/progress.log
  nice -n 15 $REPO/mtg/data.nosync/heur-lab/bin/mtg-play7 arena \
    --a "search:$NET@sims=$s,k=4,end=1,same=1,cs=0.3" --b "net:$NET" \
    --deals $DEALS --players 2 --threads 2 --seed 9300 --quiet \
    --results $OUT/$tag.jsonl --log $OUT/$tag.log.zst > $OUT/$tag.json.tmp 2> $OUT/$tag.err &
  echo $! > $OUT/arena.pid; wait $!; rc=$?
  [ $rc = 0 ] && mv $OUT/$tag.json.tmp $OUT/$tag.json
  echo "$(date +%T) end $tag rc=$rc" >> $OUT/progress.log
  [ $rc = 0 ] || exit $rc
done

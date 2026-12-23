#!/bin/bash
# games.sh NAME A B GAMES SEED: the same players in both engines, for side.py
export DECKS=/private/tmp/claude-501/s/891920145250/scratchpad/w4game/decks-clean.jsonl
. /private/tmp/claude-501/s/891920145250/scratchpad/w4fin/env.sh
# phase's limits by the clock would cut games on a busy computer
export MTG_MAX_GAME_SECS=1000 MTG_MAX_THINKING_SECS=1000
cp $W/aky-play $W/aky-play-$1
for e in aky phase; do
  $SL 1 $W/aky-play-$1 check games --games $4 --seed $5 --threads 1 --a $2 --b $3 --engine $e > $W/games-$1-$e.txt 2>$W/games-$1-$e.err
done
rm $W/aky-play-$1

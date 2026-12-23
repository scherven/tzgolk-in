#!/bin/bash
# chain2.sh: after chain.sh: an old net against the floor in both engines; instructions a game
W=/private/tmp/claude-501/s/891920145250/scratchpad/w4fin
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in
while ! grep -q takes_the_option_before $W/mutres/results.jsonl 2>/dev/null; do sleep 10; done
$W/games.sh net net:$R/mtg/data.nosync/runs/play-steps/nets/i00080.safetensors^4@1 bot:floor 600 90000
export DECKS=/private/tmp/claude-501/s/891920145250/scratchpad/w4game/decks-clean.jsonl
. $W/env.sh
P=$W/aky-play-big
{ echo "bare engine, 4000 games"; $SL 1 /usr/bin/time -l $P speed $DECKS 4000 1 7
  echo "random players, inputs written, 1 round and 1 timed of 2000 games"; $SL 1 /usr/bin/time -l $P check speed --games 2000 --rounds 1 --floor-games 0
  echo "the same with 20 games"; $SL 1 /usr/bin/time -l $P check speed --games 20 --rounds 1 --floor-games 0
  echo "and 200 floor games more"; $SL 1 /usr/bin/time -l $P check speed --games 20 --rounds 1 --floor-games 200; } > $W/instructions.txt 2>&1
echo done >> $W/instructions.txt

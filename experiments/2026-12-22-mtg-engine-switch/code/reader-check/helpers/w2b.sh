#!/bin/bash
# The present code on new phase games, golden file, and the acceptance test.
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg; F=/private/tmp/claude-501/s/891920145250/scratchpad/fin; S=$F/../w2check
D=$R/data.nosync/human/fdn-decks.jsonl; mkdir -p $F/runs
one() { # name set decks obs args
  n=$1; set=$2; decks=$3; obs=$4; shift 4
  [ -s $F/runs/$n.json ] && return
  if [ $obs = 1 ]; then export MTG_COMBAT_OBS=1; else unset MTG_COMBAT_OBS; fi
  $S/enc.sh $set $decks $F/aky-play check encoder --threads 2 "$@" > $F/runs/$n.tmp 2> $F/runs/$n.err; echo "$n exit $? $(tail -1 $F/runs/$n.tmp | cut -c1-200)"
  mv $F/runs/$n.tmp $F/runs/$n.json
}
one fdn-human-plain-102000 FDN $D 0 --games 500 --seed 102000 --bend 1
one dsk-styles-160000 DSK $S/dsk-decks.jsonl 0 --games 500 --seed 160000 --bend 1 --styles 1
one fdn-any-styles-170000-obs FDN $D 1 --games 500 --seed 170000 --bend 1 --styles 1 --any-deck 1
one fdn-human-styles-180000-obs FDN $D 1 --games 500 --seed 180000 --bend 1 --styles 1
one dsk-any-styles-190000-obs DSK $S/dsk-decks.jsonl 1 --games 500 --seed 190000 --bend 1 --styles 1 --any-deck 1
unset MTG_COMBAT_OBS
cp $R/aky/tests/golden/encoder.jsonl $F/golden-was.jsonl
$S/enc.sh FDN $D $F/aky-play check golden --games 400 --threads 2 2>/dev/null | tail -1
echo done

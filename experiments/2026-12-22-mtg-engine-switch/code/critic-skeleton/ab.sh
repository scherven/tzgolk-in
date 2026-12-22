#!/bin/bash
# ab.sh NAME : same arenas with the build before or after 6cb02bb, one thread, so logs are comparable byte for byte.
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; S=/private/tmp/claude-501/s/891920145250/scratchpad/critic-aky
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$R/mtg/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$R/mtg/data.nosync/human/fdn-deck-model.json MTG_PHASE=$R/mtg/phase.nosync
export MTG_MAX_GAME_SECS=1000 MTG_MAX_THINKING_SECS=1000 MTG_FLOOR_QUICK=1
B=$S/bin/mtg-play-$1; O=$S/ab-$1; mkdir -p $O
N=$R/mtg/data.nosync/lab/nets/steps-start.safetensors; M=$R/mtg/data.nosync/lab/nets/avg-1060-1960.safetensors
$B spec > $O/spec.json 2> $O/spec.err; $B entities $O/entities.f32 2> $O/ent.err
run() { nice -n 5 $B arena --a "$2" --b "$3" --deals $4 --threads 1 --seed $5 --quiet --results $O/$1.jsonl --log $O/$1.zst > $O/$1.txt 2>&1; echo "$1 exit $?"; }
run steps "net:$N^1" "net:$N^1" 8 901
run floor "net:$N^4" "net:$M^4" 6 902
run listed "net:$M^0" "bot:heuristic" 8 903
run phase "net:$M^1" "bot:phase" 6 904
run search "search:$M@16" "net:$M" 2 905
echo ABDONE

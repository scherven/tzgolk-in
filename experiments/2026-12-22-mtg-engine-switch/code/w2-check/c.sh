#!/bin/bash
# cargo in my own target folder: c.sh check|test|build args
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg
export CARGO_TARGET_DIR=/private/tmp/claude-501/s/891920145250/scratchpad/w2check/target
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
cmd=$1; shift
exec cargo $cmd --release -p mtg-aky -j 4 "$@"

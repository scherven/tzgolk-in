#!/bin/bash
# aky2.sh LOG [cargo-test-args]: every test of mtg/aky, those that need data too, on the landed engine
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
L=$1; shift
python3 tools/slots.py 2 cargo test --release -p mtg-aky --no-fail-fast "$@" -- --include-ignored --test-threads 1 > $L 2>&1; echo "exit $?" >> $L

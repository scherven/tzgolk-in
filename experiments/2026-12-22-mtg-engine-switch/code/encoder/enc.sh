#!/bin/bash
# enc.sh BIN args: a check with the game's settings
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
exec "$@"

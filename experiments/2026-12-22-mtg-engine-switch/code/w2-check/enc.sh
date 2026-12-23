#!/bin/bash
# enc.sh SET DECKS BIN args
S=/private/tmp/claude-501/s/891920145250/scratchpad/w2check
export MTG_FORMAT=set:$1 MTG_HUMAN_DECKS=$2; shift 2
[ "$MTG_FORMAT" = set:FDN ] && export MTG_DECK_MODEL=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/human/fdn-deck-model.json
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg
exec "$@"

R=/Users/simonchervenak/Documents/GitHub/tzgolk-in
O=/private/tmp/claude-501/s/891920145250/scratchpad/w4game
W=/private/tmp/claude-501/s/891920145250/scratchpad/w4fin
SL="python3 $R/mtg/tools/slots.py"
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=${DECKS:-$R/mtg/data.nosync/human/fdn-decks.jsonl} MTG_DECK_MODEL=$R/mtg/data.nosync/human/fdn-deck-model.json MTG_PHASE=$R/mtg/phase.nosync
cd $R/mtg

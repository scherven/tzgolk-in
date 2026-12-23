kill $SSH_AGENT_PID 2>/dev/null
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
S=/private/tmp/claude-501/s/891920145250/scratchpad/together
slots() { python3 /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/slots.py "$@"; }

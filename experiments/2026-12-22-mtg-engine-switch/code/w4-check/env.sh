kill $SSH_AGENT_PID 2>/dev/null
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in
W=/private/tmp/claude-501/s/891920145250/scratchpad/w4check
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$R/mtg/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$R/mtg/data.nosync/human/fdn-deck-model.json
A=${A:-$W/aky-play}
N4=$R/mtg/data.nosync/runs/mt-a1/nets/i00002.safetensors
N1=$R/mtg/data.nosync/runs/play-steps/nets/i00080.safetensors
O=$W/out

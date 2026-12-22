S=/private/tmp/claude-501/s/891920145250/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
export MTG_FORMAT=set:FDN MTG_DECK_MODEL=$PWD/mtg/data.nosync/human/fdn-deck-model.json MTG_HUMAN_DECKS=$PWD/mtg/data.nosync/runs/floor-overrules-2/decks.jsonl MTG_FLOOR_QUICK=1
N=$PWD/mtg/data.nosync/runs/play-steps/nets/i00080.safetensors
$S/play-p1 arena --a "net:$N^4@1" --b "net:$N^4@1" --deals 200 --threads 1 --seed 3 --quiet > /dev/null 2>&1 &
P=$!
sleep 4
sample $P 25 2 -file $S/sample.txt > /dev/null 2>&1
kill $P

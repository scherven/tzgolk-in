S=/private/tmp/claude-501/s/891920145250/scratchpad; cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
export MTG_FORMAT=set:FDN MTG_DECK_MODEL=$PWD/mtg/data.nosync/human/fdn-deck-model.json MTG_HUMAN_DECKS=$PWD/mtg/data.nosync/runs/floor-overrules-2/decks.jsonl
N=$PWD/mtg/data.nosync/runs/play-steps/nets/i00080.safetensors
for r in 1 2 3; do for q in 1 2 off; do
 m=4; [ $q = off ] && m=1
 /usr/bin/time -p env MTG_FLOOR_QUICK=${q/off/0} $S/play-q3 arena --a net:$N^$m@1 --b net:$N^$m@1 --deals 50 --threads 8 --seed 4$r --quiet 2>$S/tm >/dev/null; echo "round $r level $q $(grep -E 'real|user' $S/tm | tr '\n' ' ')"; done; done

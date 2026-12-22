S=/private/tmp/claude-501/s/891920145250/scratchpad; cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
export MTG_FORMAT=set:FDN MTG_DECK_MODEL=$PWD/mtg/data.nosync/human/fdn-deck-model.json MTG_HUMAN_DECKS=$PWD/mtg/data.nosync/runs/floor-overrules-2/decks.jsonl
N=$PWD/mtg/data.nosync/runs/play-steps/nets/i00080.safetensors
g() { rm -f $S/h-$1-$2-$3.jsonl; MTG_FLOOR_QUICK=$2 timeout 80 $S/$1 arena --a net:$N^4@1 --b net:$N^4@1 --deals 60 --threads 2 --seed 31 --quiet --results $S/h-$1-$2-$3.jsonl >/dev/null 2>&1; echo "$1 level $2 run $3: $(sort $S/h-$1-$2-$3.jsonl | shasum | cut -c1-10) games $(wc -l < $S/h-$1-$2-$3.jsonl) drawn $(grep -c '\[0.0,0.0\]' $S/h-$1-$2-$3.jsonl)"; }
g play-new 1 a & g play-q4 1 a & g play-q4 1 b & g play-q4 2 a & g play-q4 2 b & g play-q4 0 a &
wait

# puz.sh PROGRAM LEVEL
S=/private/tmp/claude-501/s/891920145250/scratchpad; cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
export MTG_FORMAT=set:FDN MTG_DECK_MODEL=$PWD/mtg/data.nosync/human/fdn-deck-model.json MTG_HUMAN_DECKS=$PWD/mtg/data.nosync/runs/floor-overrules-2/decks.jsonl MTG_FLOOR_QUICK=$2
N=$PWD/mtg/data.nosync/runs/play-steps/nets/i00080.safetensors
one() { timeout 100 $1 puzzles --format set:FDN --file mtg/puzzles/$2.json --agents $4 --runs $3 --threads 1 --out-dir $S/z-$2 >/dev/null 2>$S/z-$2.err; echo "$2 $(grep -oE '[0-9]+/[0-9]+ puzzles solved' $S/z-$2.err)"; }
one $1 floor 2 floor & one $1 flash 8 net:play=$N+combat=1+floor & one $1 easy 2 floor & one $1 medium 2 floor & one $1 hard 2 floor & one $1 open 2 floor &
wait

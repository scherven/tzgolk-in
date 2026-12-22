S=/private/tmp/claude-501/s/891920145250/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
export MTG_FORMAT=set:FDN MTG_DECK_MODEL=$PWD/mtg/data.nosync/human/fdn-deck-model.json MTG_HUMAN_DECKS=$PWD/mtg/data.nosync/human/fdn-decks.jsonl MTG_FLOOR_QUICK=1
N=$PWD/mtg/data.nosync/runs/play-steps/nets/i00080.safetensors
P=$PWD/mtg/target.nosync/release/mtg-play
for m in 1 4; do
  D=400; [ $m = 4 ] && D=60
  ( time $P arena --a "net:$N^$m@1" --b "net:$N^$m@1" --deals $D --threads 1 --seed 3 --quiet > $S/compact/arena$m.txt 2>&1 ) 2> $S/compact/time$m.txt &
  sleep 4
  PID=$(pgrep -f "deals $D --threads 1 --seed 3" | tail -1)
  sample $PID 20 -file $S/compact/sample$m.txt > /dev/null 2>&1
  wait
  cat $S/compact/time$m.txt; tail -c 300 $S/compact/arena$m.txt
done

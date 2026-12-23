#!/bin/bash
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; S=/private/tmp/claude-501/s/891920145250/scratchpad/critic-aky; cd $S
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$R/mtg/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$R/mtg/data.nosync/human/fdn-deck-model.json MTG_PHASE=$R/mtg/phase.nosync MTG_MAX_GAME_SECS=1000 MTG_MAX_THINKING_SECS=1000 MTG_FLOOR_QUICK=1
one() { for v in before after; do bin/mtg-play-$v collect --net $2 --games 8 --threads 1 --lanes 4 --seed 5$1 --out t/d-$v-$1 > t/d-$v-$1.txt 2>&1 || echo "$v $1 failed"; done; }
O=$(ls $R/mtg/data.nosync/runs/model-tests*/old.safetensors | tail -1)
one 1 $R/mtg/data.nosync/lab/nets/steps-start.safetensors
one 2 $R/mtg/data.nosync/lab/nets/avg-1060-1960.safetensors
one 3 $O
python3 cmp.py
for i in 1 2 3; do echo "run $i, files that differ before/after:"; diff -rq t/c-before-$i t/c-after-$i; diff -rq t/c-before-$i t/d-before-$i; done
diff t/c-before-1/done t/c-after-1/done
grep -n "HashMap\|HashSet" $R/mtg/ai/src/*.rs | head -30

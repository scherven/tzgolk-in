#!/bin/bash
# Recovered verbatim from mtg/data.nosync/search-eval.sh (data folder, never committed); superseded by the trainctl job mac-search-eval running eval_battery.py on arms.json (uncommitted scratch); copied into this record 2026-12-21.
# Mac: search with the 17Lands deck model, real-games tests (judge mac-play-dense i120).
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
export MTG_DECK_MODEL=$PWD/mtg/data.nosync/human/fdn-deck-model.json
PRE=$PWD/mtg/data.nosync/pretrain/fdn-pick/net.safetensors
J=$PWD/mtg/data.nosync/runs/mac-play-dense/nets/i00120.safetensors
O=mtg/data.nosync/search-eval
mkdir -p $O
for s in 8 32 128; do
  python3.12 mtg/tools/draft_eval.py $O/17l-sims$s "search:$PRE@sims=$s,k=4,end=1,same=1,norm=0.02" $J --play-deals 12000 > $O/17l-sims$s.log 2>&1
done

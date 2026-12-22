#!/bin/bash
# net+floor (old and new program) against the plain net, same seeds and decks. usage: compare.sh OLD NEW DECKS OUT GAMES SEED
OLD=$1; NEW=$2; DECKS=$3; OUT=$4; GAMES=$5; SEED=$6
N=$PWD/data.nosync/runs/play-steps/nets/i00080.safetensors
export MTG_FORMAT=set:FDN MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
mkdir -p "$OUT"
play() { nice -n 10 "$1" games --format set:FDN --a "net:play=$N+combat=1+floor" --b "net:play=$N+combat=1" --decks-a "$DECKS" --decks-b "$DECKS" --games "$GAMES" --seed "$SEED" --threads 4 --out "$OUT/$2.jsonl" > "$OUT/$2.out" 2> "$OUT/$2.err" && touch "$OUT/$2.done"; }
play "$OLD" full & play "$NEW" fixed & wait
tail -n 1 "$OUT/full.out" "$OUT/fixed.out"

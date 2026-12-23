#!/bin/bash
# run.sh OUT: the comparisons of W6's check. About half an hour on three threads.
R=$(cd "$(dirname "$0")/../../../.." && pwd); O=$1; mkdir -p "$O"; cd "$R/mtg"
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
A="nice -n 5 target.nosync/release/aky-play check rules --threads 3"
$A --boards 6000 --seed 100001 > "$O/boards6000.txt" 2> "$O/boards6000.err"
$A --games 1000 --seed 200001 > "$O/games1000.txt" 2> "$O/games1000.err"
$A --games 150 --net "net:data.nosync/runs/model-tests/old.safetensors^4" --seed 300001 > "$O/net150.txt" 2> "$O/net150.err"
# Needs the layer: sure losses against phase's, and what is called lost played on by chance.
MTG_DOOM_SEED=100001 MTG_DOOM_BOARDS=12000 cargo test --release -p mtg-aky -j 4 --test doom -- --ignored --nocapture random > "$O/doom.txt" 2>&1

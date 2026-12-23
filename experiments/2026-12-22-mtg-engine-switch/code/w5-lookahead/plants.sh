#!/bin/bash
# Tries planted errors on tests/floor.rs. First: plant.py REPO/mtg, build
# (cargo test --release -p mtg-aky --test floor --no-run), copy the test program to PROGRAM,
# then plant.py REPO/mtg back. usage: plants.sh PROGRAM OUT N...
cd "$(dirname "$0")/../../../../mtg" || exit 1
prog=$1; out=$2; shift 2; mkdir -p "$out"
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
try() { (cd aky && python3 ../tools/slots.py 2 "$prog" --include-ignored --test-threads 1 "$@" 2>&1); }
for n in "$@"; do
  export PLANT=$n
  try --skip random > "$out/p$n.txt"
  if grep -q FAILED "$out/p$n.txt"; then echo "$n seen by $(grep '^    [a-z_]*$' "$out/p$n.txt" | sort -u | tr '\n' ' ')"
  else BOARDS=60 FROM=1000 try random > "$out/p$n.txt"; echo "$n boards: $(grep '^test result' "$out/p$n.txt" | cut -c14-20)"; fi
done

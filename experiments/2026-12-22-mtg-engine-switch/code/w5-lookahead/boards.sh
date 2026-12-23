#!/bin/bash
# The look-aheads side by side on random boards, 100 at a time. usage: boards.sh OUT FROM...
# Each part writes OUT/rFROM.txt; one that is there and complete is left out, so it can be
# stopped and started again. sum.py OUT/r*.txt adds them up.
cd "$(dirname "$0")/../../../../mtg" || exit 1
out=$1; shift; mkdir -p "$out"
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
for f in "$@"; do
  grep -qs "^test result" "$out/r$f.txt" && continue
  FROM=$f BOARDS=100 python3 tools/slots.py 2 cargo test --release -p mtg-aky --test floor -- --ignored --nocapture --test-threads 1 random > "$out/r$f.txt" 2>&1
  echo "part $f $(date +%T) $(grep '^test result' "$out/r$f.txt" | cut -c1-24)"
done

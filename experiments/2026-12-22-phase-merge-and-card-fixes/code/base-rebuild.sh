#!/bin/bash
# After tzgolk/base moved to the card-fix branch (14c2535128): rebuild mtg's programs, install the matching
# card data (old files kept in lab/phase-data-1221), append new rules tokens, rebuild if any were added.
kill $SSH_AGENT_PID 2>/dev/null
unset MTG_PHASE MTG_FORMAT RUSTFLAGS
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; cd $R/mtg || exit 1
build() { nice -n 15 cargo build --release -p mtg-room -p mtg-ai; }
build || { echo "DONE build failed"; exit 1; }
N=phase-wt.nosync/ori/client/public; K=data.nosync/lab/phase-data-1221/client/public; mkdir -p $K
for f in card-data coverage-data; do
  [ -e $K/$f.json ] || cp -c phase.nosync/client/public/$f.json $K/$f.json || exit 2
  for d in phase.nosync/client/public phase.nosync/data; do cp -c $N/$f.json $d/.$f.new && mv $d/.$f.new $d/$f.json || exit 2; done
done
out=$(target.nosync/release/mtg-cards tokens --append room/rules-tokens.txt) || { echo "DONE tokens failed"; exit 3; }
echo "$out" | tail -40
case "$out" in *": 0 appended"*) ;; *) build || { echo "DONE rebuild failed"; exit 1; } ;; esac
nice -n 15 cargo test --release -p mtg-room -p mtg-ai -- --test-threads 4; rc=$?
for s in ORI FDN DSK; do target.nosync/release/room format --format set:$s | head -4; done
echo "DONE rc=$rc"; exit $rc

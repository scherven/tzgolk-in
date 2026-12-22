#!/bin/bash
# Run the puzzle benchmark (easy/medium/hard) for some agents; copy outputs where the viewer lists them.
# usage: run_puzzles.sh BIN AGENTS RUNS
BIN=${1:-./target.nosync/iter/mtg.exe}; AGENTS=${2:-floor,heuristic}; RUNS=${3:-3}
cd /c/src/tzgolk-in/mtg; export MTG_FORMAT=set:FDN
W=/c/src/tzgolk-in/mtg/data.nosync/runs/floor-puzzles; mkdir -p $W/watch
for lv in easy medium hard; do
  $BIN puzzles --format set:FDN --file puzzles/$lv.json --agents "$AGENTS" --runs $RUNS --threads 14 --out-dir $W/out-$lv 2>&1 | grep -E "^[a-z:=0-9]+ [EMH][0-9]|solved every|rror|panic" | sort | grep -v ": $RUNS/$RUNS"
  for f in $W/out-$lv/puzzles-*.jsonl; do b=$(basename $f .jsonl); cp $f $W/watch/$lv-${b#puzzles-}.jsonl; done
done

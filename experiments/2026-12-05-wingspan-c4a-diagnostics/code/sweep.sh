#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/c4a-diag/sweep.sh (xarena sims sweep driver); never committed; copied by the 2026-12-21 Wingspan backfill
# Search-count sweep: c4a gen 4 vs their net at 0 (raw policy), 8, 32, 200, 800 sims.
# Resumable: xarena skips games already in each .jsonl.
cd "$(dirname "$0")/../../.."
D=data/experiments/c4a-diag
for a in "p0|policy:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/runs/c4a/nets/gen0004.safetensors|100" "s8|mcts:8:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/runs/c4a/nets/gen0004.safetensors,mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3|100" "s32|mcts:32:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/runs/c4a/nets/gen0004.safetensors,mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3|100" "s200|mcts:200:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/runs/c4a/nets/gen0004.safetensors,mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3|100" "s800|mcts:800:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/runs/c4a/nets/gen0004.safetensors,mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3|50"; do
  IFS='|' read n spec pairs <<< "$a"
  [ -f $D/$n.summary.json ] && continue
  echo "== $n" >> $D/sweep.log
  $D/xarena --ours "$spec" --theirs net --pairs $pairs --threads 6 --beta 1 --temp 25 --out $D/$n.jsonl >> $D/sweep.log 2>&1 || exit 1
done
echo done >> $D/sweep.log

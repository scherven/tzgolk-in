#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/ppo1-search/sweep.sh (search sweep driver); never committed; copied by the 2026-12-21 Wingspan backfill
# Search-count sweep: ppo1 iter 425 vs their net at 32, 200, 800 sims (raw policy = eval/i00425).
# Resumable: xarena skips games already in each .jsonl.
cd "$(dirname "$0")/../../.."
D=data/experiments/ppo1-search
X=mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3
for a in "p0|policy:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data.nosync/experiments/ppo1-search/net.safetensors|100" "s32|mcts:32:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data.nosync/experiments/ppo1-search/net.safetensors,$X|100" "s200|mcts:200:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data.nosync/experiments/ppo1-search/net.safetensors,$X|100" "s800|mcts:800:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data.nosync/experiments/ppo1-search/net.safetensors,$X|50"; do
  IFS='|' read n spec pairs <<< "$a"
  [ -f $D/$n.summary.json ] && continue
  echo "== $n $(date +%T)" >> $D/sweep.log
  $D/xarena --ours "$spec" --theirs net --pairs $pairs --threads 6 --beta 1 --temp 25 --out $D/$n.jsonl >> $D/sweep.log 2>&1 || exit 1
done
echo done >> $D/sweep.log

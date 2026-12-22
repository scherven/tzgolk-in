#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/ppo1-final/run.sh (final evaluation arms); never committed; copied by the 2026-12-21 Wingspan backfill
# Final evaluation of annealed ppo1 (i3225) vs their net. Same --seed in every
# arm, so deals pair with base. base = raw argmax policy; s32/s200 = MCTS on
# top of the net; gather/r1/r12/r123/all = gap analysis (their net plays that
# part of our seat). Resumable: xarena skips games already in each .jsonl.
cd "$(dirname "$0")/../../.."
D=data/experiments/ppo1-final
N=$PWD/$D/net.safetensors
X=mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3
GATHER=TakeDice,DrawCards,LayEggs,FoodBonus,CardBonus,EggBonus,OfferBrown,Power\(,EndTurnDiscard
arms=(
  "base|policy:$N|500|"
  "s32|mcts:32:$N,$X|300|"
  "s200|mcts:200:$N,$X|150|"
  "all|policy:$N|300|--handover theirs:4"
  "gather|policy:$N|300|--handover theirs:4 --handover-frames $GATHER"
  "r1|policy:$N|300|--handover theirs:1"
  "r12|policy:$N|300|--handover theirs:2"
  "r123|policy:$N|300|--handover theirs:3"
)
for a in "${arms[@]}"; do
  IFS='|' read n spec pairs extra <<< "$a"
  [ -f $D/$n.summary.json ] && continue
  echo "== $n $(date +%T)" >> $D/log.txt
  $D/xarena --ours "$spec" --theirs net --pairs $pairs --threads 12 --beta 1 --temp 25 $extra --out $D/$n.jsonl >> $D/log.txt 2>&1 || exit 1
done
echo done >> $D/log.txt

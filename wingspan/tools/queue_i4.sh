#!/bin/bash
# I4 (IMPROVEMENT-PLAN.md): do heuristic playouts make rollout search stronger?
# Waits for the frozen benchmark data to finish (it uses the CPU), then:
#   1. Tier 0: playout calibration (bias / variance / speed per playout policy)
#   2. time calibration: the greedy3-playout search's sims count that costs the
#      same time per decision as mcts:200:rollout
#   3. Tier 2 arenas, one seat vs 3 x mcts:200:rollout on paired deals, 200 blocks:
#        g3-eqsims   mcts:200:rollout,greedy3=0      (same simulations)
#        g3-eqtime   mcts:S:rollout,greedy3=0        (same time per decision)
#        g3e10-eqsims mcts:200:rollout,greedy3=0.1   (some randomness in playouts)
# Every step is resumable; rerun the same command after an interruption.
#
#   nohup tools/queue_i4.sh > data/experiments/i4.log 2>&1 &
set -eu
cd "$(dirname "$0")/.."
OUT=data/experiments/i4
mkdir -p "$OUT"
WAIT=data/bench/d_roll_v1/DONE
while [ ! -e "$WAIT" ]; do sleep 60; done
echo "$(date '+%F %T') benchmark done; starting I4"

if [ ! -s "$OUT/playout.json" ]; then
  target/release/calib playout --policies random,greedy,greedy2:0.25,greedy3,greedy3:0.1 \
    --positions 500 --k 64 --source-agent greedy3:0.1 --threads 14 --seed 7 --out "$OUT/playout.json.tmp" \
    > "$OUT/playout.txt" && mv "$OUT/playout.json.tmp" "$OUT/playout.json"
  python3 tools/explog.py add --id I4-T0-playout-calibration --tier 0 \
    --hypothesis "Heuristic playouts predict outcomes with less bias/variance than random playouts" \
    --flag "calib playout" --metric "see note" --decision measured \
    --note "$(head -c 1500 "$OUT/playout.txt" | tr '\n' ' ')" > /dev/null
fi

if [ ! -s "$OUT/time.json" ]; then
  target/release/calib time --agents "mcts:200:rollout" "mcts:200:rollout,greedy3=0" "mcts:200:rollout,greedy3=0.1" \
    --decisions 300 --seed 7 --out "$OUT/time.json.tmp" > "$OUT/time.txt" && mv "$OUT/time.json.tmp" "$OUT/time.json"
fi
EQ=$(python3 -c "
import json; d=json.load(open('$OUT/time.json'))
a=[x for x in d['agents'] if x['agent']=='mcts:200:rollout,greedy3=0'][0]
print(max(16, int(round(a['sims_matching_first_agent']))))")
echo "$(date '+%F %T') equal-time sims for greedy3 playouts: $EQ"

python3 tools/arena_exp.py --name I4-playout --baseline mcts:200:rollout \
  --arm "g3-eqsims=mcts:200:rollout,greedy3=0" \
  --arm "g3-eqtime=mcts:$EQ:rollout,greedy3=0" \
  --arm "g3e10-eqsims=mcts:200:rollout,greedy3=0.1" \
  --blocks 200 --seed 41 --threads 14 --threshold "utility>0" \
  --hypothesis "Heuristic (greedy3) playouts make rollout search stronger than random playouts"
echo "$(date '+%F %T') I4 done"
touch "$OUT/DONE"

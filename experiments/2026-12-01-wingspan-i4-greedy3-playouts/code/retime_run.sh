#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/retime/run.sh (the re-timing job, data.nosync/experiments/retime); never committed; copied by the 2026-12-21 Wingspan backfill
# Re-time greedy3 playouts on the speed build, once the CPU queue (PID $1) ends. Resumable: rerun.
E=$(cd "$(dirname "$0")/.." && pwd); R=$E/tier1/reference/ref.safetensors
while kill -0 "$1" 2>/dev/null; do sleep 30; done
[ -f "$E/retime/time.json" ] && exit 0
sleep 60   # let the last arena's load drain
S=blas=1,fastdet=1
caffeinate -i "$E/night/bin/calib" time --agents \
  "mcts:200:$R,mix=0.5,$S" "mcts:200:$R,mix=0.5,greedy3=0,$S" \
  "mcts:200:$R,mix=0.5" "mcts:200:$R,mix=0.5,greedy3=0" \
  --decisions 300 --seed 7 --out "$E/retime/time.json.tmp" > "$E/retime/time.txt" 2>&1 && mv "$E/retime/time.json.tmp" "$E/retime/time.json"

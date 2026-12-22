#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/ppo1-vs-c4a/run.sh (arena driver); never committed; copied by the 2026-12-21 Wingspan backfill
# ppo1 iter 750 (raw policy) vs c4a gen 7: vs its raw policy, and vs its 200-sim search. Resumable.
cd "$(dirname "$0")"
./arena --candidate policy:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/experiments/ppo1-vs-c4a/ppo1-i750.safetensors --baseline policy:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/runs/c4a/nets/gen0007.safetensors --blocks 200 --players 2 --threads 4 --beta 1 --temp 25 --out pol.jsonl > pol.log 2>&1
./arena --candidate policy:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/experiments/ppo1-vs-c4a/ppo1-i750.safetensors --baseline mcts:200:/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/runs/c4a/nets/gen0007.safetensors,mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3 --blocks 200 --players 2 --threads 4 --beta 1 --temp 25 --out s200.jsonl > s200.log 2>&1
echo done > done

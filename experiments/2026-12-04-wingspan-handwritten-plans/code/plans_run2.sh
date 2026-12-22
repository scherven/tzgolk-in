#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/plans/run2.sh (second plan arena driver (affinity arms)); never committed; copied by the 2026-12-21 Wingspan backfill
# Plans with card affinity (second-order), binary target-plan. Same seeds as run.sh.
cd "$(dirname "$0")/../../.."
E=data/experiments/plans
B=target-plan/release/xarena
N="mcts:200:$PWD/data/runs/c3a/nets/gen0013.safetensors,mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3"
one() { [ -e "$E/$1.summary.json" ] && return; $B --ours "$N$2" --theirs net --pairs 100 --threads 4 --seed 23 --shadow --out "$E/$1.jsonl" > "$E/$1.log" 2>&1; }
one aff1 ",plan=1" & one aff2 ",plan=2" & one aff3 ",plan=3" & wait
one aff4 ",plan=4" & one aff5 ",plan=5" & one aff3s ",plan=3,plank=1.4" & wait

#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/plans/run.sh (plan arena driver); never committed; copied by the 2026-12-21 Wingspan backfill
# Strategy plans vs their net: c3a gen13, seed 23, 100 pairs each, --shadow. Resumable.
cd "$(dirname "$0")/../../.."
E=data/experiments/plans
N="mcts:200:$PWD/data/runs/c3a/nets/gen0013.safetensors,mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3"
one() { [ -e "$E/$1.summary.json" ] && return; target/release/xarena --ours "$N$2" --theirs net --pairs 100 --threads 4 --seed 23 --shadow --out "$E/$1.jsonl" > "$E/$1.log" 2>&1; }
one base "" & one plan1 ",plan=1" & one plan2 ",plan=2" & wait
one plan3 ",plan=3" & one plan4 ",plan=4" & one plan5 ",plan=5" & wait
one plan1s ",plan=1,plank=1.4" & one plan5s ",plan=5,plank=1.4" & wait

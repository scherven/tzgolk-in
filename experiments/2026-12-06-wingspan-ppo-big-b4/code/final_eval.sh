#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/overnight/final_eval.sh (morning evaluation job); never committed; copied by the 2026-12-21 Wingspan backfill
# Morning evaluation: at 07:30, the latest saved net of every ppo* run (raw policy)
# against their net, 200 pairs (400 games) each. Resumable: rerun skips finished games.
cd "$(dirname "$0")/../../.."
D=data/experiments/overnight
until [ "$(date +%H%M)" -ge 0730 ] && [ "$(date +%H%M)" -lt 1200 ]; do sleep 60; done
echo "start $(date +%T)" >> $D/final.log
for r in $(ls -d data/runs/ppo*/ | xargs -n1 basename); do
  n=$(ls data/runs/$r/nets/*.safetensors 2>/dev/null | sort | tail -1); [ -z "$n" ] && continue
  tag=$r-$(basename $n .safetensors); [ -f $D/$tag.summary.json ] && continue
  cp $n $D/$tag.safetensors
  echo "== $tag $(date +%T)" >> $D/final.log
  $D/xarena --ours "policy:$PWD/$D/$tag.safetensors" --theirs net --pairs 200 --threads 4 --beta 1 --temp 25 --out $D/$tag.jsonl >> $D/final.log 2>&1
done
echo "done $(date +%T)" >> $D/final.log

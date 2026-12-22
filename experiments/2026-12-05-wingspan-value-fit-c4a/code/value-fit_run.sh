#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/value-fit/run.sh (arm driver); never committed; copied by the 2026-12-21 Wingspan backfill
# Value-head fit arms: from-scratch nets on c4a replay g0006..g0000 (gen 7's
# games g0007 are the test set), c4a's training settings except one change
# per arm. Each arm is resumable (train.py keeps train_state.pt); finished arms
# are skipped. Then eval.py scores every arm by stage.
cd "$(dirname "$0")/../../.."
D=data/experiments/value-fit
R=data/runs/c4a/replay
REP="$R/g0006 $R/g0005 $R/g0004 $R/g0003 $R/g0002 $R/g0001 $R/g0000"
BASE="--batch 512 --lr 0.0003 --wd 0.01 --card-drop 0.7 --drop-mode rescale --value-weight 0.5 --width 256 --blocks 6 --beta 1.0 --temp 25.0 --window 1000000 --window-games 1000000 --val-games 500 --threads 4 --device mps --prefetch 8 --seed 11 --init-seed 11"
arms=(
  "base|--steps 20000"
  "drop0|--steps 20000 --card-drop 0"
  "vw2|--steps 20000 --value-weight 2"
  "pergame|--steps 20000 --value-per-game 1"
  "big|--steps 20000 --width 512 --blocks 8"
  "long|--steps 60000"
)
for a in "${arms[@]}"; do
  n=${a%%|*}; extra=${a#*|}
  [ -f $D/$n/final.pt ] && continue
  echo "== $n $extra $(date '+%T')" >> $D/log.txt
  python3 train/train.py --replay $REP --out $D/$n $BASE $extra >> $D/$n.train.log 2>&1 || { echo "$n failed" >> $D/log.txt; exit 1; }
done
python3 $D/eval.py data/runs/c4a/work/gen0007/final.pt $D/*/final.pt --games 3000 --json $D/eval.json > $D/eval.txt 2>&1
echo "done $(date '+%T')" >> $D/log.txt

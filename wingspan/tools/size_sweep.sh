#!/bin/bash
# Offline net-size sweep on a run's own self-play replay (pure self-play data).
# Trains each arm from scratch on the older generations, tests on the newest
# full generation, exports a safetensors per arm.
#
#   tools/size_sweep.sh RUN TEST_GEN OUTDIR STEPS "w128b3 w256b6 ..." [extra train.py flags...]
#
# Resumable: an arm whose net.safetensors exists is skipped; Ctrl-C stops
# after train.py saves its checkpoint (train.py handles SIGINT).
set -euo pipefail
cd "$(dirname "$0")/.."
RUN=$1; TEST=$2; OUT=$3; STEPS=$4; ARMS=$5; shift 5
PY=../rs/train/.venv/bin/python
R=data/runs/$RUN/replay
TRAIN_DIRS=$(for k in $(seq $((TEST - 1)) -1 0); do printf "%s/g%04d " "$R" "$k"; done)
mkdir -p "$OUT"
for arm in $ARMS; do
  w=${arm#w}; w=${w%b*}; b=${arm#*b}
  d=$OUT/$arm
  if [ -e "$d/net.safetensors" ]; then echo "$arm: done"; continue; fi
  mkdir -p "$d"
  echo "$(date '+%F %T') $arm: training ($STEPS steps)"
  $PY train/train.py --replay $TRAIN_DIRS --test-dir "$(printf "%s/g%04d" "$R" "$TEST")" \
    --out "$d" --steps "$STEPS" --batch 512 --lr 3e-4 --wd 0.01 --card-drop 0.7 --drop-mode rescale \
    --value-weight 0.5 --width "$w" --blocks "$b" --beta 0.3 --temp 8.0 --threads 4 --seed 1 --init-seed 1 \
    --window-games 40000 --val-games 500 --device mps --prefetch 8 "$@" > "$d/train.log" 2>&1
  $PY train/export.py "$d/final.pt" "$d/net.safetensors" --note "size sweep $RUN $arm" > /dev/null
  echo "$(date '+%F %T') $arm: $(grep -E '"step"' "$d/train.log" | tail -1 | cut -c1-400)"
done

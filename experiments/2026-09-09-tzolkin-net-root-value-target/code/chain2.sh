# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a50a9de5bbb658e7e.jsonl
# subagent 'Resume network training work (session 3, 2026-09-09 21:40-23:09 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-10T02:10:41.206Z Bash toolu_01K1MzrsXiTyQsqQWk2t673N
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $S/logs2/chain2.sh <<'SH'
#!/bin/bash
# Runs after `after-train` (pid $1) finishes. Two SMALL runs on the full buffer,
# 4,500 steps each (~21 min), that between them separate three things:
#   p4500   SMALL 4500 steps, 688k records, value_mix 0.0   (already exists)
#   sfull   SMALL 4500 steps, 1.58M records, value_mix 0.0  <- isolates the data
#   srv     SMALL 4500 steps, 1.58M records, value_mix 1.0  <- isolates the target
# Everything is written as it goes; a kill loses at most one run.
set -u
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
K=$R/data/net/ckpt
H=$R/data/replay-champ/gen0020-007-20260910T001923Z.tzr
PID=$1
while kill -0 "$PID" 2>/dev/null; do sleep 30; done
cd $R || exit 1
export OMP_NUM_THREADS=4 MKL_NUM_THREADS=4
run () {  # run <outdir> <mix> <tag>
  mkdir -p "$1"
  nice -n 12 train/.venv/bin/python train/train.py \
    --replay $S/replay7 --out "$1" --gen 1 --steps 4500 --size small \
    --batch 1024 --holdout 0.05 --eval-every 500 --eval-batches 8 \
    --value-mix "$2" > $S/logs2/train-$3.log 2>&1
  train/.venv/bin/python train/export.py --ckpt "$1/gen0001" \
    --out $K/$3.safetensors >> $S/logs2/train-$3.log 2>&1
  echo "$3 done $(date +%H:%M)" >> $S/logs2/chain2.out
}
echo "chain2 start $(date +%H:%M)" > $S/logs2/chain2.out
run $S/ckpt6 0.0 sfull
run $S/ckpt7 1.0 srv
{
echo "===== VALUE, gen0020-007 (unseen by all) ====="
nice -n 15 $S/bin3/valprobe $H 15000 heuristic \
  $K/p2000.safetensors@0.5 $K/p4500.safetensors@0.5 \
  $K/sfull.safetensors@0.5 $K/srv.safetensors@0.5 \
  $K/srv.safetensors@0.0 $K/sfull.safetensors@0.0 2>&1
echo
echo "===== POLICY, same shard ====="
VALPROBE_POLICY=1 nice -n 15 $S/bin3/valprobe $H 15000 \
  $K/p4500.safetensors $K/sfull.safetensors $K/srv.safetensors 2>&1
} | sed -E "s#$K/##g" >> $S/logs2/chain2.out 2>&1
echo "DONE $(date +%H:%M)" >> $S/logs2/chain2.out
SH
chmod +x $S/logs2/chain2.sh
nohup $S/logs2/chain2.sh 46855 > /dev/null 2>&1 &
echo "chain2 pid $!"
echo "chain2  $! -> $S/logs2/chain2.out (after after-train: SMALL x2 on the full buffer, mix 0.0 and 1.0, then probe)" >> $S/logs2/PIDS
tail -4 $S/logs2/PIDS

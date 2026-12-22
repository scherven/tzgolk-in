# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a50a9de5bbb658e7e.jsonl
# subagent 'Resume network training work (session 3, 2026-09-09 21:40-23:09 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-10T02:04:42.093Z Bash toolu_01AiwSTtfbcxpobuta14Yv7h
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $S/logs2/after-train.sh <<'SH'
#!/bin/bash
# Waits for train-full (pid $1) to exit, then exports and probes on gen0020-007
# -- the shard no checkpoint in the comparison has seen. Writes everything to
# disk as it goes so a usage-limit kill loses nothing.
set -u
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
K=$R/data/net/ckpt
H=$R/data/replay-champ/gen0020-007-20260910T001923Z.tzr
PID=$1
while kill -0 "$PID" 2>/dev/null; do sleep 30; done
date +%H:%M > $S/logs2/after-train.out
cd $R || exit 1
train/.venv/bin/python train/export.py --ckpt $S/ckpt5/gen0001 \
  --out $K/mfull8000.safetensors >> $S/logs2/after-train.out 2>&1 || exit 1
{
echo "===== VALUE, gen0020-007 (unseen by every checkpoint below) ====="
nice -n 15 $S/bin3/valprobe $H 15000 heuristic \
  $K/p2000.safetensors@0.5 $K/p4500.safetensors@0.5 \
  $K/m8000.safetensors@0.5 $K/mfull8000.safetensors@0.5 2>&1
echo
echo "===== POLICY, same shard ====="
VALPROBE_POLICY=1 nice -n 15 $S/bin3/valprobe $H 15000 \
  $K/p2000.safetensors $K/p4500.safetensors \
  $K/m8000.safetensors $K/mfull8000.safetensors 2>&1
} | sed -E "s#$K/##g" >> $S/logs2/after-train.out 2>&1
echo "DONE $(date +%H:%M)" >> $S/logs2/after-train.out
SH
chmod +x $S/logs2/after-train.sh
nohup $S/logs2/after-train.sh 45096 > /dev/null 2>&1 &
echo "after-train chained, pid $!"
echo "after-train  $! -> $S/logs2/after-train.out (waits on train-full 45096, exports mfull8000, probes shard 007)" >> $S/logs2/PIDS

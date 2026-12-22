# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a0720a46bfcccd2f2.jsonl
# subagent 'Train on champion self-play (session 2, 2026-09-09 16:37-21:20 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-09T20:40:33.031Z Bash toolu_01PgouifeprBq1jUVSFttTwW
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
mkdir -p $S/ckpt2
sed -n '254,266p' train/model.py
echo "=== 100-step timing, from scratch, champion data ==="
/usr/bin/time -l env OMP_NUM_THREADS=3 nice -n 19 train/.venv/bin/python train/train.py \
  --replay $S/champ-frozen --out $S/ckpt2 --gen 900 --steps 100 --size small \
  --holdout 0.05 --log-every 25 2>&1 | grep -Ev '^\s+[0-9]+\s+(page|hard|swap|block|messages|signals|voluntary|involuntary|instructions|cycles)' | tail -25
##### 2026-09-09T20:41:38.809Z Bash toolu_01F71UprMTq4WQKZb6c8dWVD
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
rm -f $S/ckpt2/gen0900*
mkdir -p $S/logs2
nohup env OMP_NUM_THREADS=3 nice -n 10 train/.venv/bin/python train/train.py \
  --replay $S/champ-frozen --out $S/ckpt2 --gen 1 --steps 12000 --size small \
  --holdout 0.05 --batch 1024 --log-every 250 --checkpoint-every 1000 \
  > $S/logs2/train-ch-scratch.log 2>&1 &
echo "PID $!"
##### 2026-09-09T20:45:01.424Z Bash toolu_01W9tSpm2zrsVAeivGLG8WHK
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
mkdir -p $S/logs2
cd $S
nohup nice -n 12 $S/bin3/arena --candidate "mcts:512:heuristic" --baseline "mcts:512:heuristic" \
  --mode solo --games 200 --concurrency 8 --seed 3000000 \
  --out $S/logs2/s2-control.jsonl --resume --quiet > $S/logs2/s2-control.txt 2>&1 &
echo "control PID $!"; sleep 20; wc -l $S/logs2/s2-control.jsonl 2>/dev/null; head -3 $S/logs2/s2-control.txt

# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a0720a46bfcccd2f2.jsonl
# subagent 'Train on champion self-play (session 2, 2026-09-09 16:37-21:20 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-09T20:47:58.467Z Bash toolu_017kWYU9szg8SrZhgDooz4eK
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd $S
nohup nice -n 14 $S/bin3/arena --candidate "mcts:512:$S/ckpt2/smoke.safetensors:deeper,pri=eval" \
  --baseline "mcts:512:heuristic:deeper" --mode solo --games 80 --concurrency 6 --seed 5000000 \
  --out $S/logs2/smoke-pri.jsonl --quiet > $S/logs2/smoke-pri.txt 2>&1 &
echo "pid $!"; sleep 45; head -10 $S/logs2/smoke-pri.txt; python3 $S/logs2/summ.py "$S/logs2/smoke-pri.jsonl"; tail -1 $S/logs2/train-ch-scratch.log
##### 2026-09-09T20:49:40.853Z Bash toolu_01C6dEQXfdy9whq4y19K7HYa
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
pkill -f "logs2/smoke-pri.jsonl" ; sleep 2
echo "--- survivors (expect only selfplay + train) ---"
ps aux | grep -E 'bin3/arena|release/selfplay|train/train.py' | grep -v grep | awk '{print $2, $3"%", $11, $12}'
rm -f $S/logs2/smoke-pri.jsonl
cd $S
nohup $S/bin3/arena --candidate "mcts:512:$S/ckpt2/smoke.safetensors:deeper,pri=eval" \
  --baseline "mcts:512:heuristic:deeper" --mode solo --games 80 --concurrency 6 --seed 5000000 \
  --out $S/logs2/smoke-pri.jsonl --quiet > $S/logs2/smoke-pri.txt 2>&1 &
echo "restarted at nice 0, pid $!"
##### 2026-09-09T20:58:14.791Z Bash toolu_01XYkmCgcz4sSseCndF8CsaL
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
cp target/release/libtzolkin.dylib $S/bin3/libtzolkin.dylib
rm -f $S/ckpt2/gen0001* $S/ckpt2/smoke*
nohup env -u PYTHONPATH OMP_NUM_THREADS=3 TZOLKIN_LIB=$S/bin3/libtzolkin.dylib nice -n 5 train/.venv/bin/python -u train/train.py \
  --replay $S/champ-frozen --out $S/ckpt2 --gen 1 --steps 12000 --size small \
  --holdout 0.05 --batch 1024 --log-every 250 --checkpoint-every 1000 \
  > $S/logs2/train-fix.log 2>&1 &
echo "train pid $!"
echo "=== arena hash now vs pinned ==="
shasum -a 256 target/release/arena $S/bin3/arena | awk '{print $1, $2}'
##### 2026-09-09T21:08:36.314Z Bash toolu_01X3gecw84SrwCjeSJD8ZDCk
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
echo "=== manifest check (tensor names vs net.rs) ==="
(cd train && OMP_NUM_THREADS=2 nice -n 5 .venv/bin/python check_manifest.py --check 2>&1 | tail -6)
echo "=== 60-step trial run with the pointer head ==="
mkdir -p $S/ckpt3
OMP_NUM_THREADS=2 TZOLKIN_LIB=$S/bin3/libtzolkin.dylib nice -n 5 train/.venv/bin/python -u train/train.py \
  --replay $S/champ-frozen --out $S/ckpt3 --gen 901 --steps 60 --size small \
  --holdout 0.05 --batch 512 --log-every 20 2>&1 | tail -12

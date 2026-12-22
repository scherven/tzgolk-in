# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a0720a46bfcccd2f2.jsonl
# subagent 'Train on champion self-play (session 2, 2026-09-09 16:37-21:20 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-09T21:09:22.842Z Bash toolu_012G82xDGGLdMXwikYBX3R4Q
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
tail -2 $S/logs2/train-fix.log
pkill -f "out $S/ckpt2"; sleep 2; ps aux | grep -c "[t]rain/train.py"
rm -rf $S/ckpt3; mkdir -p $S/ckpt3
nohup env OMP_NUM_THREADS=3 TZOLKIN_LIB=$S/bin3/libtzolkin.dylib nice -n 5 train/.venv/bin/python -u train/train.py \
  --replay $S/champ-frozen --out $S/ckpt3 --gen 1 --steps 20000 --size small \
  --holdout 0.05 --batch 1024 --log-every 250 --checkpoint-every 500 \
  > $S/logs2/train-ptr.log 2>&1 &
echo "train-ptr pid $!"
##### 2026-09-09T21:21:08.511Z Bash toolu_0179xxyE3Bez7x8g1Hh1UVXz
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd $S
N=$S/ckpt3/p2000.safetensors
nohup $S/bin3/arena --candidate "mcts:8192:$N@1.0:deeper,pri=eval" --baseline "mcts:8192:heuristic:deeper" \
  --mode solo --games 2000 --concurrency 10 --seed 6000000 --resume \
  --out $S/logs2/p8-prior.jsonl --quiet > $S/logs2/p8-prior.txt 2>&1 &
echo "p8-prior $!"
nohup $S/bin3/arena --candidate "mcts:2048:$N@1.0:cp=0.06,pri=eval" --baseline "mcts:2048:heuristic:cp=0.06" \
  --mode solo --games 2000 --concurrency 10 --seed 7000000 --resume \
  --out $S/logs2/p2-prior.jsonl --quiet > $S/logs2/p2-prior.txt 2>&1 &
echo "p2-prior $!"
sleep 30; head -5 $S/logs2/p8-prior.txt; head -5 $S/logs2/p2-prior.txt; top -l 1 -n 0 2>/dev/null | grep -i PhysMem; ps aux | grep "[b]in3/arena" | awk '{print $3"%", int($6/1024)"MB"}'
##### 2026-09-09T21:29:19.334Z Bash toolu_01UqK54cmcUAgyvD2yJ9Etr5
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
top -l 1 -n 0 2>/dev/null | grep -i PhysMem
nohup $S/bin3/arena --candidate "mcts:512:$S/ckpt3/p2000.safetensors:deeper,pri=eval" \
  --baseline "mcts:512:heuristic:deeper" --mode solo --games 200 --concurrency 4 --seed 5000000 \
  --out $S/logs2/smoke2-pri.jsonl --quiet > $S/logs2/smoke2-pri.txt 2>&1 &
echo "smoke2 $!"
##### 2026-09-09T22:12:09.360Z Bash toolu_01XJmEBHcdPpef3rSZo2rkXa
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
python3 $S/logs2/summ.py "$S/logs2/p2-prior.jsonl"
kill 2227; sleep 3
python3 $S/logs2/summ.py "$S/logs2/p2-prior.jsonl"
nohup $S/bin3/arena --candidate "mcts:2048:$S/ckpt3/p2000.safetensors@0.5:cp=0.06,pri=eval" \
  --baseline "mcts:2048:heuristic:cp=0.06" --mode solo --games 2000 --concurrency 6 --seed 9000000 --resume \
  --out $S/logs2/f2-full.jsonl --quiet > $S/logs2/f2-full.txt 2>&1 &
echo "f2-full $!"
sed -i '' 's/^p2-prior.*$/p2-prior  STOPPED at 22 blocks/' $S/logs2/PIDS
echo "f2-full   arena   $! -> $S/logs2/f2-full.jsonl" >> $S/logs2/PIDS
cat $S/logs2/PIDS
##### 2026-09-09T22:46:32.304Z Bash toolu_017tD91BHoKJKZZUYGchGwGb
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
nohup $S/bin3/arena --candidate "mcts:2048:heuristic:cp=0.06,pri=eval" \
  --baseline "mcts:2048:heuristic:cp=0.06" --mode solo --games 400 --concurrency 6 --seed 12000000 --resume \
  --out $S/logs2/u2-uniform.jsonl --quiet > $S/logs2/u2-uniform.txt 2>&1 &
echo "u2-uniform $! -- the control: pri=eval on the HEURISTIC backend is a UNIFORM prior"
echo "u2-uniform arena $! -> $S/logs2/u2-uniform.jsonl" >> $S/logs2/PIDS
head -4 $S/logs2/u2-uniform.txt 2>/dev/null; sleep 20; head -5 $S/logs2/u2-uniform.txt

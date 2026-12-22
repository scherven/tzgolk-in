# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a0720a46bfcccd2f2.jsonl
# subagent 'Train on champion self-play (session 2, 2026-09-09 16:37-21:20 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-09T21:33:44.219Z Bash toolu_01Txa75yXpLG9ui5mKBFy5P7
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
tail -1 $S/logs2/train-ptr.log
kill -INT 99954; sleep 12; tail -3 $S/logs2/train-ptr.log; ps aux | grep -c "[t]rain/train.py"
cp $S/ckpt3/gen0001.pt $S/ckpt3/small-final.pt; cp $S/ckpt3/gen0001.json $S/ckpt3/small-final.json 2>/dev/null
mkdir -p $S/ckpt4
nohup env OMP_NUM_THREADS=3 TZOLKIN_LIB=$S/bin3/libtzolkin.dylib nice -n 5 train/.venv/bin/python -u train/train.py \
  --replay $S/champ-frozen --out $S/ckpt4 --gen 1 --steps 8000 --size main \
  --holdout 0.05 --batch 1024 --log-every 250 --checkpoint-every 500 \
  > $S/logs2/train-main.log 2>&1 &
echo "train-main $!"
##### 2026-09-10T00:13:51.597Z Bash toolu_01CfuT1deMKEZJtoiaLybvDN
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
kill 14166; sleep 2; python3 $S/logs2/summ.py "$S/logs2/l8-ladder.jsonl"
sed -i '' 's/^l8-ladder.*$/l8-ladder STOPPED at 8 blocks/' $S/logs2/PIDS
nohup $S/bin3/arena --candidate "mcts:8192:$S/ckpt4/m8000.safetensors@0.5:deeper,pri=eval" \
  --baseline "mcts:8192:heuristic:deeper" --mode solo --games 800 --concurrency 6 --seed 13000000 --resume \
  --out $S/logs2/m8-main.jsonl --quiet > $S/logs2/m8-main.txt 2>&1 &
echo "m8-main $! (Arch::MAIN, 4.33M params, at the bar)"
echo "m8-main arena $! -> $S/logs2/m8-main.jsonl" >> $S/logs2/PIDS
top -l 1 -n 0 2>/dev/null | grep -i PhysMem
##### 2026-09-10T00:42:27.072Z Bash toolu_011v7ne5yeMKTZWyX7HJwmUz
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
kill 28522; sleep 2
nohup $S/bin3/arena --candidate "mcts:2048:$S/ckpt4/m8000.safetensors@0.5:cp=0.06,pri=eval" \
  --baseline "mcts:2048:heuristic:cp=0.06" --mode solo --games 800 --concurrency 6 --seed 14000000 --resume \
  --out $S/logs2/m2-main.jsonl --quiet > $S/logs2/m2-main.txt 2>&1 &
echo "m2-main $! (MAIN at 2048, directly comparable to f2-full's +14.25)"
sed -i '' 's/^m8-main.*$/m8-main STOPPED (8192 with MAIN is ~2.7h per burst; moved to 2048)/' $S/logs2/PIDS
echo "m2-main arena $! -> $S/logs2/m2-main.jsonl" >> $S/logs2/PIDS
grep "candidate :\|baseline  :" $S/logs2/m2-main.txt 2>/dev/null | sed 's#/private/tmp/[^ :]*/ckpt[0-9]/##'

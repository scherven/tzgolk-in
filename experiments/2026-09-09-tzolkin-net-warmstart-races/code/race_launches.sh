# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a119bbf8c3e864c70.jsonl
# subagent 'Train the network (session 1, 2026-09-09 10:29-14:08 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-09T14:58:52.625Z Bash toolu_01AfEa85JNsGVLnz96dmwgwm
SCRATCH=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
nohup $SCRATCH/race.sh c8-control "mcts:8192:heuristic:deeper" "mcts:8192:heuristic:deeper" 24 6 > $SCRATCH/logs/c8-control.runner 2>&1 &
echo "control pid $!"; sleep 5; head -8 $SCRATCH/logs/c8-control.log
##### 2026-09-09T14:59:04.468Z Bash toolu_0154J4zyvS3toS4X5FQ9b6vj
SCRATCH=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
W=$SCRATCH/ckpt/warm-s2053.safetensors
nohup $SCRATCH/race.sh h8-net "mcts:8192:$W:deeper" "mcts:8192:heuristic:deeper" 400 28 > $SCRATCH/logs/h8-net.runner 2>&1 &
echo "h8 pid $!"
sleep 3
nohup $SCRATCH/race.sh b8-blend07 "mcts:8192:$W@0.7:deeper" "mcts:8192:heuristic:deeper" 400 28 > $SCRATCH/logs/b8-blend07.runner 2>&1 &
echo "b8 pid $!"
sleep 20; head -8 $SCRATCH/logs/h8-net.log; echo "---"; head -8 $SCRATCH/logs/b8-blend07.log
##### 2026-09-09T15:03:12.369Z Bash toolu_01JUaHG3vxi8saxb6zw1Lh7H
SCRATCH=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
pkill -f "c8-control" ; pkill -f "b8-blend07"; sleep 2
ps aux | grep "[b]in2/arena" | awk '{print $2, $12, $13}' | head
# cheap control: identical searching agents, does the harness read zero?
nohup $SCRATCH/race.sh cc-control "mcts:512:heuristic" "mcts:512:heuristic" 200 32 > $SCRATCH/logs/cc-control.runner 2>&1 &
echo "cheap control pid $!"
F=$SCRATCH/ckpt/ft-champ.safetensors
nohup $SCRATCH/race.sh b8-ft05 "mcts:8192:$F@0.5:deeper" "mcts:8192:heuristic:deeper" 400 28 > $SCRATCH/logs/b8-ft05.runner 2>&1 &
echo "b8-ft05 pid $!"
##### 2026-09-09T15:03:53.879Z Bash toolu_01WhZgrKAjVyvPkAAU1rxc9G
SCRATCH=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
W=$SCRATCH/ckpt/warm-s2053.safetensors
F=$SCRATCH/ckpt/ft-champ.safetensors
nohup bash -c "
  while pgrep -f 'cc-control' >/dev/null; do sleep 20; done
  $SCRATCH/race.sh h2-net 'mcts:2048:$W' 'mcts:2048:heuristic' 400 32
  $SCRATCH/race.sh b2-ft05 'mcts:2048:$F@0.5' 'mcts:2048:heuristic' 400 32
" > $SCRATCH/logs/chain2048.log 2>&1 &
echo "chain pid $!"; sleep 30; for f in cc-control h8-net b8-ft05; do echo -n "$f: $(wc -l < $SCRATCH/logs/$f.jsonl 2>/dev/null || echo 0) blk  "; done; echo; uptime
##### 2026-09-09T15:08:50.819Z Bash toolu_01QZkD8PNjDJSqeBkGv2eetv
SCRATCH=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
kill 25597 2>/dev/null   # the 2048 chain launcher
pkill -f "logs/h2-net.jsonl"; sleep 2
ps aux | grep "[b]in2/arena" | awk '{print $2}' | while read p; do ps -p $p -o pid=,command= | cut -c1-160; done
W=$SCRATCH/ckpt/warm-s2053.safetensors
nohup $SCRATCH/race.sh h2-cp "mcts:2048:$W:cp=0.06" "mcts:2048:heuristic:cp=0.06" 400 32 > $SCRATCH/logs/h2-cp.runner 2>&1 &
disown; sleep 15; echo "--- now running:"; ps aux | grep "[b]in2/arena" | awk '{printf "%s %.0fMB\n", $2, $6/1024}'

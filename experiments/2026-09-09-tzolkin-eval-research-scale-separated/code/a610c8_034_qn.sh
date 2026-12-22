# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a610c89b7deabad6f.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T17:38:29.083Z Bash -> $F7/qn.sh
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; F7=$S/f7
$F7/stop.sh
cat > $F7/qn.sh <<'EOF'
#!/bin/bash
F7=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f7
IFS='|' read -r name spec ag blocks base seed <<< "$1"
base=${base:-head}
tag=$(echo $ag | tr -d ':' | tr -d '=' | tr -d '.')
out=$F7/abn/${name}_${tag}.jsonl
export RAYON_NUM_THREADS=${THR:-1}
cd $F7/tree2/rs
for try in $(seq 1 200); do
  have=0; [ -f "$out" ] && have=$(wc -l < "$out" | tr -d ' ')
  [ "$have" -ge "$blocks" ] && { echo "$(date +%H:%M:%S) FULL-N $name $ag n=$have" >> $F7/q.log; exit 0; }
  if ps -Ao args= | grep -F -- "--out $out" | grep -qv grep; then echo "BUSY $name" >> $F7/q.log; exit 3; fi
  echo "$(date +%H:%M:%S) START-N $name | $spec | $ag | $blocks blk (have $have)" >> $F7/q.log
  $F7/evalab-n1 --ab "$spec" --base "$base" --agent $ag --games $((blocks*4)) --out "$out" --resume 2>>$F7/q.err >/dev/null
  sleep 3
done
EOF
cat > $F7/upqn.sh <<'EOF'
#!/bin/bash
F7=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f7
IFS='|' read -r name spec ag blocks base seed <<< "$1"
base=${base:-head}
tag=$(echo $ag | tr -d ':' | tr -d '=' | tr -d '.')
out=$F7/upn/${name}_${tag}.jsonl
export RAYON_NUM_THREADS=${THR:-1}
cd $F7/tree2/rs
for try in $(seq 1 50); do
  have=0; [ -f "$out" ] && have=$(wc -l < "$out" | tr -d ' ')
  [ "$have" -ge "$blocks" ] && exit 0
  if ps -Ao args= | grep -F -- "--out $out" | grep -qv grep; then exit 3; fi
  $F7/evalab-n1 --uptake "$spec" --base "$base" --agent $ag --games $((blocks*4)) --out "$out" 2>>$F7/q.err >/dev/null
  sleep 3
done
EOF
cat > $F7/driven.sh <<'EOF'
#!/bin/bash
F7=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f7
jobs=$1; par=${2:-6}; export THR=${3:-1}; runner=${4:-$F7/qn.sh}
grep -v '^#' "$jobs" | grep -v '^$' | xargs -P $par -n 1 $runner
echo "$(date +%H:%M:%S) ==== $(basename $jobs) DONE ====" >> $F7/q.log
EOF
chmod +x $F7/qn.sh $F7/upqn.sh $F7/driven.sh
mkdir -p $F7/upn
cat > $F7/n1.jobs <<'EOF'
rs015|rs=0.15|greedy:64|800
rs050|rs=0.50|greedy:64|800
rs100|rs=1.0|greedy:64|800
rs000|rs=0.0|greedy:64|800
tk_t5_15|tik5=1.5|greedy:64|800
rs050|rs=0.50|mcts:1024:cp=0.05|150
rs100|rs=1.0|mcts:1024:cp=0.05|150
EOF
cat > $F7/n2.jobs <<'EOF'
up_rs005|rs=0.05|greedy:64|300
up_rs100|rs=1.0|greedy:64|300
EOF
nohup $F7/driven.sh $F7/n1.jobs 7 1 > $F7/logs/n1.log 2>&1 &
sleep 1
nohup $F7/driven.sh $F7/n2.jobs 2 1 $F7/upqn.sh > $F7/logs/n2.log 2>&1 &
sleep 8; ps -eo args= | grep 'evalab-n1' | grep -v grep | grep -oE '\-\-out [^ ]+' | sort | uniq -c | awk '$1>1{print "DUP",$2}'; echo "n-procs $(ps -eo args= | grep -c '[e]valab-n1')"; date +%H:%M
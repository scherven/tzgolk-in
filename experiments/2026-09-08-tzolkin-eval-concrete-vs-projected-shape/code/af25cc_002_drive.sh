# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-af25cc40062a4216b.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T00:17:07.948Z Bash -> $F6/drive.sh
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6; cat > $F6/drive.sh <<'SH'
#!/bin/bash
# drive.sh <jobsfile> <parallel-slots> [threads-per-job]
# jobs file lines: name|spec|agent|blocks[|base[|seed]]
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6
jobs=$1; par=${2:-7}; thr=${3:-2}
grep -v '^#' "$jobs" | grep -v '^$' | \
  xargs -P $par -I{} bash -c 'IFS="|" read -r n s a b base seed <<< "{}"; '"$F6"'/q.sh "$n" "$s" "$a" "$b" "${base:-head}" '"$thr"' "$seed"'
echo "$(date +%H:%M:%S) ==== $(basename $jobs) ALL DONE ====" >> $F6/q.log
SH
chmod +x $F6/drive.sh
cat > $F6/w1.jobs <<'EOF'
w1_temple10|temple=1.0|mcts:1024:cp=0.05|400
w1_temple12|temple=1.2|mcts:1024:cp=0.05|400
w1_monu000|monu=0.0|mcts:1024:cp=0.05|400
w1_monu050|monu=0.5|mcts:1024:cp=0.05|400
w1_held130|held=1.3|mcts:1024:cp=0.05|400
w1_held070|held=0.7|mcts:1024:cp=0.05|400
w1_liq130|liq=1.3|mcts:1024:cp=0.05|400
w1_liq070|liq=0.7|mcts:1024:cp=0.05|400
w1_board090|board=0.9|mcts:1024:cp=0.05|400
w1_board100|board=1.0|mcts:1024:cp=0.05|400
w1_engine130|engine=1.3|mcts:1024:cp=0.05|400
w1_engine070|engine=0.7|mcts:1024:cp=0.05|400
w1_starve070|starve=0.7|mcts:1024:cp=0.05|400
w1_ci030|ci=0.3|mcts:1024:cp=0.05|400
EOF
cat > $F6/w1g.jobs <<'EOF'
w1_temple10|temple=1.0|greedy:64|800
w1_temple12|temple=1.2|greedy:64|800
w1_monu000|monu=0.0|greedy:64|800
w1_monu050|monu=0.5|greedy:64|800
w1_held130|held=1.3|greedy:64|800
w1_held070|held=0.7|greedy:64|800
w1_liq130|liq=1.3|greedy:64|800
w1_liq070|liq=0.7|greedy:64|800
w1_board090|board=0.9|greedy:64|800
w1_board100|board=1.0|greedy:64|800
w1_engine130|engine=1.3|greedy:64|800
w1_engine070|engine=0.7|greedy:64|800
w1_starve070|starve=0.7|greedy:64|800
w1_ci030|ci=0.3|greedy:64|800
w1_null|head|greedy:64|400
EOF
wc -l $F6/w1.jobs $F6/w1g.jobs
# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-af25cc40062a4216b.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T00:42:21.285Z Bash -> $F6/chain.sh
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6; cat > $F6/chain.sh <<'SH'
#!/bin/bash
# Keeps the machine busy without a supervising agent turn: wait until the
# wave-1 deep cells are all at 400 blocks, then run wave 3 (the F31a
# cancelling-pair audit re-run on board=0.8) and wave 4 (the shape controls).
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6
while true; do
  n=$(cat $F6/ab/w1_*_mcts1024cp005.jsonl 2>/dev/null | wc -l)
  [ "$n" -ge 5580 ] && break
  sleep 120
done
echo "$(date +%H:%M:%S) CHAIN: wave1 deep complete, starting wave 4 then wave 3" >> $F6/q.log
$F6/drive.sh $F6/w4g.jobs 3 1
$F6/drive.sh $F6/w4.jobs 3 2
$F6/drive.sh $F6/w3.jobs 7 2
echo "$(date +%H:%M:%S) CHAIN: done" >> $F6/q.log
SH
chmod +x $F6/chain.sh; exec $F6/chain.sh
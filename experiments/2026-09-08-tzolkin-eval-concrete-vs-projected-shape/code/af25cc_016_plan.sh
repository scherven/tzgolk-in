# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-af25cc40062a4216b.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T04:49:45.887Z Bash -> $F6/plan.sh
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6; for f in $F6/ab/*mcts1024cp005.jsonl; do printf "%-34s %s\n" "$(basename $f .jsonl)" "$(wc -l < $f)"; done; cat > $F6/plan.sh <<'SH'
#!/bin/bash
# The whole remaining plan, one driver at a time. Exactly one of these may run:
# two drivers over one jobs list is how four files got two writers at 00:12.
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6
echo "$(date +%H:%M:%S) PLAN: 1/4 w1 deep to 250" >> $F6/q.log
$F6/rdrive.sh $F6/w1r.jobs 5 2
echo "$(date +%H:%M:%S) PLAN: 2/4 w4 shape controls" >> $F6/q.log
$F6/rdrive.sh $F6/w4g.jobs 3 1
$F6/rdrive.sh $F6/w4.jobs 5 2
echo "$(date +%H:%M:%S) PLAN: 3/4 w3 cancelling pairs, deep" >> $F6/q.log
$F6/rdrive.sh $F6/w3r.jobs 5 2
echo "$(date +%H:%M:%S) PLAN: 4/4 shallow leftovers" >> $F6/q.log
$F6/rdrive.sh $F6/w3rest.jobs 4 1
$F6/rdrive.sh $F6/w2b.jobs 4 1
echo "$(date +%H:%M:%S) PLAN: done" >> $F6/q.log
SH
chmod +x $F6/plan.sh; exec $F6/plan.sh
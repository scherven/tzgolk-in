# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-ae01ce444f2e6f686.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T11:15:16.880Z Bash -> $SP/f5/gchain1.sh
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; Q=$SP/f5/q.sh
cat > $SP/f5/gchain1.sh <<EOF
#!/bin/bash
Q=$Q; SP=$SP; B=board=0.8
\$Q gq_temple10 "temple=1.0,\$B" greedy:64 1600 "\$B" \$SP/f3/evalab-p23 2
\$Q gq_monu05   "monu=0.5,\$B"   greedy:64 1600 "\$B" \$SP/f3/evalab-p23 2
\$Q gq_starve07 "starve=0.7,\$B" greedy:64 1600 "\$B" \$SP/f3/evalab-p23 2
echo GCHAIN1DONE >> \$SP/f5/q.log
EOF
cat > $SP/f5/gchain2.sh <<EOF
#!/bin/bash
Q=$Q; SP=$SP; B=board=0.8
\$Q gq_held13   "held=1.3,\$B"   greedy:64 1600 "\$B" \$SP/f3/evalab-p23 2
\$Q gq_ci030    "ci=0.3,\$B"     greedy:64 1600 "\$B" \$SP/f3/evalab-p23 2
\$Q gq_engine07 "engine=0.7,\$B" greedy:64 1600 "\$B" \$SP/f3/evalab-p23 2
echo GCHAIN2DONE >> \$SP/f5/q.log
EOF
chmod +x $SP/f5/gchain1.sh $SP/f5/gchain2.sh
nohup $SP/f5/gchain1.sh >/dev/null 2>&1 &
nohup $SP/f5/gchain2.sh >/dev/null 2>&1 &
nohup $Q dq_engine07 "engine=0.7,board=0.8" mcts:256:cp=0.05 1600 "board=0.8" $SP/f3/evalab-p23 1 >/dev/null 2>&1 &
sleep 3; echo "launched"; ps -eo command | grep -c "evalab-p2[0-9] --ab"
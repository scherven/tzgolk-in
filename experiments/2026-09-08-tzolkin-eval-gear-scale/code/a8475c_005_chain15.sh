# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a8475c00f6a2bb5cd.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T08:52:56.694Z Bash -> $S/f3/chain15.sh
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; cat > $S/f3/chain15.sh <<'EOF'
#!/bin/bash
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
until grep -q ALLDONE $S/f3/wave14.log 2>/dev/null; do sleep 10; done
# The shallow/deep pair, same variants, same seeds, same pinned binary.
GAMES=1600 AGENTS="mcts:256" RAYON_NUM_THREADS=5 $S/f3/run4.sh \
 'm2_null@board=0.5,av=0.2,temple=1.4,rs=0.05,ci=0.0,ceiling' \
 'm2_pal15@pal=1.5' 'm2_chi07@chi=0.7' 'm2_pc@pal=1.5,chi=0.7' \
 'm2_tempo@tempo=0.62' 'm2_board04@board=0.4' 'm2_board06@board=0.6' \
 'm2_temple10@temple=1.0' 'm2_temple18@temple=1.8' \
 >> $S/f3/wave15.log 2>&1
GAMES=1000 AGENTS="mcts:1024:cp=0.05" RAYON_NUM_THREADS=5 $S/f3/run4.sh \
 'm2_null@board=0.5,av=0.2,temple=1.4,rs=0.05,ci=0.0,ceiling' \
 'm2_pal15@pal=1.5' 'm2_chi07@chi=0.7' 'm2_pc@pal=1.5,chi=0.7' \
 'm2_tempo@tempo=0.62' 'm2_board04@board=0.4' 'm2_board06@board=0.6' \
 'm2_temple10@temple=1.0' 'm2_temple18@temple=1.8' \
 >> $S/f3/wave15.log 2>&1
echo CHAIN15DONE >> $S/f3/wave15.log
EOF
chmod +x $S/f3/chain15.sh; nohup $S/f3/chain15.sh >/dev/null 2>&1 & echo chained15; cat $S/f3/wave14.log
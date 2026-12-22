# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a610c89b7deabad6f.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T14:44:28.751Z Bash -> $F7/promise.sh
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; F7=$S/f7; mkdir -p $F7/diag
cat > $F7/promise.sh <<'EOF'
#!/bin/bash
F7=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f7
cd $F7/tree/rs
export RAYON_NUM_THREADS=3
for v in head rs=0.15 rs=0.5 rs=1.0; do
  tag=$(echo $v | tr -d '=.')
  $F7/evalab-r2 --promise --pvar "$v" --corpus 40 --take 4000 > $F7/diag/promise_$tag.txt 2>&1
done
echo DONE >> $F7/diag/promise.done
EOF
chmod +x $F7/promise.sh
nohup $F7/promise.sh > /dev/null 2>&1 &
echo "started $!"
cd $F7/ab && python3 $F7/an.py 'rs*_mcts1024cp005.jsonl'
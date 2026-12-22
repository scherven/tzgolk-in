# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a1f60361f3e219e2c.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T00:40:55.711Z Bash -> $SP/wave10.sh
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $SP/wave10.sh <<'EOF'
#!/bin/bash
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
run() {
  TAG="$(echo $1 | tr -d '=,.+')_$(echo $2 | tr -d ':')"
  ./target/release/evalab --ab "$1" --base head --agent "$2" --games "$3" \
    --out "$SP/ab/${TAG}.jsonl" --resume >/dev/null 2>&1
  echo "done $TAG $3"
}
# action value around the peak, with the double count already removed
for V in "charge,contend,av=0.2" "charge,contend,av=0.6" "charge,contend,av=0.3" "charge,contend,av=0.5"; do
  run "$V" mcts:256 600; run "$V" greedy:64 600
done
# does it hold at four times the search budget, and at four times the blocks?
run "charge,contend,av=0.4" mcts:1024 400
run "charge,contend,av=0.4" mcts:256 2400
run "charge,contend,av=0.4" greedy:64 2400
echo "WAVE10 COMPLETE"
EOF
chmod +x $SP/wave10.sh; $SP/wave10.sh > $SP/wave10.log 2>&1 &
echo launched
# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a1f60361f3e219e2c.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T00:05:04.814Z Bash -> $SP/wave5.sh
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $SP/wave5.sh <<'EOF'
#!/bin/bash
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
run() {
  TAG="$(echo $1 | tr -d '=,.+')_$(echo $2 | tr -d ':')"
  ./target/release/evalab --ab "$1" --base head --agent "$2" --games "$3" \
    --out "$SP/ab/${TAG}.jsonl" --resume >/dev/null 2>&1
  echo "done $TAG $3"
}
# which half of contention does the work
for V in contend-temple contend-monument; do run $V mcts:256 600; run $V greedy:64 600; done
# the two winners together
run "charge,contend" mcts:256 600
run "charge,contend" greedy:64 600
# the confirmation: charge at four times the blocks, and at a different budget
./target/release/evalab --ab charge --base head --agent mcts:256 --games 2400 \
  --out "$SP/ab/charge_mcts256.jsonl" --resume >/dev/null 2>&1; echo "done charge 600 blocks"
./target/release/evalab --ab "charge,contend" --base head --agent mcts:256 --games 2400 \
  --out "$SP/ab/chargecontend_mcts256.jsonl" --resume >/dev/null 2>&1; echo "done charge,contend 600 blocks"
run charge mcts:1024 400
echo "WAVE5 COMPLETE"
EOF
chmod +x $SP/wave5.sh
sleep 420; python3 $SP/sum.py $SP/ab/sweep*.jsonl $SP/ab/derived*.jsonl 2>/dev/null
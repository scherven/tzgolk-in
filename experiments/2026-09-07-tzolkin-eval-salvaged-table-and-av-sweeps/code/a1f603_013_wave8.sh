# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a1f60361f3e219e2c.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T00:21:14.962Z Bash -> $SP/wave8.sh
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
ps aux | grep -c "[e]valab"; cat > $SP/wave8.sh <<'EOF'
#!/bin/bash
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
run() {
  TAG="sweep_$(echo $1 | tr -d '=,.' )_$(echo $2 | tr -d ':')"
  ./target/release/evalab --ab "$1" --base head --agent "$2" --games "$3" \
    --out "$SP/ab/${TAG}.jsonl" --resume >/dev/null 2>&1
  echo "done $TAG"
}
# The ridge: at low action value the tempo optimum moves out, which is what a
# coordinate-wise sweep of either one on its own could not see.
for C in "av=0.2,tempo=0.70" "av=0.0,tempo=0.70" "av=0.4,tempo=0.90" \
         "av=0.2,tempo=0.90" "av=0.0,tempo=1.10" "av=0.6,tempo=0.70"; do
  run "$C" greedy:64 600
  run "$C" mcts:256 600
done
echo "WAVE8 COMPLETE"
EOF
chmod +x $SP/wave8.sh; $SP/wave8.sh > $SP/wave8.log 2>&1 &
echo launched
# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a1f60361f3e219e2c.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T00:13:00.179Z Bash -> $SP/wave6.sh
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $SP/wave6.sh <<'EOF'
#!/bin/bash
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
run() {
  TAG="sweep_$(echo $1 | tr -d '=,.' )_$(echo $2 | tr -d ':')"
  ./target/release/evalab --ab "$1" --base head --agent "$2" --games "$3" \
    --out "$SP/ab/${TAG}.jsonl" --resume >/dev/null 2>&1
  echo "done $TAG"
}
for C in "av=0.0,tempo=0.52" "av=0.2,tempo=0.52" "av=0.6,tempo=0.52" \
         "av=0.4,tempo=0.42" "av=0.4,tempo=0.62"; do
  run "$C" greedy:64 600
  run "$C" mcts:256 600
done
echo "WAVE6 COMPLETE"
EOF
chmod +x $SP/wave6.sh
$SP/wave6.sh > $SP/wave6.log 2>&1 &
echo launched
# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a1f60361f3e219e2c.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T00:03:23.308Z Bash -> $SP/wave3.sh
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $SP/wave3.sh <<'EOF'
#!/bin/bash
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
run() {
  TAG="sweep_$(echo $1 | tr -d '=,.' )_$(echo $2 | tr -d ':')"
  ./target/release/evalab --ab "$1" --base head --agent "$2" --games "$3" \
    --out "$SP/ab/${TAG}.jsonl" --resume >/dev/null 2>&1
  echo "done $TAG"
}
# ACTION_VALUE x TEMPO_PER_ROUND, jointly. HEAD is av=1.2, tempo=0.52.
for C in "av=0.4,tempo=0.52" "av=0.8,tempo=0.52" "av=1.6,tempo=0.52" \
         "av=1.2,tempo=0.35" "av=1.2,tempo=0.70" \
         "av=0.4,tempo=0.35" "av=0.4,tempo=0.70" \
         "av=1.6,tempo=0.35" "av=1.6,tempo=0.70"; do
  run "$C" greedy:64 600
  run "$C" mcts:256 600
done
echo "WAVE3 COMPLETE"
EOF
cat > $SP/wave4.sh <<'EOF'
#!/bin/bash
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
run() {
  TAG="${4:-$1}_$(echo $2 | tr -d ':')"
  ./target/release/evalab --ab "$1" --base head --agent "$2" --games "$3" \
    --out "$SP/ab/${TAG}.jsonl" --resume >/dev/null 2>&1
  echo "done $TAG"
}
# more blocks on the derived decomposition, so the four causes separate
for V in derived derived-floor derived-scaled derived-probed; do run $V greedy:64 600; done
echo "WAVE4 COMPLETE"
EOF
chmod +x $SP/wave3.sh $SP/wave4.sh; echo ok
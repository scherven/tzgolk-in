# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a1f60361f3e219e2c.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T23:38:59.021Z Bash -> $SP/wave2.sh
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $SP/wave2.sh <<'EOF'
#!/bin/bash
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
run() { # variant agent games
  TAG="${1}_$(echo $2 | tr -d ':')"
  ./target/release/evalab --ab "$1" --base head --agent "$2" --games "$3" \
    --out "$SP/ab/${TAG}.jsonl" --resume >/dev/null 2>&1
  echo "done $TAG"
}
# the missing gates, and the mid-turn charge
for V in gates gates+charge; do run $V mcts:256 600; run $V greedy:64 600; done
# the live derived table: one ply only -- at ~78-320 us a call it cannot be run
# at MCTS scale, which is itself the finding.
for V in derived derived-floor derived-scaled derived-probed; do run $V greedy:64 240; done
echo "WAVE2 COMPLETE"
EOF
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
# ACTION_VALUE x TEMPO_PER_ROUND, jointly. HEAD is av=1.2,tempo=0.52.
for AV in 0.0 0.4 0.8 1.6; do
  run "av=$AV,tempo=0.52" mcts:256 600
done
for T in 0.30 0.40 0.70 0.90; do
  run "av=1.2,tempo=$T" mcts:256 600
done
# the off-diagonal, where a coordinate-wise peak can hide a joint one
for C in "av=0.4,tempo=0.30" "av=0.4,tempo=0.70" "av=1.6,tempo=0.30" "av=1.6,tempo=0.70" "av=0.8,tempo=0.40" "av=0.8,tempo=0.70"; do
  run "$C" mcts:256 600
done
echo "WAVE3 COMPLETE"
EOF
chmod +x $SP/wave2.sh $SP/wave3.sh; echo ok
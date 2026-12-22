# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a1f60361f3e219e2c.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T23:32:21.374Z Bash -> $SP/wave1.sh
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
mkdir -p $SP/ab
cat > $SP/wave1.sh <<'EOF'
#!/bin/bash
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
for V in flat derived-static derived-static-scaled charge hand hand2 corn colour contend; do
  for A in mcts:256 greedy:64; do
    TAG="${V}_$(echo $A | tr -d ':')"
    ./target/release/evalab --ab "$V" --base head --agent "$A" --games 600 \
      --out "$SP/ab/${TAG}.jsonl" --resume 2>/dev/null | tail -9
    echo "---- done $TAG ----"
  done
done
echo "WAVE1 COMPLETE"
EOF
chmod +x $SP/wave1.sh
echo ok
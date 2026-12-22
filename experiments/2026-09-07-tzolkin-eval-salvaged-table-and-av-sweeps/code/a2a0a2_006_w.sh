# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a2a0a2e009b6451b5.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T00:53:19.487Z Bash -> "$SP/w.sh"
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > "$SP/w.sh" <<'SH'
#!/bin/bash
# usage: w.sh <logname> <blocks-as-games> <variant> [variant...]
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
LOG="$SP/$1.log"; shift
G="$1"; shift
mkdir -p "$SP/ab"
for V in "$@"; do
  STEM=$(echo "$V" | tr -d '=,.' )
  for A in greedy:64 mcts:256; do
    TAG="${A/:/}"
    OUT="$SP/ab/${STEM}_${TAG}.jsonl"
    if [ -s "$OUT" ] && [ "$(wc -l < "$OUT")" -ge "$((G/4))" ]; then
      echo "skip ${STEM}_${TAG}" >> "$LOG"; continue
    fi
    ./target/release/evalab --ab "$V" --agent "$A" --games "$G" --out "$OUT" --resume >> "$LOG" 2>&1
    echo "---- done ${STEM}_${TAG} $G ----" >> "$LOG"
  done
done
echo "$1 COMPLETE" >> "$LOG"
SH
chmod +x "$SP/w.sh"; echo ok
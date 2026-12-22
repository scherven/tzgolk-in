# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-ac51170af3d8284f3.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T18:14:25.245Z Bash -> "$S/lab/run.sh"
S="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad"; cat > "$S/lab/run.sh" <<'SH'
#!/usr/bin/env bash
# run.sh <candidate-eval.rs> <label> <blocks> [seed] [k]
#
# Blocking, sequential, and it *checks* that the run finished: the previous
# session's numbers were read out of a JSONL a sweep was still appending to, so
# nothing here reports until the file holds exactly the blocks that were asked
# for. Build and run are one shell process; there is no background job to race.
set -euo pipefail
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
W=$S/work
CAND=$1; LABEL=$2; BLOCKS=$3; SEED=${4:-3000000}; K=${5:-32}
cp "$CAND" "$W/src/eval.rs"
cd "$W"
if ! cargo build --release --bin evalab -j 6 2>"$S/lab/out/$LABEL.build"; then
  echo "BUILD FAILED $LABEL"; grep -E "^error" -A10 "$S/lab/out/$LABEL.build" | head -40; exit 1
fi
OUT="$S/lab/out/$LABEL.jsonl"
rm -f "$OUT"
./target/release/evalab --games $((BLOCKS*4)) --k "$K" --seed "$SEED" --out "$OUT" 2>/dev/null >"$S/lab/out/$LABEL.txt"
N=$(wc -l < "$OUT" | tr -d ' ')
if [ "$N" != "$BLOCKS" ]; then echo "INCOMPLETE $LABEL: $N/$BLOCKS blocks"; exit 1; fi
echo "== $LABEL ($N blocks, k=$K, seed $SEED, base=$(cat $S/lab/BASE 2>/dev/null))"
grep -E "mean centred|win rate|DISTINGUISH|not distinguish" "$S/lab/out/$LABEL.txt"
SH
chmod +x "$S/lab/run.sh"
cat > "$S/lab/base.sh" <<'SH'
#!/usr/bin/env bash
# base.sh <eval.rs | git-rev> — set the frozen opponent evalab measures against.
set -euo pipefail
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
python3 "$S/lab/refreeze.py" "$1"
echo "$1" > "$S/lab/BASE"
SH
chmod +x "$S/lab/base.sh"; echo ok
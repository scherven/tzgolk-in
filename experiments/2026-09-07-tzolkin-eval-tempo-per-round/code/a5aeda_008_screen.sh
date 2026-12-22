# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a5aeda26ce411a023.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T18:04:23.747Z Bash -> $S/screen.sh
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $S/screen.sh <<'EOF'
#!/usr/bin/env bash
# screen.sh <blocks> <seed> SPEC label [SPEC label ...]
# SPEC is a comma-separated list of NAME=VAL constant patches and/or
# @script.py python patches, applied in order to a pristine src/eval.rs.
set -e
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
BLOCKS=$1; SEED=$2; shift 2
cp "$R/src/eval.rs" "$S/eval.saved.rs"
trap 'cp "$S/eval.saved.rs" "$R/src/eval.rs"' EXIT
while [ $# -gt 0 ]; do
  SPEC=$1; LABEL=$2; shift 2
  cp "$S/eval.saved.rs" "$R/src/eval.rs"
  IFS=',' read -ra PAIRS <<< "$SPEC"
  for kv in "${PAIRS[@]}"; do
    if [[ "$kv" == @* ]]; then
      python3 "$S/${kv:1}" || { echo "PATCH FAILED $kv"; exit 1; }
    else
      N="${kv%%=*}"; V="${kv##*=}"
      perl -pi -e "s/^const $N: f32 = [0-9.]+;/const $N: f32 = $V;/" "$R/src/eval.rs"
      grep -q "^const $N: f32 = $V;" "$R/src/eval.rs" || { echo "PATCH FAILED $N=$V"; exit 1; }
    fi
  done
  cd "$R"
  cargo build --release --bin evalab 2>&1 | grep -E "^error" -A8 && { echo "BUILD FAILED $LABEL"; exit 1; }
  rm -f "$S/ab-$LABEL.jsonl"
  echo "###### $LABEL  ($SPEC)"
  ./target/release/evalab --games $((BLOCKS*4)) --k 32 --seed $SEED --out "$S/ab-$LABEL.jsonl" 2>/dev/null | grep -E "^[0-9]+ blocks|centred score|win rate"
done
EOF
chmod +x $S/screen.sh; echo ok
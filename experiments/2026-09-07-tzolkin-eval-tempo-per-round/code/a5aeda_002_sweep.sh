# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a5aeda26ce411a023.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T17:38:19.209Z Bash -> $S/sweep.sh
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
cp $R/src/eval.rs $S/eval.pristine.rs
cat > $S/sweep.sh <<'EOF'
#!/usr/bin/env bash
# sweep.sh <const-name> <value> <label> <blocks>
# Patches one `const NAME: f32 = X;` in src/eval.rs, builds, runs evalab, restores.
set -e
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
NAME=$1; VAL=$2; LABEL=$3; BLOCKS=${4:-600}
cp "$R/src/eval.rs" "$S/eval.saved.rs"
trap 'cp "$S/eval.saved.rs" "$R/src/eval.rs"' EXIT
perl -pi -e "s/^const $NAME: f32 = [0-9.]+;/const $NAME: f32 = $VAL;/" "$R/src/eval.rs"
grep -q "^const $NAME: f32 = $VAL;" "$R/src/eval.rs" || { echo "PATCH FAILED $NAME"; exit 1; }
cd "$R"
cargo build --release --bin evalab 2>&1 | grep -E "^error" -A6 && exit 1
rm -f "$S/ab-$LABEL.jsonl"
./target/release/evalab --games $((BLOCKS*4)) --k 32 --seed 3000000 --out "$S/ab-$LABEL.jsonl" 2>/dev/null | tail -6
EOF
chmod +x $S/sweep.sh && echo ok
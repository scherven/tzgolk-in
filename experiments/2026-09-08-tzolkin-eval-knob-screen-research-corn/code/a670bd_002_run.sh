# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a670bd1c9a281b643.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T05:03:10.717Z Bash -> $SC/f3/run.sh
SC=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $SC/f3/run.sh <<'EOF'
#!/bin/bash
# One writer per output file, one runner at a time, one pinned binary.
# Lock name is distinct from the predecessor's so a stale lock cannot block me
# and mine cannot block them; the guarantee that matters is that no two
# processes ever share an --out, and every file below is written once.
LOCK=/tmp/evalab-f3-runner.lock.d
if ! mkdir "$LOCK" 2>/dev/null; then echo "another f3 runner holds $LOCK; refusing"; exit 3; fi
trap 'rmdir "$LOCK" 2>/dev/null' EXIT INT TERM
F3=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f3
BIN=${BIN:-$F3/evalab-p2}
GAMES=${GAMES:-1200}
AGENTS=${AGENTS:-"greedy:64"}
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
for spec in "$@"; do
  name="${spec%%@*}"; var="${spec#*@}"
  for ag in $AGENTS; do
    tag=$(echo $ag | tr -d ':')
    out=$F3/ab/${name}_${tag}.jsonl
    $BIN --ab "$var" --agent $ag --games $GAMES --out "$out" --resume >/dev/null 2>&1
    echo "done $name $ag"
  done
done
echo ALLDONE
EOF
chmod +x $SC/f3/run.sh; echo ok
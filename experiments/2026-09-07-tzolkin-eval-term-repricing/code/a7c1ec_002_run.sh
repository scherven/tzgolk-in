# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a7c1ecfd3d6dd312c.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T03:36:59.680Z Bash -> $SCRATCH/run.sh
SCRATCH=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $SCRATCH/run.sh <<'SH'
#!/bin/bash
# Sequential variant runner. evalab already saturates cores via rayon, so
# running variants concurrently only contends. Each run is line-flushed and
# --resume skips finished seeds, so a kill costs at most one block.
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
BIN=./target/release/evalab
AB=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/ab
GAMES=${GAMES:-600}
for spec in "$@"; do
  name="${spec%%:*}"; var="${spec#*:}"
  for ag in greedy:64 mcts:256; do
    tag=$(echo $ag | tr -d ':')
    out=$AB/${name}_${tag}.jsonl
    $BIN --ab "$var" --agent $ag --games $GAMES --out "$out" --resume >/dev/null 2>&1
    echo "done $name $ag"
  done
done
echo ALLDONE
SH
chmod +x $SCRATCH/run.sh
echo ok
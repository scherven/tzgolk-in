# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-ae01ce444f2e6f686.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T11:10:54.981Z Bash -> $SP/f5/q.sh
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; mkdir -p $SP/f5 && cat > $SP/f5/q.sh <<'EOF'
#!/bin/bash
# One job = one output file = one process, guarded by a per-file lock dir.
# usage: q.sh <name> <spec> <agent> <games> [base] [bin] [threads]
F3=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f3
F5=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f5
name=$1; spec=$2; ag=$3; games=$4; base=${5:-head}; bin=${6:-$F3/evalab-p23}
export RAYON_NUM_THREADS=${7:-2}
tag=$(echo $ag | tr -d ':' | tr -d '=' | tr -d '.')
out=$F3/ab/${name}_${tag}.jsonl
# nlock is the sibling's lock name; qlock is mine. Take BOTH so neither runner
# can start a second writer on this file (F6: two writers, right mean, wrong CI).
if ! mkdir "$out.nlock" 2>/dev/null; then echo "LOCKED(n) $out"; exit 3; fi
if ! mkdir "$out.qlock" 2>/dev/null; then rmdir "$out.nlock"; echo "LOCKED(q) $out"; exit 3; fi
trap 'rmdir "$out.nlock" "$out.qlock" 2>/dev/null' EXIT INT TERM
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
/usr/bin/time -p $bin --ab "$spec" --base "$base" --agent $ag --games $games \
  --out "$out" --resume 2>>$F5/q.time >/dev/null
echo "done $name $ag $(date +%H:%M:%S)" >> $F5/q.log
EOF
chmod +x $SP/f5/q.sh; echo "runner written"; echo "--- verify no existing writer on my stems ---"; ps -eo command | grep -o '\-\-out [^ ]*' | sort | grep -c dp_ || echo "0 dp_ writers"
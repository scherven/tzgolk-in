# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-af25cc40062a4216b.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T00:15:52.058Z Bash -> $F6/q.sh
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6; mkdir -p $F6/ab; cat > $F6/q.sh <<'SH'
#!/bin/bash
# One job = one output file = one process, guarded by a per-file lock dir (F6).
# usage: q.sh <name> <spec> <agent> <blocks> [base] [threads] [seed]
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6
name=$1; spec=$2; ag=$3; blocks=$4; base=${5:-head}; export RAYON_NUM_THREADS=${6:-2}; seed=${7:-}
tag=$(echo $ag | tr -d ':' | tr -d '=' | tr -d '.')
out=$F6/ab/${name}_${tag}.jsonl
if ! mkdir "$out.lock" 2>/dev/null; then echo "LOCKED $out"; exit 3; fi
trap 'rmdir "$out.lock" 2>/dev/null' EXIT INT TERM
sa=""; [ -n "$seed" ] && sa="--seed $seed"
echo "$(date +%H:%M:%S) START $name | ab=$spec | base=$base | $ag | $blocks blk $sa" >> $F6/q.log
cd $F6/tree/rs
/usr/bin/time -p $F6/evalab-p25 --ab "$spec" --base "$base" --agent $ag --games $((blocks*4)) $sa \
  --out "$out" --resume 2>>$F6/q.time >/dev/null
echo "$(date +%H:%M:%S) DONE  $name $ag n=$(wc -l < $out)" >> $F6/q.log
SH
chmod +x $F6/q.sh; echo ok
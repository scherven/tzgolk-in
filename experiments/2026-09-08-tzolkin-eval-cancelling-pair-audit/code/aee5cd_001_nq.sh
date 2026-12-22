# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-aee5cd089ea9a0723.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T10:42:06.182Z Bash -> $S/f4/nq.sh
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
mkdir -p $S/f4
cat > $S/f4/nq.sh <<'EOF'
#!/bin/bash
# One job = one output file = one process, guarded by a per-file lock dir.
# usage: nq.sh <name> <spec> <agent> <games> [base] [bin] [threads]
F3=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f3
name=$1; spec=$2; ag=$3; games=$4; base=${5:-head}; bin=${6:-$F3/evalab-p23}
export RAYON_NUM_THREADS=${7:-2}
tag=$(echo $ag | tr -d ':' | tr -d '=' | tr -d '.')
out=$F3/ab/${name}_${tag}.jsonl
if ! mkdir "$out.nlock" 2>/dev/null; then echo "LOCKED $out"; exit 3; fi
trap 'rmdir "$out.nlock" 2>/dev/null' EXIT INT TERM
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
/usr/bin/time -p $bin --ab "$spec" --base "$base" --agent $ag --games $games \
  --out "$out" --resume 2>>$F3/../f4/nq.time >/dev/null
echo "done $name $ag $(date +%H:%M:%S)"
EOF
chmod +x $S/f4/nq.sh
cat > $S/f4/drive.sh <<'EOF'
#!/bin/bash
# drive.sh <jobfile> <parallel> <threads>  ; jobfile lines: name|spec|agent|games
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
P=${2:-6}; T=${3:-2}
grep -v '^#' "$1" | grep -v '^$' | \
 xargs -P $P -I{} bash -c 'IFS="|" read -r n s a g <<< "{}"; '"$S"'/f4/nq.sh "$n" "$s" "$a" "$g" head '"$S"'/f3/evalab-p23 '"$T"
echo "JOBFILE $1 ALLDONE $(date +%H:%M:%S)"
EOF
chmod +x $S/f4/drive.sh
echo ok
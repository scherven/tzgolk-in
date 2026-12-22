# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a7a292599952c07dc.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T10:33:31.805Z Bash -> $S/f3/kjob.sh
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
mkdir -p $S/f3/ab
cat > $S/f3/kjob.sh <<'EOF'
#!/bin/bash
# One job = one output file = one process. Never two writers on one file.
# usage: kjob.sh <name> <spec> <agent> <games> [base] [bin]
F3=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f3
name=$1; spec=$2; ag=$3; games=$4; base=${5:-head}; bin=${6:-$F3/evalab-p23}
tag=$(echo $ag | tr -d ':' | tr -d '=' | tr -d '.')
out=$F3/ab/${name}_${tag}.jsonl
if ! mkdir "$out.klock" 2>/dev/null; then echo "LOCKED $out"; exit 3; fi
trap 'rmdir "$out.klock" 2>/dev/null' EXIT INT TERM
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
/usr/bin/time -p $bin --ab "$spec" --base "$base" --agent $ag --games $games --out "$out" --resume 2>>$F3/kjob.time >/dev/null
echo "done $name $ag $(date +%H:%M:%S)"
EOF
chmod +x $S/f3/kjob.sh
# free a core: pneed is settled (F30c); stop that queue
pkill -f "run13.sh" ; pkill -f "ab pneed=0.4 --base head --agent mcts:256"
sleep 1
export RAYON_NUM_THREADS=2
K=$S/f3/kjob.sh
nohup $K k_b050 board=0.5 mcts:256 1600 > $S/f3/k1a.log 2>&1 &
nohup $K k_b050 board=0.5 greedy:64 1600 > $S/f3/k1b.log 2>&1 &
nohup $K k_b070 board=0.7 mcts:256 1600 > $S/f3/k1c.log 2>&1 &
nohup $K k_monu0 monu=0 greedy:64 3200 > $S/f3/k1d.log 2>&1 &
nohup $K k_tempo040 tempo=0.40 greedy:64 1600 > $S/f3/k1e.log 2>&1 &
sleep 2; jobs -l; date +%H:%M; echo launchedK1
# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a610c89b7deabad6f.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T14:37:40.040Z Bash -> $F7/q.sh
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; F7=$S/f7
cat > $F7/q.sh <<'EOF'
#!/bin/bash
# One job = one output file = one writer, guarded by a lock dir naming the PID.
# usage: q.sh 'name|spec|agent|blocks[|base[|seed]]'
F7=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f7
IFS='|' read -r name spec ag blocks base seed <<< "$1"
base=${base:-head}
tag=$(echo $ag | tr -d ':' | tr -d '=' | tr -d '.')
out=$F7/ab/${name}_${tag}.jsonl
export RAYON_NUM_THREADS=${THR:-1}
for try in $(seq 1 40); do
  have=0; [ -f "$out" ] && have=$(wc -l < "$out" | tr -d ' ')
  [ "$have" -ge "$blocks" ] && { echo "$(date +%H:%M:%S) FULL  $name $ag n=$have" >> $F7/q.log; exit 0; }
  if ! mkdir "$out.lock" 2>/dev/null; then
    holder=$(cat "$out.lock/pid" 2>/dev/null)
    if [ -n "$holder" ] && kill -0 "$holder" 2>/dev/null; then echo "LOCKED $out by $holder"; exit 3; fi
    if ps -Ao args= | grep -F -- "--out $out" | grep -qv grep; then echo "ORPHAN writer on $out"; exit 3; fi
    echo "$(date +%H:%M:%S) STALE lock on $(basename $out); taking it" >> $F7/q.log
  fi
  echo $$ > "$out.lock/pid"
  trap 'rm -rf "$out.lock" 2>/dev/null' EXIT INT TERM
  sa=""; [ -n "$seed" ] && sa="--seed $seed"
  echo "$(date +%H:%M:%S) START $name | ab=$spec | base=$base | $ag | $blocks blk (have $have)" >> $F7/q.log
  cd $F7/tree/rs
  /usr/bin/time -p $F7/evalab-r1 --ab "$spec" --base "$base" --agent $ag --games $((blocks*4)) $sa \
    --out "$out" --resume 2>>$F7/q.time >/dev/null
  rm -rf "$out.lock" 2>/dev/null
  trap - EXIT INT TERM
  sleep 2
done
echo "$(date +%H:%M:%S) GAVEUP $name $ag" >> $F7/q.log
EOF
cat > $F7/drive.sh <<'EOF'
#!/bin/bash
# drive.sh <jobsfile> <parallel-slots> [threads-per-job]
F7=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f7
jobs=$1; par=${2:-8}; export THR=${3:-1}
grep -v '^#' "$jobs" | grep -v '^$' | xargs -P $par -n 1 $F7/q.sh
echo "$(date +%H:%M:%S) ==== $(basename $jobs) ALL DONE ====" >> $F7/q.log
EOF
chmod +x $F7/q.sh $F7/drive.sh
echo ok
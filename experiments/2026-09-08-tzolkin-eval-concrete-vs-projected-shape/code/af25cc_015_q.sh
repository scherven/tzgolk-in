# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-af25cc40062a4216b.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T04:49:14.238Z Bash -> $F6/q.sh
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6; python3 - <<'PY'
import glob, os, json, collections, shutil
F6='/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6'
for p in sorted(glob.glob(F6+'/ab/*.jsonl')):
    lines=[l.strip() for l in open(p) if l.strip()]
    seen=set(); keep=[]
    for l in lines:
        s=json.loads(l)['seed']
        if s in seen: continue
        seen.add(s); keep.append(l)
    if len(keep)==len(lines): continue
    # every duplicate was byte-identical (a block is deterministic in its seed),
    # so dropping repeats restores the file exactly, not approximately.
    shutil.copy(p, p+'.predup')
    open(p,'w').write('\n'.join(keep)+'\n')
    print(f"deduped {os.path.basename(p)}: {len(lines)} -> {len(keep)}")
PY
cat > $F6/q.sh <<'SH'
#!/bin/bash
# One job = one output file = one process, guarded by a per-file lock dir whose
# contents name the live writer's PID. A SIGKILL cannot run the EXIT trap, so
# locks go stale; a stale lock is one whose PID is gone, and only those may be
# taken over. Blindly `rmdir`-ing every lock is what put two writers on four
# files at 00:12 (F6's failure mode, caught by an.py's duplicate-seed guard).
# usage: q.sh <name> <spec> <agent> <blocks> [base] [threads] [seed]
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6
name=$1; spec=$2; ag=$3; blocks=$4; base=${5:-head}; export RAYON_NUM_THREADS=${6:-2}; seed=${7:-}
tag=$(echo $ag | tr -d ':' | tr -d '=' | tr -d '.')
out=$F6/ab/${name}_${tag}.jsonl
if ! mkdir "$out.lock" 2>/dev/null; then
  holder=$(cat "$out.lock/pid" 2>/dev/null)
  if [ -n "$holder" ] && kill -0 "$holder" 2>/dev/null; then echo "LOCKED $out by $holder"; exit 3; fi
  echo "$(date +%H:%M:%S) STALE lock on $(basename $out), holder ${holder:-?} gone; taking it" >> $F6/q.log
fi
echo $$ > "$out.lock/pid"
trap 'rm -rf "$out.lock" 2>/dev/null' EXIT INT TERM
sa=""; [ -n "$seed" ] && sa="--seed $seed"
echo "$(date +%H:%M:%S) START $name | ab=$spec | base=$base | $ag | $blocks blk $sa" >> $F6/q.log
cd $F6/tree/rs
/usr/bin/time -p $F6/evalab-p25 --ab "$spec" --base "$base" --agent $ag --games $((blocks*4)) $sa \
  --out "$out" --resume 2>>$F6/q.time >/dev/null
echo "$(date +%H:%M:%S) DONE  $name $ag n=$(wc -l < $out)" >> $F6/q.log
SH
chmod +x $F6/q.sh; echo hardened
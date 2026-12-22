# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a7c1ecfd3d6dd312c.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T03:39:39.702Z Bash -> $SCRATCH/run.sh
SCRATCH=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $SCRATCH/run.sh <<'SH'
#!/bin/bash
# Sequential variant runner. evalab already saturates cores via rayon, so
# running variants concurrently only contends.
#
# The lock is not paranoia: on 2026-09-07 a reaped `nohup` child survived its
# harness notification and a second runner was started, both writing the same
# --out. --resume dedupes only against seeds present when the process STARTS,
# so the two wrote every seed twice and n read 300 on a 150-block run. The
# duplicates are deterministic replicates, so the mean was unbiased and only
# the interval was wrong -- i.e. it would have shipped a false significance.
LOCK=/tmp/evalab-runner.lock
exec 9>"$LOCK"
if ! flock -n 9; then echo "another runner holds $LOCK; refusing"; exit 3; fi
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
BIN=./target/release/evalab
AB=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/ab
GAMES=${GAMES:-600}
AGENTS=${AGENTS:-"greedy:64 mcts:256"}
for spec in "$@"; do
  name="${spec%%:*}"; var="${spec#*:}"
  for ag in $AGENTS; do
    tag=$(echo $ag | tr -d ':')
    out=$AB/${name}_${tag}.jsonl
    $BIN --ab "$var" --agent $ag --games $GAMES --out "$out" --resume >/dev/null 2>&1
    echo "done $name $ag"
  done
done
echo ALLDONE
SH
chmod +x $SCRATCH/run.sh
# an.py: refuse to summarise a file with duplicate seeds rather than report a too-narrow interval.
python3 - <<'PY'
p="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/an.py"
s=open(p).read()
if "DUPLICATE SEEDS" not in s:
    s=s.replace("""def one(p, key='centred'):
    rows=load(p)""","""def one(p, key='centred'):
    rows=load(p)
    seeds=[r['seed'] for r in rows if 'seed' in r]
    if len(seeds)!=len(set(seeds)):
        # Two concurrent runners writing one --out produced 300 rows for 150
        # blocks once; the mean survived that but the interval did not.
        raise SystemExit(f"DUPLICATE SEEDS in {p}: {len(seeds)} rows, {len(set(seeds))} seeds")""")
    open(p,"w").write(s)
    print("an.py: duplicate-seed guard added")
PY
which flock || echo "NO FLOCK - need fallback"
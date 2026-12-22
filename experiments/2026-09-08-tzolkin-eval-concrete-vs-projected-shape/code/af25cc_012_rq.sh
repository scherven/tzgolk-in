# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-af25cc40062a4216b.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T04:12:09.166Z Bash -> $F6/rq.sh
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6; rmdir $F6/ab/*.lock 2>/dev/null; cat > $F6/rq.sh <<'SH'
#!/bin/bash
# Resilient job: keep resuming until the output file has <blocks> rows.
# Everything on this machine gets SIGKILLed sooner or later -- a co-tenant
# agent's arena runs put swap at 9/10 GB and jetsam took thirteen deep jobs at
# once at 00:08. `--resume` makes a restart free, so the only thing missing was
# something to do the restarting.
# usage: rq.sh 'name|spec|agent|blocks[|base[|seed]]'
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6
IFS='|' read -r n s a b base seed <<< "$1"
tag=$(echo $a | tr -d ':' | tr -d '=' | tr -d '.')
out=$F6/ab/${n}_${tag}.jsonl
for try in $(seq 1 40); do
  have=0; [ -f "$out" ] && have=$(wc -l < "$out")
  [ "$have" -ge "$b" ] && { echo "$(date +%H:%M:%S) FULL  $n $a n=$have" >> $F6/q.log; exit 0; }
  $F6/q.sh "$n" "$s" "$a" "$b" "${base:-head}" "${THR:-2}" "$seed"
  sleep 5
done
echo "$(date +%H:%M:%S) GAVEUP $n $a" >> $F6/q.log
SH
chmod +x $F6/rq.sh
cat > $F6/rdrive.sh <<'SH'
#!/bin/bash
# rdrive.sh <jobsfile> <parallel-slots> [threads-per-job]
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6
jobs=$1; par=${2:-4}; export THR=${3:-2}
grep -v '^#' "$jobs" | grep -v '^$' | xargs -P $par -n 1 $F6/rq.sh
echo "$(date +%H:%M:%S) ==== $(basename $jobs) ALL DONE ====" >> $F6/q.log
SH
chmod +x $F6/rdrive.sh
sed 's/|400$/|250/' $F6/w1.jobs > $F6/w1r.jobs; cat $F6/w1r.jobs | head -3; wc -l $F6/w1r.jobs
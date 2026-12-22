# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a119bbf8c3e864c70.jsonl
# subagent 'Train the network (session 1, 2026-09-09 10:29-14:08 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-09T14:56:23.096Z Bash toolu_01SBnP6miuig7dJmWkKa3i7X
SCRATCH=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $SCRATCH/race.sh <<'SH'
#!/bin/bash
# One arena race, resumable, on the pinned binary in bin2/.
#   race.sh NAME CANDIDATE BASELINE GAMES [CONCURRENCY]
# One writer per output file: NAME must be unique.
set -u
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
NAME=$1; CAND=$2; BASE=$3; GAMES=$4; CONC=${5:-32}
export VECLIB_MAXIMUM_THREADS=1
/usr/bin/time -l $S/bin2/arena \
  --candidate "$CAND" --baseline "$BASE" \
  --games "$GAMES" --concurrency "$CONC" --batch "$CONC" \
  --heartbeat 120 --resume \
  --out "$S/logs/$NAME.jsonl" > "$S/logs/$NAME.log" 2>&1
echo "$NAME exit $?"
SH
chmod +x $SCRATCH/race.sh; echo written; cat $SCRATCH/bin2/PROVENANCE | head -3

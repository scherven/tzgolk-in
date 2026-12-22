#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a162a80f17c9e919f.jsonl
# line 465, 2026-09-08T04:48:52.202Z (UTC); written by heredoc to $S/mc/cost.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
# Per-turn USER CPU for each spec, one spec per process, runs alternated so that
# anything else on the machine is common-mode rather than charged to whichever
# spec went second. Wall clock is not usable here: the same pair has measured
# 1.52x and 1.03x on consecutive wall-clock runs while user CPU repeated to 3%.
#
#   cost.sh REPS SPEC...
# The fixed cost of `positions()` is measured with `random` and subtracted.
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
SP=${SPROBE:-$S/mc/bin/sprobe_v6}
REPS=$1; shift
export SPROBE_GAMES=${SPROBE_GAMES:-5} SPROBE_EVERY=${SPROBE_EVERY:-9}
declare -a NAMES=(random "$@")
for r in $(seq 1 "$REPS"); do
  for spec in "${NAMES[@]}"; do
    /usr/bin/time -p $SP mcts "$spec" > /tmp/cost.out 2> /tmp/cost.err
    turns=$(sed -n 's/.*(\([0-9]*\) turns).*/\1/p' /tmp/cost.out | head -1)
    user=$(awk '/^user/{print $2}' /tmp/cost.err)
    echo "$spec $user ${turns:-0}"
  done
done > /tmp/cost.rows
python3 - <<'PY'
import collections
rows=collections.defaultdict(list); turns={}
for l in open('/tmp/cost.rows'):
    p=l.split(); rows[p[0]].append(float(p[1])); turns[p[0]]=int(p[2])
base=sum(rows['random'])/len(rows['random'])
bt=turns['random']
print(f"{'spec':<44} {'user s':>8} {'-setup':>8} {'ms/turn':>9} {'x':>6}   (setup {base:.2f}s, {bt} turns)")
ref=None
for k,v in rows.items():
    if k=='random': continue
    m=sum(v)/len(v); net=m-base; ms=1e3*net/max(turns[k],1)
    if ref is None: ref=ms
    print(f"{k:<44} {m:>8.2f} {net:>8.2f} {ms:>9.2f} {ms/ref:>6.2f}")
PY

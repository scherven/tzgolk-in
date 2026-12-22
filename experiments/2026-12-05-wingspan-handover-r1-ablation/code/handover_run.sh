#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/handover/run.sh (handover arms); never committed; copied by the 2026-12-21 Wingspan backfill
# Handover games: c3b gen9 vs their net, our seat played by their net for the
# first R rounds (theirs:R) or by ours for the first R rounds (ours:R).
# Resumable: xarena skips games already in each .jsonl.
cd "$(dirname "$0")/../../.."
D=data/experiments/handover
S=$(cat $D/spec.txt)
X=$D/xarena
for h in base theirs:1 theirs:2 theirs:3 ours:1 ours:2 ours:3; do
  n=${h/:/}
  if [ "$h" = base ]; then extra="--valuelog"; else extra="--handover $h --valuelog"; fi
  [ -f $D/$n.summary.json ] && continue
  $X --ours "$S" --theirs net --pairs 100 --threads 12 $extra --out $D/$n.jsonl >> $D/log.txt 2>&1 || exit 1
done
[ -f $D/theirs-self.summary.json ] || $X --ours theirs --theirs net --pairs 100 --threads 12 --out $D/theirs-self.jsonl >> $D/log.txt 2>&1
echo done >> $D/log.txt

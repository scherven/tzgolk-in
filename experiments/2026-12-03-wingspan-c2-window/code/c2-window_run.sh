#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/c2-window/run.sh (the window test driver); never committed; copied by the 2026-12-21 Wingspan backfill
# c2-window: does training on more of c2c's self-play history help?
# Waits for c2c to stop, then trains w256b6 q50 from scratch on g0012..g0000 with
# newest 20k / 40k / all games, tests on g0013, arenas each vs c2c's best net.
# Resumable: rerun to continue (finished arms and arenas are skipped).
set -uo pipefail
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan
E=data/experiments/c2-window
while kill -0 46936 2>/dev/null; do sleep 30; done
echo "$(date '+%F %T') c2c stopped"
BEST=$(python3 -c "
import json
b=None
for l in open('data/runs/c2c/ledger.jsonl'):
    r=json.loads(l)
    if r.get('accepted'): b=r['gen']
print('data/runs/c2c/nets/gen%04d.safetensors' % b)")
echo "ref $BEST" | tee $E/ref.txt
for w in 20000 40000 1000000; do
  tools/size_sweep.sh c2c 13 $E/g$w 30000 w256b6 --value-q 0.5 --window-games $w
done
for w in 20000 40000 1000000; do
  tools/sweep_arena.sh $E/g$w "$PWD/$BEST" data/runs/c2c/bin
done
echo "$(date '+%F %T') all done"

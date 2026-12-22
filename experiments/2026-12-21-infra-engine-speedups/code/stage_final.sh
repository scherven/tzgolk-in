#!/bin/bash
# After queue step 306-d and the commit of its changes: stage.sh COMMIT. Card files, ORI nets, both workspaces from COMMIT, and the queue step.
set -e
C=$1; E=$(cd "$(dirname "$0")" && pwd); R=$(cd "$E/../../../../.." && pwd); PY=/Library/Frameworks/Python.framework/Versions/3.12/bin/python3.12; cd "$R"
D=$E/cards-final/client/public; mkdir -p $D
for f in card-data.json coverage-data.json; do cp -c mtg/phase.nosync/client/public/$f $D/$f; cmp $D/$f mtg/phase-wt.nosync/ori/client/public/$f; done
[ -e mtg/phase-wt.nosync/ori/client/public/card-data-meta.json ] && cp mtg/phase-wt.nosync/ori/client/public/card-data-meta.json $D/
P=mtg/phase.nosync/client/public/draft-pools.json; [ -e $P ] || P=mtg/data/draft-pools.json; cp -c $P $D/draft-pools.json
for m in 0:mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors 1:mtg/data.nosync/lab/nets/steps-start.safetensors; do
  $PY mtg/tools/net_to_set.py --net ${m#*:} --to set:ORI --out $E/ori/ORI-${m%%:*}.safetensors --fill near --cache $E/ori/cache --names-bin mtg/target.nosync/release/mtg-17l --table-bin mtg/target.nosync/release/mtg-play
done
for a in old new; do $PY mtg/tools/engine_check.py --workspace $E/$a-final --engine $E/phase-$a-f --variant $a; done
echo staged from $C

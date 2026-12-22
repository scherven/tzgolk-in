#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/r1-ablation/run.sh (round-1 ablation arms); never committed; copied by the 2026-12-21 Wingspan backfill
# Round-1 ablation: c3b gen9 vs their net. Their net plays our seat in round 1
# only for one group of decision kinds (--handover theirs:1 --handover-frames),
# ours plays everything else. Same --seed in every arm, so deals are paired.
# Resumable: xarena skips games already in each .jsonl.
cd "$(dirname "$0")/../../.."
D=data/experiments/r1-ablation
S=$(cat $D/spec.txt)
X=$D/xarena
P=${PAIRS:-300}
SETUP=SetupDiscardBird,SetupDiscardFood,SetupKeepBonus
PLAY=Play
GATHER=TakeDice,DrawCards,LayEggs,FoodBonus,CardBonus,EggBonus,OfferBrown,Power\(,EndTurnDiscard
arms=(
  "base|"
  "all|--handover theirs:1"
  "setup|--handover theirs:1 --handover-frames $SETUP"
  "sbirds|--handover theirs:1 --handover-frames SetupDiscardBird"
  "sfood|--handover theirs:1 --handover-frames SetupDiscardFood"
  "sbonus|--handover theirs:1 --handover-frames SetupKeepBonus"
  "nosetup|--handover theirs:1 --handover-frames ChooseAction,$PLAY,$GATHER"
  "action|--handover theirs:1 --handover-frames ChooseAction"
  "play|--handover theirs:1 --handover-frames $PLAY"
  "gather|--handover theirs:1 --handover-frames $GATHER"
  "actionall|--handover theirs:4 --handover-frames ChooseAction"
)
for a in "${arms[@]}"; do
  n=${a%%|*}; extra=${a#*|}
  [ -f $D/$n.summary.json ] && continue
  echo "== $n $extra" >> $D/log.txt
  $X --ours "$S" --theirs net --pairs $P --threads 12 $extra --out $D/$n.jsonl >> $D/log.txt 2>&1 || exit 1
done
echo done >> $D/log.txt

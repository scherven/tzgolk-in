#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/ppo1-gap/run.sh (gap arms); never committed; copied by the 2026-12-21 Wingspan backfill
# Gap analysis: ppo1 iter 1700 (raw policy) vs their net. In each arm their net
# plays our seat for one group of decision kinds (--handover theirs:R covers
# rounds before R; theirs:4 = the whole game), ours plays the rest. Same --seed
# in every arm, so deals are paired; the paired gain over base = points our
# policy loses on that group. Resumable: xarena skips games already played.
cd "$(dirname "$0")/../../.."
D=data/experiments/ppo1-gap
S=$(cat $D/spec.txt)
X=$D/xarena
P=${PAIRS:-300}
SETUP=SetupDiscardBird,SetupDiscardFood,SetupKeepBonus
PLAY=Play
GATHER=TakeDice,DrawCards,LayEggs,FoodBonus,CardBonus,EggBonus,OfferBrown,Power\(,EndTurnDiscard
arms=(
  "base|"
  "all|--handover theirs:4"
  "setup|--handover theirs:4 --handover-frames $SETUP"
  "action|--handover theirs:4 --handover-frames ChooseAction"
  "play|--handover theirs:4 --handover-frames $PLAY"
  "gather|--handover theirs:4 --handover-frames $GATHER"
  "eggs|--handover theirs:4 --handover-frames LayEggs"
  "powers|--handover theirs:4 --handover-frames Power(,OfferBrown"
  "r1|--handover theirs:1"
  "r12|--handover theirs:2"
  "r123|--handover theirs:3"
)
for a in "${arms[@]}"; do
  n=${a%%|*}; extra=${a#*|}
  [ -f $D/$n.summary.json ] && continue
  echo "== $n $extra $(date +%T)" >> $D/log.txt
  $X --ours "$S" --theirs net --pairs $P --threads 6 $extra --out $D/$n.jsonl >> $D/log.txt 2>&1 || exit 1
done
echo done >> $D/log.txt

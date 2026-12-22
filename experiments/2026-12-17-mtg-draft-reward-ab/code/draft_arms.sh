#!/bin/bash
# Recovered verbatim from /private/tmp/claude-501/s/619014157578/scratchpad/draft_arms.sh (via experiments/recovered/scratch) (uncommitted scratch); copied into this record 2026-12-21.
# Mac draft arms, run one after another; each run resumes if restarted.
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
R=mtg/data.nosync/runs
# wait for the critic study to finish collecting (uses every core)
while [ ! -f mtg/data.nosync/critic-study/B/done ]; do sleep 20; done
for arm in "mac-draft-ctl:" "mac-draft-lr1e4:--lr 1e-4" "mac-draft-ent03:--ent 0.03"; do
  name=${arm%%:*}; extra=${arm#*:}
  mkdir -p $R/$name
  cp $R/fdn-draft-ab-shape/env.json $R/$name/env.json
  export MTG_FORMAT=set:FDN MTG_DECK_MODEL=$PWD/mtg/data.nosync/human/fdn-deck-model.json \
    MTG_HUMAN_DECKS=$PWD/mtg/data.nosync/human/fdn-decks.jsonl MTG_HUMAN_POOLS=$PWD/mtg/data.nosync/human/fdn-pools.jsonl
  python3.12 selfplay/train/ppo.py --bin mtg/target.nosync/release/mtg-draft --run $R/$name --players 8 --games 1000 \
    --iters 60 --residual --eval-every 100000 --threads 12 --device mps --seed 1 \
    --init mtg/data.nosync/pretrain/fdn-pick/state.pt $extra > $R/$name.out 2>&1
  python3.12 mtg/tools/run_analyze.py $R/$name --once > $R/$name/analysis.log 2>&1
done
echo done > /private/tmp/claude-501/s/619014157578/scratchpad/draft_arms.done

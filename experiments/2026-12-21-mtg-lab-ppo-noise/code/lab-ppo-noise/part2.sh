# Copied verbatim from mtg/data.nosync/lab/ppo-noise/part2.sh on 2026-12-21 (uncommitted) for the experiment record.
#!/bin/bash
# Queue the gradient measurement for one net on its own self-play games, with
# the run's last critic (the same one for every net).
# usage: part2.sh NAME NET DATA [CHUNKS] [PRIO] [CRITIC-DIR]
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
python3.12 mtg/tools/lab_queue.py --lane gpu --prio "${5:-45}" --add "noise-v8-grads-$1" -- "{py}" mtg/tools/ppo_noise.py grads \
  --data "$3" --net "$2" --chunks "${4:-0-4}" --variants gae0.8,gae0.0,gae0.5,gae0.95,gae1.0,ent \
  --out "mtg/data.nosync/lab/ppo-noise/$1" ${6:+--critic "$6"}

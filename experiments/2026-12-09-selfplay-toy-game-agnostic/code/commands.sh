# Source: session transcript d34fba56-b6c0-41b4-8a8f-9cf02094f368.jsonl, Bash tool inputs, 2026-12-09 05:31–05:33 UTC.
# Ran from the repo root. The run dir was in that session's scratchpad (gone).

# 1) Train the toy layer end to end through the shared PPO trainer (3 players, 40 iterations of 2000 games, small net)
VECLIB_MAXIMUM_THREADS=1 rs/train/.venv/bin/python selfplay/train/ppo.py \
  --bin selfplay/toy/target/release/toy-sp --run $SCRATCH/toyrun --players 3 \
  --games 2000 --iters 40 --eval-every 20 --eval-deals 300 --threads 2 \
  --width 64 --blocks 2 --head 32
cat $SCRATCH/toyrun/eval/*.json

# 2) Search at 32 sims (k=4) vs the raw policy of the same net
N=$SCRATCH/toyrun/nets/i00040.safetensors
selfplay/toy/target/release/toy-sp arena --a search:$N@32,4 --b net:$N --deals 200 --players 3 --threads 2 --quiet

# Fixes made between attempts (now in afe7876's successors): shards.py/ppo.py/model.py handled n_aux = 0
# (max(1, ax.shape[2]) in the aux loss; view(z.shape[0], P, n_aux) in the model).

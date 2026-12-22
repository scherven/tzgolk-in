---
id: 2026-09-09-tzolkin-net-champion-selfplay-gen0020
title: 20,000 games of champion self-play (mcts:8192:heuristic:deeper) as the network's training distribution — data/replay-champ gen0020
area: tzolkin
kind: run
status: done
started: 2026-09-09 12:22
ended: 2026-09-10 00:19
machine: mac
asked_by: user
recorded: reconstructed (FINDINGS-net.md N24, N51; STATUS.md; main transcript c022ad4d; see Sources)
related: [2026-09-09-tzolkin-net-champ-finetune-scaling, 2026-09-09-tzolkin-net-champ-scratch-value, 2026-09-09-tzolkin-net-full-buffer-retrain]
---

## Question
N12 found 400 champion games worth more than 200,000 warm-start games. Generate a real training set from the current champion so the network can be trained on the distribution it will play in, with policy targets for the first time. User, 09-09 16:21 UTC: "ok yeah go ahead and run champion self-play".

## Setup
- Binary: `./target/release/selfplay` at HEAD ~`941ca8b`/`2846dda` (rules fix `9bfcb6e` already in; manifest records commit `901257d`).
- Command (verbatim from the coordinator transcript):
  ```
  nohup ./target/release/selfplay --agent "mcts:8192:heuristic:deeper" --games 20000 \
    --concurrency 24 --out data/replay-champ --gen 20 --seed 2000000 \
    --snapshot-hours 1 --heartbeat 120 --keep-gb 6
  ```
  preceded by a 12-game probe (`--concurrency 8`, 64 s wall / 128 s CPU, only 2 cores busy).
- Self-play noise: temperature 1.0/0.5/0.1 by day bands, Dirichlet noise, playout-cap randomisation (75% of turns at sims/8) — so the data is exploratory champion play (N7a).

## Decision rule
None; stop early was allowed since every sealed shard is usable.

## Results
- Rate at launch: **0.40 games/s** at 24 in flight, load ~87 (saturated); ETA ~14 h. 8,984 games / 835k records at 16:50 EDT (STATUS.md).
- Final (N51): **20,000 games, 1,856,372 records, 8 shards `gen0020-000..007`**, shards sealed hourly; 004-007 written 21:23, 22:23, 23:23, 00:19 EDT.
- First four sealed shards (N24): 724,241 records, 7,793 games, 92.9 rec/game, mean score **+33.6**, phase mix Beg 11.2 / Mode 13.8 / Placing 23.5 / PickWorker 25.6 / Take 18.4 / ExtraDay 7.4%, policy targets **100%** usable, `--verify` OK on all, rules version 1.

## Verdict
The training distribution the warm-start buffer lacked: champion-strength play, all six live phases, 100% `TREE_EDGE` targets. Only 39% of it (shards 000-003) was used by the nets raced on 09-09 because the rest was written after training ran (N51).

## Next
- Frozen 4-shard snapshot `champ-frozen` → p2000/m8000 etc. (2026-09-09-tzolkin-net-champ-scratch-value onward).
- Shards 000-006 → `replay7` full-buffer retrain; shard 007 became the honest holdout (2026-09-09-tzolkin-net-full-buffer-retrain, 2026-09-09-tzolkin-net-holdout-misaim).
- The next generation (gen0021, 4,500 games by p2000 overnight 09-09/10, then the gen0022+ ladder) belongs to the self-play loop records (`tzolkin-loop-*`).

## Sources
- Main transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4.jsonl`, 16:21-16:27 UTC 09-09 (probe, launch, rate).
- `rs/docs/FINDINGS-net.md` N24, N51; `rs/docs/STATUS.md`.
- The shards are no longer on disk: `rs/data.nosync/` has no `replay-champ/` as of 2026-12-21 (presumably pruned by later retention). Confidence: high for counts (from the findings log), end time inferred from shard 007's timestamp.

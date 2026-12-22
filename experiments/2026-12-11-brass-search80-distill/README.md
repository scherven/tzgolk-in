---
id: 2026-12-11-brass-search80-distill
title: 4p-search80, 4p search distillation with argmax targets
area: brass
kind: run
status: done
started: 2026-12-11 00:45
ended: 2026-12-11 08:31
machine: mac
asked_by: user
recorded: reconstructed (run folders 4p-search, 4p-search80, LEAGUE.md, transcript d34fba56)
related: [2026-12-11-brass-4p-search-playtime, 2026-12-09-brass-search1-distill-2p, 2026-12-11-brass-saux]
---

## Question
Search over 4p-b gains ~+4 VP at play time. Can the net absorb it if trained toward the search's single best move (one-hot argmax target) instead of the flat improved policy that broke search1?

## Setup
- Code: `ab0b6b6` (`--search-target argmax` in `selfplay/train/ppo.py`, `brass/ai/campaigns/search4p.json`), `618ab42` (80 games/iteration).
- Settings: init i2603, `--search sims=16,k=4,turns=10` on turn-level decisions only, argmax targets, window 5, 1 epoch, lr 1e-4, pvcoef 1.0, no past opponents, eval every 25 vs i2603.
- `4p-search` (160 games/iteration) did 1 iteration in 17 min and was restarted as `4p-search80`; 131 iterations at ~204 s each.

## Decision rule
None written.

## Results
- Eval vs i2603: −4.7 by i16, −10 by i50, flat after (`results/eval_summary.txt`).
- Morning bench (500 deals): alone vs 3 × i2603 −10.31 ± 0.52; i2603 vs 3 × it +8.82; vs 3 × 4p-a −7.58 ± 0.57.
- Turn-level entropy 0.42 → 1.12, sub-decision entropy 0.59 → 0.88. Cross-entropy to the search's choice started at 0.74 with net entropy 0.42.

## Verdict
Collapsed even with argmax targets. Likely causes (not separately tested): the 16-sim search's choice is noisy, so fitting it learns the spread of argmaxes; and search mode drops the PPO loss, so unsearched sub-decisions drift through the shared trunk.

## Next
Search kept as an auxiliary loss on top of PPO ([2026-12-11-brass-saux]). Don't replace the PPO loss with 16-sim search targets again.

## Sources
`brass/data.nosync/runs/4p-search`, `4p-search80`, `brass-search4p.log`, `bench/after.*`; `selfplay/LEAGUE.md`; transcript d34fba56 14:34Z Dec 11. High confidence.

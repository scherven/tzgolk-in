---
id: 2026-12-22-sims-32-64-identical
title: Why sims-64 search matched sims-32 exactly in the phase0 ladder
area: mtg
kind: probe
status: running
started: 2026-12-22
ended: 
machine: mac
asked_by: user
recorded: live
related: [2026-12-21-mtg-next-bridge-phase0, 2026-12-21-mtg-search-play-crn]
---

## Question
In the phase0 sims ladder, `search:c08@sims=64,k=4,end=1,same=1,cs=0.3` vs `net:c08` gave win 0.580, margin +0.32, the same as the bridge final's sims=32 arena (`bridge/final/search.json`) to every digit. User: "it suggests a bug somewhere". Does sims=64 play exactly like sims=32 (a budget that collapses, a parser that drops a key), or is the tie a coincidence?


## Setup
- Code reading: `selfplay/src/search.rs` (SearchCfg::parse, sequential halving), `selfplay/src/cli.rs` (`search:` spec, arena), `selfplay/src/runner.rs` (where search is called).
- Runs (`code/run.sh`): the pinned `heur-lab/bin/mtg-play7`, same spec as the ladder, seed 9300 (the ladder's and the bridge final's, so the same first deals), 3 deals = 6 games per setting, `--threads 2`, `nice -n 15`, `--results` and `--log` (actions). Settings: sims 32, 32 again (determinism), 64, 128. Card data: `data.nosync/lab/phase-data-1216` (mtg-play7 cannot read phase's card data after the 12-21 22:14 merge). No compiling.
- Diff (`code/difflogs.py`): per (deal, seat) action sequences, first divergence, scores.
- Output: `/private/tmp/claude-501/s/619014157578/simscheck2/`.


## Decision rule
Set before running. If 32 and 32-again are identical (deterministic) and 32 vs 64 games are identical action for action, sims is not taking effect: find where the budgets collapse (bug). If 32 vs 64 games diverge, sims does take effect and the ladder's equal numbers are a coincidence of a small, correlated sample (note: margin = 4·win − 2 when every game is won or lost, so only one number tied, not two). If 32 vs 32-again already differ, the runs aren't reproducible and per-game diffs say nothing; then fall back to the code reading.


## Results


## Verdict


## Next


## Sources


---
id: 2026-12-22-infra-native-build
title: Is the player faster when built for the PC's own processor
area: infra
kind: test
status: planned
started: 2026-12-22
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-model-small-tests, 2026-12-21-infra-engine-speedups, 2026-12-21-infra-compute-options]
---

## Question
Does `-C target-cpu=native` make training games faster on the PC? Flagged on 2026-12-21 (`infra-compute-options`), never tried. User, 2026-12-22: "yeah why not", to run after the model tests.

## Setup
- `mtg/tools/native_bench.py`: both programs from the same commit, the tuned one in its own folder. Six rounds of 240 games each, floor in quick mode, taking turns at going first.
- On the PC, alone, after `model-tests` has ended: `python mtg/tools/native_bench.py make mtg/data.nosync/runs/native-build`, then `trainctl.py start native-build`.
- Tried on the Mac: the timing and report parts (with two existing programs), and that cargo applies the setting next to the profile's own. The tuned build itself was not made there.

## Decision rule
Use the tuned build if every game is the same and it takes at least 3% less time, with the whole 95% interval on the faster side. Otherwise keep the normal build.

## Results
Not started.

## Verdict


## Next
If it wins, build the long run's program this way.

## Sources


---
id: 2026-12-21-mtg-phase-ai-argmax
title: Phase with argmax (temp=0) instead of softmax sampling, A/B in pods
area: mtg
kind: arena
status: done
started: 2026-12-21 00:04
ended: 2026-12-21 00:43
machine: mac
asked_by: user
recorded: reconstructed (run folder argmax-ab, PLAY_NOTHING_REPORT.md, transcript 4a81ad7f; see Sources)
related: [2026-12-20-mtg-phase-ai-why-probe, 2026-12-21-mtg-phase-ai-noeffect, 2026-12-21-mtg-phase-ai-deep-search]
---

## Question
The user said: "Test argmax first". Phase samples its move at temperature 0.5, which throws away held cards about 20% of the time per priority stop. Does always taking the top score make phase stronger?

## Setup
- Code: commit 0aaab2a, phase agent `temp=T` (`temp=0` picks the top score). It was smoke-tested on a probed decision (`code/probe_temp0.sh`): argmax took the top option, which was still a do-nothing activation.
- trainctl job `argmax-ab` = `lab_job.py mtg/data.nosync/argmax/steps.json` (`code/argmax-steps.json`), step ab-argmax:
  - `phase:hard:play=1:hdraft:temp=0*4,phase:hard:play=1:hdraft*4`;
  - 600 rooms, seed 4001, binary `heur-lab/bin/mtg5`, 10 threads.
- Step trace-argmax (30 traced all-argmax rooms, seed 778) was meant to recount timing. It never ran: the job was stopped during ab-deep6.
- Scoring: `code/agentwr.py`.
- Phase-AI arm: phase is the subject, against plain phase.

## Decision rule
None written.

## Results

| A/B | Win | Games |
|---|---|---|
| phase temp=0 vs phase (T=0.5) | 0.497 ±0.014 | 4,796 |

Data: `mtg/data.nosync/argmax/ab-argmax.jsonl` (133 MB).

## Verdict
Neutral. Argmax removes the coin flips but not the scoring problem underneath: the top option itself is often the do-nothing cast.

## Next
- No change to phase's temperature.
- Don't re-test argmax without a scoring change.
- The traced argmax recount was lost and is not worth redoing alone.

## Sources
- `mtg/PLAY_NOTHING_REPORT.md`, phase-fixes table.
- `mtg/data.nosync/runs/argmax-ab/{config.json,log.jsonl}`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`:
  - user "Test argmax first" at 2026-12-21 04:31 UTC;
  - setup message at 04:33;
  - score in a Bash result at 06:04 UTC.
- High confidence.

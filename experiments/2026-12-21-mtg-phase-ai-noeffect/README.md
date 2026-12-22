---
id: 2026-12-21-mtg-phase-ai-noeffect
title: Simulated "this cast does nothing" filter — A/B for heuristic, phase and the play net
area: mtg
kind: arena
status: done
started: 2026-12-20 23:45
ended: 2026-12-21 03:19
machine: mac
asked_by: user
recorded: reconstructed (run folders argmax-ab and net-timing, PLAY_NOTHING_REPORT.md, transcript 4a81ad7f; see Sources)
related: [2026-12-20-mtg-phase-ai-why-probe, 2026-12-20-mtg-phase-ai-timing-rule, 2026-12-21-mtg-phase-ai-net-vs-phase]
---

## Question
The user wanted a fix that was "more than a bandaid". The idea: simulate each cast on a copy of the game, trying every target, mode and choice, and strike it if nothing changes. Does that generic, text-free filter make phase, the heuristic or the play net win more? It was proposed in 2026-12-20-mtg-phase-ai-why-probe as the first real fix.

## Setup
- Code:
  - commit cfc7a5d: no-effect check, `:noeffect` option. The first version gave up at any target choice;
  - commit 0aa0bda: explore every choice a cast asks for, within a budget;
  - commit ffada65: `net:...+noeffect`.
- Binary `heur-lab/bin/mtg6` was rebuilt in place at 00:17 with 0aa0bda, before the A/B steps ran. The A/Bs therefore use the choice-exploring version.
- Trace checks:
  - `blue-trace/t4.jsonl`: first version, 12 rooms, seed 778, `code/trace_t4.sh`;
  - `blue-trace/t5.jsonl`: committed version, 12 rooms, `code/trace_t5.sh`;
  - both scored with `code/waste.py`.
- A/Bs in trainctl job `argmax-ab` (`code/argmax-steps.json`), 10 threads:
  - ab-noeffect-heur: `heuristic:noeffect*4,heuristic*4`, 3,000 rooms, seed 5001;
  - ab-noeffect-phase: `phase:hard:play=1:hdraft:noeffect*4,phase:hard:play=1:hdraft*4`, 400 rooms, seed 5002.
- Job `net-timing`, step net-noeffect (`code/net-timing-steps.json`): `net:play=c01+noeffect*4,net:play=c01*4`, 1,500 rooms, seed 7001, binary `mtg8`.
- Scoring: `code/agentwr.py`.
- Phase-AI arm: phase with and without the filter.

## Decision rule
None written. Implicitly: adopt it for any agent where it wins beyond the CI.

## Results
Wasted instant casts in traces (same seed 778):

| Trace | Instant casts | Wasted |
|---|---|---|
| phase plain, t2 (30 rooms) | 869 | 9.6% |
| phase noeffect v1 (gives up at choices), t4 | 319 | 7.5% (Hidetsugu's Second Rite still 14) |
| phase noeffect, committed, t5 | 298 | 3.4% (Hidetsugu's 0; the rest are Divine Resilience, probably invisible effects the scanner misses) |

- Hidetsugu's Second Rite was phase's most common waste: 26 casts in 36 rooms, though it only works at exactly 10 life.

| A/B (filter seats vs plain) | Win | Games |
|---|---|---|
| phase +noeffect | **0.515** ±0.017 | 3,192 |
| heuristic +noeffect | 0.505 ±0.006 | 24,069 |
| play net c01 +noeffect | 0.497 ±0.009 | 11,984 |

## Verdict
- The only phase fix that gained anything: about +1.5 points (0.515, CI 0.498–0.532, borderline).
- The heuristic gains a small real +0.5. The play net gains nothing; it rarely wastes casts anyway.
- The filter doesn't make phase hold cards for later.

## Next
- Recommendation: add `noeffect` to phase's baseline arm (`phase:hard:play=1:hdraft:noeffect`). Net vs phase was re-run with it in 2026-12-21-mtg-phase-ai-net-vs-phase.
- Not useful on the net.

## Sources
- `mtg/PLAY_NOTHING_REPORT.md` (6d09f08).
- `mtg/data.nosync/argmax/ab-noeffect-*.jsonl` and `.log`; `mtg/data.nosync/net-timing/net-noeffect.jsonl`; `mtg/data.nosync/blue-trace/t4,t5.jsonl`.
- Binary times are from `ls -lT mtg/data.nosync/heur-lab/bin`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`: Bash results at 2026-12-21 05:12, 05:17, 06:14, 06:24 and 08:25 UTC.
- High confidence.

---
id: 2026-09-09-tzolkin-tilt-research-tilted-agent
title: Research-tilted champion (tilt=agri, K=12) - built and calibrated; strength never measured (seat match attempted, 0 games)
area: tzolkin
kind: test
status: abandoned
started: 2026-09-09 19:37 EDT
ended: 2026-09-10 08:48 EDT
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-tilt.md, commits b96fce2, 4f5f099, e913eb8, session c022ad4d and subagent a98cc0df)
related: [2026-09-09-tzolkin-research-eval-vs-causal, 2026-09-09-tzolkin-trackshape-per-track-race]
---

## Question
The user (09-09 23:37Z): "write a new agent that's the same as the old one but in the early game it favors research higher than the other one (proportionally; agriculture by far the most, etc.). give me the ability to run a tui game where there's two of those agents and two of the current champion."

Then (09-10 01:00Z): "write a python program that runs the sim you mentioned (r/g agri, y/b other) 10,000 times and reports the average score of each seat."

So: does an agent that values research more early actually research more, and does it score better than the champion?

## Setup
- Code:
  - `b96fce2`: `rs/src/eval.rs` `research_tilt`, `rs/src/record.rs`, `rs/tests/tilt.rs`, TUI `--seat N SPEC`, `rs/docs/FINDINGS-tilt.md`.
  - `4f5f099`: `rs/src/bin/seatmatch.rs`, `rs/tools/seatmatch.py`.
  - `e913eb8`: seatmatch default concurrency changed to the core count.
- Agent: `mcts:8192:heuristic:deeper,tilt=agri` (default K = 12). The research block is re-priced by `1 + K * w[track] * early(h)`, with `early = min(1, 1.4h)`. Weights for `agri`: A 1.00, C 0.30, T 0.20, R 0.10. `causal` uses R13's normalised values.
- Calibration (`tests/tilt.rs::calibrate_the_strength`): 16 paired games of `mcts:256:heuristic:deeper`, seat 0 tilted, on the same seeds, plus 100 fixed early decisions.
- Bit-identity check: `trackrace --verify` on the HEAD binary against the tilt binary, for `heuristic:8`, `heuristic:32`, `mcts:128` and `mcts:512:heuristic:deeper`. 6 seeds each, 96 final scores.

## Decision rule
none set for strength. The behavioural check was that the tilt must change research uptake. K was chosen so that a maxed Agriculture track is priced near its causal +7.49.

## Results
Calibration (doc §3):

| K | shape | day-14 levels | final levels | research moves / 100 |
| --- | --- | --- | --- | --- |
| — | champion | 0.94 | 1.38 | 8 |
| 8 | agri | 1.25 | 1.69 | 8 |
| **12** | **agri** | **1.56** | **2.25** | **12** |
| 16 | agri | 1.88 | 2.38 | 14 |
| 8 | causal | 1.44 | 2.25 | 13 |
| 12 | causal | 2.06 | 2.81 | 17 |
| 16 | causal | 3.00 | 3.69 | 15 |

- An earlier sweep at K = 1, 2, 4 could not be told apart from the champion. At K = 4: 1.25 day-14 levels against 1.00, and 7 research moves against 8.
- Shipped assertion `the_tilt_changes_what_the_agent_plays`: over 12 paired games, day-14 levels go 0.92 → 1.58 and final levels 1.42 → 2.42.
- With the tilt off, `eval::heuristic` is unchanged: all 96 final scores are byte-identical. `minimax:4:200` was excluded because it differs even from itself (wall-clock deadline).

Strength, never measured:
- The user ran `tools/seatmatch.py --games 100 --mirror` at 8192 sims. It produced **0 games in 36 minutes**: 128 games were in flight with no network to batch for. The coordinator killed it at 01:43Z and fixed the default in `e913eb8`.
- The recommended overnight `tools/seatmatch.py --games 2000 --mirror` (about 4 h) was handed over at 03:12Z. Next morning `data/seatmatch/s8192-agri12.jsonl` still had 0 lines, and the `seatmatch/` directory no longer exists under `rs/data.nosync`.
- Only smoke runs exist, at 64-128 sims and 32 games, in the scratchpad (lost). They say nothing.

## Verdict
The tilted agent researches more, about 1.7× the day-14 levels at K = 12. Whether that wins or loses is **unmeasured**.

The causal lab predicts it loses, because every track costs more to acquire than it returns, so tilting towards Agriculture is the wrong direction. That prediction is untested on this agent.

## Next
- The race to run, from doc §7: `arena --candidate 'mcts:8192:heuristic:deeper,tilt=agri' --baseline 'mcts:8192:heuristic:deeper' --mode solo`, or `tools/seatmatch.py --games 2000 --mirror`. If it loses, try `tilt=causal`, not a smaller K.
- The tilt does not reach `NetBatch::mix`, so it cannot tilt a network-blended agent.
- Don't calibrate K below about 8 again. A tilt of 4 does not move decisions.

## Sources
- `rs/docs/FINDINGS-tilt.md` (§0, §3, §4, §6, §7), commit `b96fce2`.
- `git show 4f5f099` (seatmatch) and `e913eb8` (concurrency fix).
- Transcript `c022ad4d-2e63-463b-bc70-9327f34a42b4.jsonl`:
  - user requests at 23:37Z and 01:00Z;
  - seatmatch stall and kill at 01:32-01:43Z;
  - command handover at 03:12Z;
  - "0 data/seatmatch/s8192-agri12.jsonl" at 12:48Z.
- Subagent `agent-a98cc0df03582176e.jsonl` (23:39Z-00:43Z).
- Confidence: high.

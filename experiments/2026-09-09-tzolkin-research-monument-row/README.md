---
id: 2026-09-09-tzolkin-research-monument-row
title: Do monuments #11/#12 in the dealt row rescue forced research? (R7)
area: tzolkin
kind: test
status: done
started: 2026-09-09 13:56 EDT
ended: 2026-09-09 17:23 EDT
machine: mac
asked_by: agent
recorded: reconstructed (from rs/docs/FINDINGS-research-value.md R7, rs/data.nosync/races/mon_*.jsonl)
related: [2026-09-09-tzolkin-research-forced-wave, 2026-09-09-tzolkin-rules-research-tracks]
---

## Question
Monuments #11 and #12 pay for research levels: 9/20/33 for maxed tracks, and 3 VP per level. With both face up, maxing one track is worth +18 VP on paper. Does forced research stop losing when both are dealt?
- Question (b) of the research-value brief.
- `FINDINGS-research.md` had flagged the step-function shape, since both are dealt in roughly one game in five.
- An n=7 subgroup within the wave suggested +4.3. This run was done to test that.

## Setup
- Code: `rlab-r4`, which adds `--scan` (reads the dealt monument row off a seed without playing). Committed successor: `rs/src/bin/rlab.rs` @ `5a8f9d1`.
- Command: `rlab-r4 --scan 3000 --seed 800000`. Then the arm `res=A3@0-12 --tikal 0` on 60 seeds with both #11 and #12 up, and on 60 seeds with neither. Runner: `../2026-09-09-tzolkin-research-forced-wave/code/05_mon.sh.cmd.txt`; the scan command is in that folder's `rlab_commands.txt`.
- Agent `heuristic:full`; 60 blocks per cell; seeds 800000+.

## Decision rule
none set. The dedicated selection run supersedes the within-run subgroup read.

## Results

| row | centred | 95% CI | blocks | tracks maxed | monuments held |
| --- | --- | --- | --- | --- | --- |
| both #11 and #12 up | -11.64 | [-12.86, -10.41] | 60 | 0.58 | **0.02** |
| neither up | -12.43 | [-13.55, -11.31] | 60 | 0.52 | 0.03 |

The difference is **+0.80 [-0.83, +2.43]**.

The earlier within-wave subgroup on `w_A3e_t0` (n=7 "both" at -7.31 against n=13 "neither" at -11.60, about +4.3) was noise and is **retracted**.

## Verdict
The monument row does not rescue research. The forced seat maxes a track 58% of the time but holds 0.02 monuments a game. Monuments #11 and #12 are built at Tikal 4, on the same gear and with the same worker that buys the research, so the payoff and its price compete. Any evaluator term that prices maxed tracks by what those monuments would pay is pricing a coupon the agent cannot redeem.

## Next
Fed into R16's proposal (see [2026-09-09-tzolkin-research-eval-vs-causal](../2026-09-09-tzolkin-research-eval-vs-causal/README.md)). Don't re-test the monument row with one-ply forced research. Only a policy that plans the monument might change this.

## Sources
- `rs/docs/FINDINGS-research-value.md` R7.
- Data: `rs/data.nosync/races/mon_both.jsonl`, `mon_neither.jsonl` (60 lines each; recomputed means -11.64 and -12.43 match the doc). Copies are in `results/`.
- Confidence: high.

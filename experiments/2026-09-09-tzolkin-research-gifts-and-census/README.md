---
id: 2026-09-09-tzolkin-research-gifts-and-census
title: What corn, wood and temple steps are causally worth - subsidy arms and placement-depth census (R8, R15 temple row)
area: tzolkin
kind: test
status: done
started: 2026-09-09 13:55 EDT
ended: 2026-09-09 17:23 EDT
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-research-value.md R8 and R15, rs/data.nosync/races/w_g*.jsonl)
related: [2026-09-09-tzolkin-research-forced-wave, 2026-09-09-tzolkin-research-eval-vs-causal]
---

## Question
The user's mechanism: "the idea is not just points but that the corn you acquire allows you to place more workers, right" (09-09 17:17Z). Is corn worth more than its 4:1 scoring rate, because it buys extra placements? And what are wood and a temple step worth causally? These are the reference prices that the evaluator's calibration is checked against.

## Setup
- Code:
  - `rlab-r4` adds `--gift RES:N/D` (hand the candidate N units every D of its own turns, change nothing else) and `--census N` (per-turn workers in hand, corn, and affordable placements with +1..+6 corn).
  - `rlab-r10` adds `--gift temple:N/D`.
  - The committed successor is `rs/src/bin/rlab.rs` @ `5a8f9d1`.
  - The patches that added these flags are in `../2026-09-09-tzolkin-research-forced-wave/code/rlab_commands.txt`.
- Commands:
  - `--gift corn:1`, `corn:1/3`, `wood:1/4`, `temple:1/6`, `temple:1/3` with `--force none`, 28 blocks each;
  - census: `rlab-r3 --census 100 --seed 900000 --jobs 2 --out out/census.csv`, which recorded 10,332 turns.
- Agent `heuristic:full`; seeds 700000+.

## Decision rule
none set.

## Results

| arm | gift | centred | 95% CI | units | per unit |
| --- | --- | --- | --- | --- | --- |
| gc1 | `corn:1` | +15.48 | [+13.53, +17.42] | 26 corn | **+0.595** |
| gc3 | `corn:1/3` | +5.83 | [+4.27, +7.38] | 9 corn | +0.647 |
| gw4 | `wood:1/4` | +7.36 | [+4.85, +9.87] | 7 wood | **+1.05** |
| gt6 | `temple:1/6` | +17.85 | [+15.51, +20.20] | +3.47 steps | **+5.14** per step |
| gt3 | `temple:1/3` | +32.16 | [+29.87, +34.45] (doc, 23 blocks) | +6.14 steps | +5.24 per step |

- Corn's causal value is **0.60 points**, 2.4 times its 0.25 face value.
- With `corn:1`, the seat begs 0.29 times a game instead of 1.94. It places +0.84 more workers, and its temple sum goes from 13.13 to 15.89.
- Wood buys buildings (2.75 → 4.37) and monuments (0.07 → 0.21).

Census, by workers in hand:
- With 0-1 workers in hand (77.8% of turns), an extra corn buys **zero** extra placements.
- At 3 workers in hand, the first extra corn buys +0.106 placements and six extra buy +0.227.
- Averaged over all turns, +1 corn buys +0.024 placements per turn.
- So the corn → placement effect is real, depends strongly on state, and is strongly concave.

## Verdict
The user's mechanism is real: corn converts into placements, and the placements buy temple steps. But it is concentrated in the 22% of turns with 2+ workers in hand, and it saturates almost immediately.

Against these prices, `eval.rs` already prices corn at +0.53 (0.88×) and wood at +1.00 (0.95×). Nothing is missing on the corn side. A temple step's causal value is about 5.2 for the best available step, against 2.62 for the average step (R10).

## Next
These prices became the causal column of R15's calibration table. See [2026-09-09-tzolkin-research-eval-vs-causal](../2026-09-09-tzolkin-research-eval-vs-causal/README.md). Don't re-measure the corn price to explain research's weakness. It is not mispriced.

## Sources
- `rs/docs/FINDINGS-research-value.md` R8 and R15.
- Data: `rs/data.nosync/races/w_gc1.jsonl`, `w_gc3.jsonl`, `w_gw4.jsonl`, `w_gt6.jsonl`, `w_gt3.jsonl`. Copies are in `results/`.
- The census output (`<scratch>/rv/out/census.{csv,txt}`) is lost. The census table above is from the doc.
- Discrepancy: `w_gt3.jsonl` on disk has **28 blocks at +31.42** [+29.29, +33.54], against the doc's 23 blocks at +32.16. The run evidently finished after the doc was written. This does not change the conclusion.
- Confidence: high.

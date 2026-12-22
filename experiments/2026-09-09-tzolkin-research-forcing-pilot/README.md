---
id: 2026-09-09-tzolkin-research-forcing-pilot
title: Research lab pilot and calibration - forcing scheme, matched controls, cost per forced Tikal turn (R0-R3)
area: tzolkin
kind: pilot
status: done
started: 2026-09-09 13:20 EDT
ended: 2026-09-09 14:00 EDT
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-research-value.md R0-R3, rs/data.nosync/races/{pilot_A3,p2_*,cal_*}.jsonl, session c022ad4d subagent ae56e323)
related: [2026-09-09-tzolkin-research-forced-wave, 2026-09-09-tzolkin-rules-research-tracks]
---

## Question
Can we measure what research is worth causally, without asking the evaluator? The method: force one seat to pursue a stated goal while three seats play the base agent normally, and rotate the forced seat through all four positions on a shared seed. This pilot asks three things:
- Does the forcing scheme itself distort play?
- Are temple and building controls needed?
- What is the right "dose" (forced Tikal turns) to compare arms on?

The user (09-09 17:17Z / 17:19Z): "the idea is not just points but that the corn you acquire allows you to place more workers, right … have an agent look into the long-term effects of research and if they are undervalued, etc."

## Setup
- Code: `rs/src/bin/rlab.rs` (the forcing shell `Forced`, ranking each turn's moves lexicographically: goal progress, then Tikal setup, then the base evaluator). Committed version in `5a8f9d1`, which tracks `rlab-r10`. The pilot binaries `rlab` and `rlab-r2` were built from a `git archive` of `9bfcb6e` in a private `CARGO_TARGET_DIR`. Those scratch builds and the per-version sources are gone.
- Uncommitted runner scripts and the command log are in [2026-09-09-tzolkin-research-forced-wave/code/](../2026-09-09-tzolkin-research-forced-wave/code/) (`02_run.sh.cmd.txt` is the `rlab-r2` runner used here).
- Agent: `heuristic:full` (at temperature 0 it draws no random numbers). Seeds 700000+. `--verify 6`: 0 disagreements between the rlab driver and `record::play_game`.
- Scale: 8 rotation blocks (32 games) per arm, about 1.0 s CPU per game, at machine load 83 on 14 cores.
- Arms: `res=A3@0-12` with the whole goal demanded from day 0 and two Tikal workers (pilot). Then paced forcing, which asks for one level per 4 days and wants one Tikal worker (`p2_*`). Then calibration arms `cal_*`: `none`, `temple=10`, `build=5`, `res=A3`, and `res=A3 --tikal 0`. The last one overrides the seat only on turns where research is already on offer.

## Decision rule
Stated in the doc before the main wave: "give research its best shot". If the most competent forced-research policy we can construct still loses, the answer is not an artefact of the forcing. Compare arms on cost per forced Tikal turn (`hits`), not on the size of the goal.

## Results
Centred score (seat minus table mean, per block), with 95% CI.

| arm | file | blocks | centred | hits | levels |
| --- | --- | --- | --- | --- | --- |
| R0 pilot, harsh forcing `res=A3@0-12` | `pilot_A3` | 8 | **-20.06** [-23.08, -17.05] | 2.78 | 2.91 |
| R1 paced `res=A3@0-12` | `p2_resA30-12` | 8 | -11.91 [-15.46, -8.35] | 1.78 | 3.06 |
| R1 paced `temple=6@0-12` | `p2_temple60-12` | 8 | -0.70 [-2.70, +1.31] | 0.69 | 1.19 |
| R1 paced `build=3@0-12` | `p2_build30-12` | 0 | file empty, never ran | | |
| R3 null | `cal_null` | 8 | +0.33 [-0.45, +1.10] | 0 | 1.12 |
| R3 `temple=10@0-12` | `cal_temple10` | 8 | -3.23 [-7.25, +0.78] (-1.07 per hit) | 3.03 | |
| R3 `build=5@0-12` | `cal_build5` | 8 | doc -14.74 [-20.52, -8.96] (-5.08 per hit); file on disk -13.75, hits 3.06 | 2.90 | |
| R2/R3 `res=A3@0-12 --tikal 0` | `cal_A3t0` | 8 | **-10.55** [-13.92, -7.17] (-6.63 per hit) | 1.59 | 2.97 |

R2 decomposition for the `--tikal 0` arm:
- The seat still reached 2.97 levels and maxed a track 47% of the time.
- It placed +1.5 more workers and paid +3.3 more corn to place them.
- Its temple sum fell from 13.45 to 10.84 (about -2.6 steps).
- It begged less, not more.

The CIs in the doc are wider than a normal-theory recomputation from the files. The point estimates agree, except for `cal_build5`.

## Verdict
- The harsh pilot scheme was a handcuff, and was replaced before any conclusion was drawn from it.
- With paced or gentlest forcing, forced research still costs about 10-12 points, while forced temple steps cost about nothing. So forcing alone is not the handicap.
- The cost per forced turn is: temple -1.07, building -5.08, research -6.63.
- In every arm, the score follows the temple column: diverting Tikal 5 (two temple steps for one block) is what costs.
- With n = 8 per arm, these are calibration readings only. The main wave re-measures them at 32-48 blocks.

## Next
- Dose-response arms and a 48-block null went into the main wave: [2026-09-09-tzolkin-research-forced-wave](../2026-09-09-tzolkin-research-forced-wave/README.md).
- Don't reuse the harsh `--asap` / two-Tikal-worker scheme as a research measurement.

## Sources
- `rs/docs/FINDINGS-research-value.md` R0-R3, "Platform", "Arms".
- Data: `rs/data.nosync/races/{pilot_A3,p2_resA30-12,p2_temple60-12,p2_build30-12,cal_null,cal_temple10,cal_build5,cal_A3,cal_A3t0}.jsonl`. They were copied from the session scratchpad on 2026-09-10 03:09Z by the coordinator (`cp -n $S/rv/out/*.jsonl rs/data/races/`). Copies are in `results/`.
- Subagent transcript `c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-ae56e323217f091d5.jsonl` (17:20-18:06Z).
- Confidence: high on the numbers.
- Unexplained discrepancy: `cal_build5.jsonl` on disk gives -13.75 with 3.06 hits against the doc's -14.74 with 2.90 hits, both at n = 8. Perhaps the file was rewritten by a later resume.
- `cal_A3.jsonl` has the same mean (-11.91) as `p2_resA30-12.jsonl` and is probably a copy of it.
- `p2_build30-12.jsonl` is empty.

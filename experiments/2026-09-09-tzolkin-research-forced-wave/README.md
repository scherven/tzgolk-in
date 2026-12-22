---
id: 2026-09-09-tzolkin-research-forced-wave
title: Forced-research main wave - is early research causally good? dose and timing (R4-R6, R10)
area: tzolkin
kind: test
status: done
started: 2026-09-09 13:50 EDT
ended: 2026-09-09 17:23 EDT
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-research-value.md R4-R6 and R10, rs/data.nosync/races/w_*.jsonl, session c022ad4d subagents ae56e323 and a79d54e9)
related: [2026-09-09-tzolkin-eval-research-scale-separated, 2026-09-09-tzolkin-research-forcing-pilot, 2026-09-09-tzolkin-research-monument-row, 2026-09-09-tzolkin-research-gifts-and-census, 2026-09-09-tzolkin-research-free-grant, 2026-09-09-tzolkin-research-eval-vs-causal]
---

## Question
Is researching early causally good or bad for a seat, once the evaluator is taken out of the question? Does the cost grow or shrink with depth (the compounding hypothesis predicts concave cost)? And does the time of purchase matter? The user's theory: "research compounds … researching early is much more valuable than researching late, but the benefit might not show up for a while" (09-09 14:28Z).

## Setup
- Code: `rs/src/bin/rlab.rs` (committed in `5a8f9d1`; it tracks `rlab-r10`). The wave binary was `rlab-r3` (the paced forcing scheme), built from a `git archive` of `9bfcb6e` into a private target dir.
- Recovered uncommitted code in `code/`, each file verbatim from the session's Bash heredocs:
  - `03_wave.sh.cmd.txt`, `04_wave.sh.cmd.txt`: the wave runner;
  - `02_run.sh.cmd.txt`: the per-arm runner;
  - `01_an.py.cmd.txt`: the reader;
  - `08_reg.py.cmd.txt`: the R10 regression;
  - `06_wave2.sh.cmd.txt`: depth arms under search, written and **not run**;
  - `05_mon.sh.cmd.txt`, `07_grant.sh.cmd.txt`, `09_grant2.sh.cmd.txt`, `10_grant3.sh.cmd.txt`: for the sibling records;
  - `rlab_commands.txt`: every Bash command that built or ran an rlab binary, including the Python patches that added `--gift`, `--census`, `--scan`, `--grant`, `--evalcurve`, `--pricecurve`.
- Agent `heuristic:full`, seeds 700000+, unit = rotation block (4 games, candidate in each seat). Fan-out 3-6 jobs, `nice`. Machine load 83-325.

## Decision rule
none set numerically. Every arm is read against a measured `--force none` null at the same block count, not against zero, because `rank_all_within`'s 2,500 ms deadline makes the null non-zero under load. Matched temple and building controls must be flat per hit for the per-hit price to be meaningful.

## Results
Null (R4, `w_null`, 48 blocks): **+0.079 [-0.108, +0.267]**, win rate 0.250. A seat takes 0.07 monuments a game.

Main arms (R5), centred score with 95% CI:

| arm | `--force` | centred | blocks | hits | per hit |
| --- | --- | --- | --- | --- | --- |
| A1e | `res=A1@0-12` | -3.14 [-4.27, -2.00] | 32 | 0.66 | -4.75 |
| A3e/t0 | `res=A3@0-12 --tikal 0` | **-10.94** [-12.16, -9.73] | 48 | 1.62 | -6.75 |
| A3e | `res=A3@0-12` | -12.44 [-13.70, -11.19] | 48 | 1.97 | -6.31 |
| A3l | `res=A3@14-26` | -6.16 [-7.12, -5.20] | 32 | 1.84 | -3.35 |
| AR1e | `res=A1,R1@0-12` | -8.32 [-9.42, -7.22] | 32 | 1.24 | -6.71 |
| C3e | `res=C3@0-12` | -5.38 [-7.29, -3.46] | 32 | 1.93 | -2.79 |
| T6 | `temple=6@0-12` | -1.03 [-2.01, -0.04] | 32 | 0.81 | -1.27 |
| T10 | `temple=10@0-12` | -3.61 [-5.13, -2.08] | 32 | 2.88 | -1.25 |
| B3 | `build=3@0-12` | -8.39 [-10.05, -6.73] | 32 | 1.80 | -4.66 |
| B5 | `build=5@0-12` | -13.43 [-14.97, -11.88] | 32 | 2.96 | -4.54 |

- The temple and building controls are flat per hit across their dose ranges.
- Research is not flat: the marginal forced research turn costs **-8.1** points (A1e → A3e/t0), against -4.75 for the first. So the cost is **convex** in depth.
- Every losing arm loses temple steps. For example, A3e/t0 has a temple sum of 10.60 against 13.20 for its baselines.

Timing (R6, `res=A1` in four disjoint 4-day windows, 28 blocks each, equal dose):

| window | days | centred | hits |
| --- | --- | --- | --- |
| w00 | 0-4 | -3.15 [-4.42, -1.88] | 0.62 |
| w08 | 8-12 | -2.71 [-4.06, -1.36] | 0.68 |
| w16 | 16-20 | -1.45 [-2.22, -0.68] | 0.57 |
| w21 | 21-25 | -1.51 [-2.16, -0.86] | 0.66 |

Buying early is **1.64 points dearer** than buying late.

Cross-arm regression (R10; 18 wave arms, 596 blocks; bootstrap CIs; R² = 0.61), in points per unit:
- temple step **+2.62** [+2.30, +2.92];
- building +1.58 [+1.19, +1.96];
- monument +11.49 [+7.76, +15.06];
- research level -0.33 [-0.87, +0.21];
- worker placed -0.06.

All the `w_*.jsonl` files were recomputed from disk on 2026-12-21 and the means match the doc. Copies are in `results/`.

## Verdict
Early research is causally bad, and its cost rises with depth. That is the opposite of the compounding hypothesis. Buying later is cheaper, so the "compounding premium" has the wrong sign. The money comes out of the temple track: Tikal 5 is worth about four times a research advance in the early game.

This wave measures benefit minus price only. Separating the two needed the free-grant arms ([2026-09-09-tzolkin-research-free-grant](../2026-09-09-tzolkin-research-free-grant/README.md)). Confounds: a crude forcing policy; a one-ply base agent; opponents who never research.

## Next
- Monument-row selection: [2026-09-09-tzolkin-research-monument-row](../2026-09-09-tzolkin-research-monument-row/README.md).
- Subsidies: [2026-09-09-tzolkin-research-gifts-and-census](../2026-09-09-tzolkin-research-gifts-and-census/README.md).
- Free grants: [2026-09-09-tzolkin-research-free-grant](../2026-09-09-tzolkin-research-free-grant/README.md).
- `wave2.sh` (the same arms under `mcts` search) was written and deliberately not run at machine load 325. It is still the open check that acquisition cost generalises beyond one-ply. `FINDINGS-eval.md` F57a only checked uptake.
- Don't re-run the one-ply forcing arms; the CIs are tight.

## Sources
- `rs/docs/FINDINGS-research-value.md` R4, R5, R6, R10, R17, "Binaries, and what produced what". Commit `5a8f9d1`.
- Data: `rs/data.nosync/races/w_{null,A1e,A3e,A3e_t0,A3l,AR1e,C3e,T6,T10,B3,B5,A1w00,A1w08,A1w16,A1w21}.jsonl` (rescued from the scratchpad on 2026-09-10 03:09Z).
- Code recovered from subagent transcripts `c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-ae56e323217f091d5.jsonl` (17:20-18:06Z) and `agent-a79d54e95e858af30.jsonl` (20:37-21:19Z).
- The scratch tree `<scratch>/rv/` (binaries `rlab-r2`…`r10`, per-version sources, `out/*.txt`, `census.*`, `evalcurve_*`, `pricecurve.txt`, `scan.txt`) no longer exists.
- Start and end times are approximate: wave scripts were written 17:50Z, and the doc was committed at 21:23Z.

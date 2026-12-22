---
id: 2026-09-09-tzolkin-research-eval-vs-causal
title: The evaluator's opinion of research vs the causal numbers - evalcurve, pricecurve, and the R16 proposal (R12, R14, R15, R16, R18)
area: tzolkin
kind: analysis
status: done
started: 2026-09-09 16:55 EDT
ended: 2026-09-09 17:23 EDT
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-research-value.md R12, R14-R16, R18; the evalcurve/pricecurve output files are lost)
related: [2026-09-09-tzolkin-research-free-grant, 2026-09-09-tzolkin-research-gifts-and-census, 2026-09-09-tzolkin-trackshape-per-track-race, 2026-09-09-tzolkin-tilt-research-tilted-agent]
---

## Question
Where exactly does `eval.rs` misprice research, compared with the causal grant and gift numbers? Is the error in magnitude, in timing (`uses`), or across tracks? Can a global `RESEARCH_SCALE` fix it? `FINDINGS-eval.md` F50-F57 had swept it and found no positive cell.

## Setup
- Code:
  - `rlab-r8 --evalcurve`: evaluate each real position twice, once as played and once with the levels written into `state.research`, and difference `eval::heuristic`. This gives the evaluator's whole opinion, including indirect terms.
  - `rlab-r9 --pricecurve`: the same double evaluation for every currency, on days 0-6, over 30 games and 820 player-turns.
  - The committed successor is `rs/src/bin/rlab.rs` @ `5a8f9d1`. The patches are in `../2026-09-09-tzolkin-research-forced-wave/code/rlab_commands.txt`.
- Pinned tree: `9bfcb6e`, the revision F50-F57 measured.
- Causal side: the free-grant, gift and regression numbers from the sibling records.

## Decision rule
none set. R16 was written as a proposal for the owner of `eval.rs`; this workstream did not touch that file.

## Results
Calibration table (R15), evaluator against causal value:

| thing | eval | causal | eval / causal |
| --- | --- | --- | --- |
| corn +1 | +0.53 | +0.60 | 0.88× |
| wood +1 | +1.00 | +1.05 | 0.95× |
| best available temple step | +7.74 | +5.19 | 1.5× high |
| building | +0.46 | +1.58 | 0.29× |
| Agriculture maxed | +0.97 | +7.49 | 0.13× |
| Extraction maxed | +1.11 | +4.51 | 0.25× |
| Architecture maxed | +1.12 | +23.52 | **0.05×** |
| Theology maxed | +1.13 | +15.96 | 0.07× |

- Per-track error (R12/R13): the four maxed tracks span 5.2× causally but only 1.12× in the evaluator (+1.13 to +1.27). No scalar can fix that.
- Depth (R18): the evaluator puts 56-61% of a track's depth value on level 2. Causally, 45-65% sits on level 3. The cause is the `lvl == 2 && horizon > 0.15 → +0.4` step. Without it, `research_step_value`'s Architecture shares are 0.154/0.436/0.410, against a causal 0.186/0.369/0.445.
- Time shape (R14), relative value at days 0/7/14/21:
  - `uses` alone: 1.000 / 0.952 / 0.619 / 0.286;
  - causal: 1.000 / 1.023 / 0.483 / 0.302;
  - whole evaluator: 1.000 / 0.661 / 0.426 / 0.167.
  `uses` fits. Other terms decaying linearly drag the whole evaluator down.
- In the early game, a research level at Tikal 1/3 is worth +4.4 to +10.5 causally, against +0.17 to +0.77 in the evaluator (20-60× low). Tikal 5 (two temple steps) is +10.3 causally and +15.5 in the evaluator.

R16 proposal, scale-neutral (total held at 7.45): per-track sums A 1.08, R 0.65, C 3.40, T 2.31, keeping the within-track shape. Plus: delete the `lvl==2` +0.4 step; leave `uses` alone; do not raise `RESEARCH_SCALE`.

## Verdict
The evaluator is well calibrated on liquid currency and badly calibrated on engines that compound. Buildings are 3.5× too low and research tracks 4-19× too low. The error differs by track, so a global scale cannot express it.

Even correctly priced, every track measured costs more to acquire than it returns. The fix would change which track the agent researches (Architecture rather than Extraction), not how much it researches.

## Next
- R16 was turned into a pre-registered race: [2026-09-09-tzolkin-trackshape-per-track-race](../2026-09-09-tzolkin-trackshape-per-track-race/README.md). It was built, and only its null arm was partially run.
- The user's tilt agent: [2026-09-09-tzolkin-tilt-research-tilted-agent](../2026-09-09-tzolkin-tilt-research-tilted-agent/README.md).
- Don't sweep `RESEARCH_SCALE` again. F50-F57 and R12/R13 say why it cannot work.

## Sources
- `rs/docs/FINDINGS-research-value.md` R12, R14, R15, R16, R18 (commit `5a8f9d1`).
- The raw outputs `<scratch>/rv/out/evalcurve_*`, `pricecurve.txt` and `reg.py` output were not rescued (only `*.jsonl` were copied on 09-10), so these numbers exist only in the doc.
- `reg.py` source was recovered: `../2026-09-09-tzolkin-research-forced-wave/code/08_reg.py.cmd.txt`.
- Confidence: medium-high. The numbers are from the doc and cannot be recomputed.

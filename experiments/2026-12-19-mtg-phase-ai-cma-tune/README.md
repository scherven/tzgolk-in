---
id: 2026-12-19-mtg-phase-ai-cma-tune
title: CMA-ES tuning of phase's play-AI numbers on FDN Limited pods (our version of phase's ai_tune)
area: mtg
kind: run
status: done
started: 2026-12-19 12:16
ended: 2026-12-20 15:14
machine: mac
asked_by: user
recorded: reconstructed (run folder heur-tune-phase, tune.log, validation scores in transcript 4a81ad7f; see Sources)
related: [2026-12-19-mtg-heur-ga-values, 2026-12-18-mtg-phase-ai-fair-play]
---

## Question
Phase tunes its AI only on three constructed duel decks. Do its evaluation weights, profile and keyword numbers have headroom on FDN Limited? The user asked: "try adapting phase's ai_tune while the GA runs". A gain would mean a stronger phase baseline and teacher for free.

## Setup
- Code:
  - commit 5d55752: `mtg/tools/tune_phase.py`. It is a CMA-ES whose candidate is a `cfg=` overlay for the phase seat:
    - 9 EvalWeights factors, `exp(0.5x)`;
    - risk_tolerance, interaction_patience and stabilize_bias;
    - 10 keyword numbers;
  - the same commit added the `cfg=` overlay to the room's phase agent.
- Fitness: `phase:hard:play=1:hdraft:cfg=CAND*4` vs `phase:hard:play=1:hdraft*4`. Our heuristic drafts and builds for both, so only play differs. Candidates in a generation share deals, and the untuned mean is measured alongside.
- trainctl job `heur-tune-phase` = `lab_job.py mtg/data.nosync/heur-lab/tune-phase-steps.json` (`code/tune-phase-steps.json`):
  - tune: `--gens 20 --lam 12 --rooms 60 --threads 4`, about 80 min per generation;
  - final: copy `cma/final-cfg.json`;
  - three 600-room validations, seed 9900, binary `mtg3`, 4 threads.
- Phase-AI arm: phase itself is the subject and the baseline.

## Decision rule
None written. Implicitly: keep the tuned config only if the 600-room validation against untuned phase is above 0.5 beyond its CI.

## Results
- CMA log (`results/tune.log`): generation means 0.44–0.54 (±0.045, about 480 games each); best candidate per generation 0.47–0.56.
- σ never shrank (0.60 → 0.69). That is the optimizer finding no slope.
- Final config: `results/final-cfg.json`, e.g. board_power ×3.6, synergy ×0.12, hexproof_flat 5.2.

Validation, 600 rooms each, re-scored in the session with `code/agentwr.py`:

| Match | Win | Games |
|---|---|---|
| tuned phase vs untuned phase | **0.506** ±0.014 | 4,813 |
| tuned phase vs heuristic | 0.703 ±0.013 | 4,405 |
| untuned phase vs heuristic | 0.699 ±0.014 | 4,433 |

## Verdict
- No gain. Phase's Limited play is insensitive to these numbers, or any effect is under about 1.4 points.
- The large final-config multipliers are noise-fitted, so don't ship them.
- Untuned fair phase beats our heuristic about 70% in mixed pods with identical heuristic drafts. That's larger than the 8-point edge seen in the 40-room fair test, which had phase drafting.

## Next
- Fed the play-nothing investigation's conclusion: "don't pour more time into phase's search settings" (2026-12-21-mtg-phase-ai-deep-search, 2026-12-21-mtg-phase-ai-argmax).
- Don't re-run CMA on these parameters without a new genome or a much larger budget.

## Sources
- `mtg/data.nosync/heur-lab/tune-phase/{tune.log,final-cfg.json,val-*.log}`.
- `mtg/data.nosync/runs/heur-tune-phase/`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`:
  - user request 2026-12-19 16:56 UTC;
  - progress 12-19 20:51 to 12-20 06:30 UTC;
  - validation scores in a Bash result at 2026-12-21 04:17 UTC, quoted above;
  - verdict line in the assistant message of 04:19 UTC.
- This result is not in any committed report; memory still called it "running".
- High confidence.

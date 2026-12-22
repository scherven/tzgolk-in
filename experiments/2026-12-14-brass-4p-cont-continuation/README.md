---
id: 2026-12-14-brass-4p-cont-continuation
title: 4p-cont continued, i3377 to i15385 (cont-night, cont-day, cont-next); is plain PPO still improving?
area: brass
kind: run
status: stopped
started: 2026-12-13 21:15
ended: 2026-12-16 11:14
machine: mac
asked_by: user
recorded: reconstructed (run folder 4p-cont, campaign files, bench/run_curve.jsonl, LEAGUE.md, transcript d34fba56)
related: [2026-12-13-brass-cont-long-vs-styles, 2026-12-13-brass-average-probe, 2026-12-14-brass-pottery-restart]
---

## Question
Plain PPO is the best training method found for Brass. Does 4p-cont keep getting stronger with more iterations, and where does it flatten? The user approved each leg: "Yes, run it" (night), "Yes, run it" (day), and "run 4pcont after the pottery test, and when that finishes let me know how it went" (next).

## Setup
- Code: `a493978` (`cont-night.json`, to 08:00 Dec 14), `eb14dd3` (`cont-day.json`, to 08:00 Dec 15), `0738666` (`cont-next.json` + `brass/tools/cont_next.py`, 24 h after brass-pottery, then a self-measurement into `bench/cont-next-summary.txt`). Same settings throughout (from the i2603 init chain, 1,000 games, 6 threads, residual, eval every 25 vs i2603).
- Legs: night 21:15 Dec 13 – 08:00 Dec 14 (i3377 → i6019; slowed 23:38–04:47 by the average probe); day 09:41 Dec 14 – 08:00 Dec 15 (i6019 → i12069, ~12.5 s/it); next started after the Pottery test (~00:09 Dec 16, paused/resumed by `resume_at.py`), stopped 11:14 Dec 16 at i15385 at the user's "stop the training".
- Measurement: `brass/tools/run_curve.py`, 1 seat, 4,000 deals per checkpoint (commands in `code/session_commands.sh`).
- `4p-cont-final` (`brass/data.nosync/inits/4p-cont-final.*`) was exported from this run for the Pottery test.

## Decision rule
None preset beyond "is it still improving" (each leg was approved separately).

## Results
| 4p-cont, 4,000 deals | i3370 | i4500 | i6010 | i8000 | i10000 | i12060 |
|---|---|---|---|---|---|---|
| vs 3 × i2603 (± 0.16) | +1.39 | +1.86 | +2.45 | +2.41 | +3.13 | +3.53 |
| vs 3 × 4p-a (± 0.18) | +3.35 | +3.04 | +3.79 | +3.78 | +5.61 | +5.69 |

- i6010 alone vs 3 × earlier / reverse: i3370 +1.07 / −2.17; i4500 +0.68 / −1.29.
- i12060 alone vs 3 × earlier / reverse: i6010 +0.97 / −2.77; i9000 +0.66 / −1.45.
- Gains came in steps (vs 4p-a jump around i9000–10000, flat ~+5.7 after; vs i2603 rose again in the last 1,000).
- Leg 3 reached i15385; its end-of-run checks never ran (no `cont-next-summary.txt`). In-run evals vs i2603 are in `results/eval_summary.txt`.
- Full table in `selfplay/LEAGUE.md`; `results/run_curve.jsonl`.

## Verdict
Plain PPO kept improving through i12060, slowly and in steps: about +1 VP per ~3,000 iterations vs i2603 and +2 vs 4p-a over the day leg. 4p-cont i12060+ is the strongest raw net measured; search on it was never measured.

## Next
- Unmeasured: 4p-cont i12060 → i15385, and search on 4p-cont. Run `run_curve.py 4p-cont` at i15385 before continuing.
- Disk: nets thinned to one per 100 iterations on 2026-12-16 (`selfplay/tools/thin_nets.py`), so some checkpoints named above no longer exist unless they were protected.

## Sources
`brass/data.nosync/runs/4p-cont` (status at i15385, eval/), `brass-cont-night.log`, `brass-cont-day.log`, `brass-cont-next.log`, `brass-resume.log`, `bench/run_curve.jsonl`; `selfplay/LEAGUE.md`; transcript d34fba56 (02:15Z, 14:30–18:58Z Dec 14; 14:26Z Dec 15; 00:03Z, 14:14Z, 16:13–16:15Z Dec 16). High confidence.

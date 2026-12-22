---
id: 2026-12-09-brass-4p-cotton-plan
title: 4p-cotton, a forced cotton plan on one seat to teach the net to use cotton
area: brass
kind: run
status: stopped
started: 2026-12-09 13:23
ended: 2026-12-09 15:44
machine: mac
asked_by: user
recorded: reconstructed (run folders 4p-cotton and 4p-cotton-nan, memory brass-engine.md, transcript d34fba56)
related: [2026-12-09-brass-local-max-probes, 2026-12-09-brass-4p-a-b]
---

## Question
Self-play nets never build cotton (0.02 mills per player-game). Is cotton weak, or an exploration failure? The user asked whether selling is "too difficult to capture", then chose "Yes, forced starts", adding "i do think that cotton is weak tbh (from personal experience), but it does have its uses."

## Setup
- Motivating probe (code in `code/session_commands.sh`: `sells.py`, `cotton.py`): 12 self-play games of 4p-b in all seats; forced best cotton build at 12 canal positions played out vs the net's move.
- Code: forced-plan feature `--plan N --plan-prob P` in `selfplay` + Brass cotton plan in `brass/ai/src/lib.rs` (committed in `afe7876`/`fd05ddc`); campaign `brass/ai/campaigns/cotton.json`: init 4p-b i502, `--plan 1 --plan-prob 0.5` (in half the games one seat must build a cotton mill whenever it can until it has 2; forced moves trained with their true log-prob).
- First attempt went NaN at iteration 90 (kept as `runs/4p-cotton-nan`). Fix: `LOGP_FLOOR` (no push-down below p = 1e-3 in plan runs) and a NaN guard. Restarted 14:48.

## Decision rule
Stated at launch: success if the forced seat's margin rises toward 0, free cotton builds rise, and strength holds vs 4p-b and BrassZero. "If the margin stays around −30 for hundreds of iterations, that's evidence cotton really is weak."

## Results
- Probe: 4p-b sells 2.3 per player-game (1.65 manufacturer, 0.67 pottery, 0.02 cotton); ~70% of VP from links and flipped coal/iron/beer. Forced cotton build lost 17.7 VP on average in play-outs (but those play-outs never sell cotton).
- NaN run: forced-seat margin −29 → −26 by i89; parity warnings from i6; NaN at i90.
- Restarted run, forced seat margin: i1 −30.6, i25 −24.6, i50 −23.6, i100 −22.3, i164 −22.7. Free cotton share of moves ~1.2–1.3%, flat. Strength vs own i100: +0.18 ± 0.66 (i125), −0.63 ± 0.71 (i150).
- `results/eval_summary.txt`, `results/session_outputs.txt`.

## Verdict
Stopped at i164 before any conclusion, when the user rejected forced plans: "i think forced plans are a bad idea here. We need to extend the early training code so it catches more of these." and "May as well stop the 4pcotton, we'll find it with better tools." The margin had plateaued around −23. Lesson kept: forced moves with negative advantage drive logits to −∞ without a floor.

## Next
Replaced by the LEAGUE.md toolset (habits, exploiters, untrained windows, restarts, style slots). Cotton later got a style slot that never moved it ([2026-12-10-brass-4p-styles]). Don't use forced plans on trained moves again; restarts (D2) are the on-policy replacement ([2026-12-14-brass-pottery-restart]).

## Sources
`brass/data.nosync/runs/4p-cotton`, `4p-cotton-nan` (log.jsonl, ppo.log, eval), `brass-cotton.log`; memory `brass-engine.md`; `brass/docs/local-maximum.md`; transcript d34fba56 18:17–20:50Z Dec 9. High confidence.

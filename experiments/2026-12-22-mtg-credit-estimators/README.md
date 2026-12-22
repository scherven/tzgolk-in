---
id: 2026-12-22-mtg-credit-estimators
title: Which advantage estimate carries the most real signal (per-turn decay, a critic that sees coming draws)
area: mtg
kind: probe
status: running
started: 2026-12-22 15:30
ended: 
machine: pc
asked_by: user
recorded: live
related: []
---

## Question
The user (2026-12-22, after the floor discussion): "what are ways that we can fix those actual issues from the report", then "keep
investigating" and "you have a few hours now, so just keep testing stuff until i return". The issues are those of
`reports/Search and training vs Magic 2026-12-22.md`: noisy win/loss credit, a weak value estimate, steps that hide their meaning.

This record takes the first: which way of turning a game's result into each decision's advantage gives a policy update with the most
real signal per game? Arms that were proposed and never measured:
1. decay per game turn instead of per decision (`ppo.py`'s `gae` multiplies by lambda at every decision of the seat; at 0.85 the result
   weighs 20% ten decisions before the end);
2. a critic that reads the coming draws of both libraries (`critic_fit.py --oracle`; queued as `045-noise-v5-crit-oracle` on
   2026-12-21 and dropped unrun), so that luck of the draw is taken out of the return;
3. a better cross-fitted critic without the draws (`--kind ents`), to tell "better critic" from "sees the draws".
The answer picks what a training A/B should test first.

## Setup
- Earlier work, not repeated: `2026-12-21-mtg-lab-ppo-noise` (c08: critical batch 23,100 games at lambda 0.8; lambda 0 4,400,
  1.0 292,000; draws about half of the advantage variance). Same tools, a newer net.
- Net: `runs/play-steps/nets/i00080.safetensors` (steps mode, no floor; the newest trained play net), its own program
  `runs/play-steps/bin/mtg-play.exe`, its env (FDN, bridge decks `runs/bridge/decks/current.jsonl`).
- Data: 20,000 self-play games, `gen_selfplay.py ... -- --mode 1 --lanes 64`, seed 31, into `mtg/data.nosync/lab/sp-steps80`,
  then `mtg-play extras` on every chunk (coming draws).
- Tools: `mtg/tools/ppo_noise.py` (changed here: run folder from `NOISE_RUN`, CUDA, the per-turn variants), `critic_fit.py`.
  Job: trainctl `credit-lab` on the PC (a `lab_queue.py` lane, 8 threads; the GPU steps run in the same lane, one at a time).
- Arms (advantage variants; 400 groups of 50 games):
  - `gae0.85` with the run's dense critic: the base (the plan's setting). Also `gae0.0, 0.5, 0.95, 1.0`.
  - `tgaeL`: lambda 1 inside a game turn, times L when the seat's next decision is in a later turn; L = 0.5, 0.7, 0.85, 0.95.
  - the same variants with the `ents` critic and with the `ents --oracle` critic (5 folds).
- Measures: critical batch (games at which half a gradient is signal, Adam units) and `worth`: the first-order win-rate gain of an
  Adam step along each variant's true gradient, judged by the `gae1.0` gradient with the run's critic (unbiased whatever a critic says).
- No phase-AI arm: this measures gradients, not strength.

## Decision rule
Set before any gradient was computed. As rule 3 of the earlier record: an arm is worth a training A/B if its real gain per step of
equal noise, judged by `gae1.0`, is at least 1.22 times the base's (1.5 times fewer games), with the 95% interval clear of 1. If
several pass, the A/B takes the largest and the cheapest to build. If none passes, credit assignment by these means is not the lever
and the next test is the value estimate's inputs.

## Results

## Verdict

## Next

## Sources

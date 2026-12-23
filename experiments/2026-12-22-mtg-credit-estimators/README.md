---
id: 2026-12-22-mtg-credit-estimators
title: Which advantage estimate carries the most real signal (per-turn decay, a critic that sees coming draws)
area: mtg
kind: probe
status: done
started: 2026-12-22 15:20
ended: 2026-12-22 15:50
machine: pc
asked_by: user
recorded: live
related: [2026-12-21-mtg-lab-ppo-noise, 2026-12-22-mtg-credit-lambda-ab, 2026-12-22-mtg-value-race-features]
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
20,000 games (2.19 million decisions), 400 groups of 50. Files: `results/stats-*.txt`, `results/worth-*.txt`. Parity: recomputed
log-probabilities match the recorded ones to 1.4e-4; the random-sign control has no signal (z -1.7). The run's critic explains 0.36 to
0.39 of the result on these games.

**How little of the result reaches a decision today** (chunk 0; a seat makes 54.5 decisions a game, 4.0 per game turn it acts in).
Weight of the final result in a decision's advantage at lambda 0.85 per decision: game turns 1-4 mean 0.011 (median 0.0005), 5-8
0.020, 9-12 0.076, 13-16 0.163, 17+ 0.242. With 0.85 per game turn it would be 0.20, 0.30, 0.45, 0.59, 0.68.

**Run's own critic** (`worth-base.txt`; real gain = win-rate gain of an Adam step along the variant's true gradient, judged by the
unbiased lambda 1 gradient, relative to the base; critical batch in Adam units):

| advantage | critical batch, games | real share of its signal | real gain / base (95%) |
|---|---|---|---|
| lambda 0.85 per decision (base) | 13,500 | 0.70 | 1.00 |
| 0.8 | 10,300 | 0.63 | 1.09 ± 0.02 |
| 0.5 | 4,600 | 0.43 | 1.33 ± 0.13 |
| 0.0 | 3,000 | 0.31 | 1.41 ± 0.21 |
| 0.95 | 36,900 | 0.89 | 0.67 ± 0.05 |
| 1.0 | 153,000 | 1.00 | 0.36 ± 0.08 |
| per turn 0.5 | 21,100 | 0.76 | 0.82 ± 0.05 |
| per turn 0.7 | 32,700 | 0.86 | 0.70 ± 0.05 |
| per turn 0.85 | 58,100 | 0.97 | 0.55 ± 0.06 |
| per turn 0.7 and 0.95 per decision | 18,800 | 0.76 | 0.88 ± 0.03 |
| per turn 0.85 and 0.95 per decision | 24,900 | 0.82 | 0.79 ± 0.04 |
| the result alone, no critic | 223,000 | 0.90 | 0.33 ± 0.08 |

**Other critics** (5 folds, each game judged by a critic that never saw it; real gain against the base row above):

| critic | explains of the result | lambda 0.85 | 0.5 | 0.0 | per turn 0.5 |
|---|---|---|---|---|---|
| run's dense critic | 0.36-0.39 | 1.00 | 1.33 ± 0.13 | 1.41 ± 0.21 | 0.82 ± 0.05 |
| `ents` (reads the cards, sees the hidden hand) | 0.397 | 1.08 ± 0.10 | 1.55 ± 0.18 | 1.71 ± 0.24 | 0.91 ± 0.13 |
| `ents` + the next 12 cards of both libraries | 0.417 | 1.05 ± 0.11 | 1.45 ± 0.17 | 1.53 ± 0.22 | 0.92 ± 0.14 |

## Verdict
By the rule (1.22 times the base, interval clear of 1):
- **Decay per turn: fails, in the wrong direction.** Every per-turn arm is worse than the base (0.55 to 0.88). Letting more of the
  result through adds more noise than it removes bias. My proposal was wrong for this net.
- **A critic that sees the coming draws: fails.** It explains only 0.02 more of the result than the same critic without them, and
  its updates are no better (1.05 against 1.08 at lambda 0.85). Luck of the draw, as far as a critic fitted on 15,000 games can read
  it from the next 12 cards, is not what makes the return noisy.
- **A better critic at the same lambda: no clear gain** (1.08 ± 0.10).
- **Lower lambda passes:** 0.5 gives 1.33 ± 0.13 with the run's critic and 1.55 ± 0.18 with the `ents` critic; 0 gives 1.41 and
  1.71. The same direction as `2026-12-17-mtg-play-ab3-dense-gae08` (0.8 beat 0.95).

Caution on the last point: at lambda 0.5 more than half of the step follows the critic, not the result (real share 0.43). This
measure is first-order at one trained net; errors of the critic that repeat from update to update don't average out the way noise
does. Only training can say whether the gain holds: `2026-12-22-mtg-credit-lambda-ab`.

Limits: one net (play-steps i00080, no floor), its critic taken from the run's iteration 88, FDN, bridge decks.

**Contradicted in training, added 20:30:** lambda 0.5 lost to 0.85 in training, from random weights (0.484 +- 0.008 over two seeds) and continuing a trained net (0.485 +- 0.011): `2026-12-22-mtg-credit-lambda-ab`. The gain ratio here is one step at one net and did not carry over.

## Next
- `2026-12-22-mtg-credit-lambda-ab`: lambda 0.5 against 0.85 from random weights, two seeds.
- Not worth building: per-turn decay, luck subtraction through a draws-aware critic.
- Open: where the signal sits by kind of decision, and whether keeping the top quarter of decisions (arm C of the model tests)
  shows up in this measure.

## Sources
- `mtg/data.nosync/lab/sp-steps80` (games and extras), `mtg/data.nosync/lab/credit/{base,crit-ents,crit-oracle,g-ents,g-oracle}`.
- Job `credit-lab`, steps 010 to 024 (`mtg/data.nosync/runs/credit-lab/queue/cpu`).
- `experiments/2026-12-21-mtg-lab-ppo-noise` (method and the c08 numbers).

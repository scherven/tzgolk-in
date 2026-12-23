---
id: 2026-12-22-mtg-credit-action-critic
title: A critic that judges each action (Q minus V) as the advantage: real signal against plain GAE
area: mtg
kind: probe
status: done
started: 2026-12-22 15:58
ended: 2026-12-22 16:08
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-estimators, 2026-12-22-mtg-credit-by-kind-keep]
---

## Question
`mtg/MODEL_TRAINING_PLAN.md` holds back one idea: a critic that judges each action instead of each position (VRPO,
arXiv 2605.19235), "try it if the main run stalls". `2026-12-22-mtg-credit-by-kind-keep` found that attacks and blocks carry about
half of an update's real gain while the position critic credits them with a fraction of it. Before anyone builds it into the
trainer: on logged games, does an advantage made from an action-value critic (Q of the action taken minus V, blended with what
came after) carry more real signal per game than plain GAE from the same fit? Asked under the user's "keep testing stuff until i
return" (2026-12-22).

## Setup
- Data, net and measure as in `2026-12-22-mtg-credit-estimators` (20,000 games of play-steps i00080, real gain judged by the lambda 1
  gradient with the run's own critic).
- `code/q_fit.py`: V and Q fitted together, 5 folds (chunk number mod 5), 4 passes; Q's residual per legal action from the action's
  feature row (which in steps mode holds the fight's facts) and its id, centred under the collecting policy; V = sum over legal
  actions of pi x Q. Output to `mtg/data.nosync/lab/credit/crit-q`.
- `mtg/tools/ppo_noise.py` (this commit): `qgaeL` = (Q - V) + L x [(next V or the result) - Q + the next decision's advantage].
  L 0 is Q - V alone, L 1 is result - V. Command: `ppo_noise.py grads --critic .../crit-q --out .../g-q --variants
  gae0.85,gae0.8,gae0.5,gae0.0,gae1.0,qgae0.0,qgae0.3,qgae0.5,qgae0.7,qgae0.85,qgae0.95,ent`, then `worth --judge-out .../base`.
- Foreground on the GPU, 2 CPU threads, while the lambda A/B trains.

## Decision rule
Set before the fit. The action critic is worth building into the trainer if its best `qgae` row has at least 1.22 times the real
gain of the best plain `gae` row made from the same fit's V, with the 95% interval of that ratio clear of 1. Otherwise it stays
held back. (Against the base, lambda 0.85 with the run's critic, is reported too but decides nothing: a new V fit alone may differ.)

## Results
`results/worth-q-vs-base.txt`, `results/worth-q-vs-own-gae0.txt`, `results/stats-q.txt`, `results/q_fit_log.jsonl`.

**The fit.** First try, as planned (Q's residual trained on who won): it learned nothing. Q - V had a standard deviation of 0.01
(margin units, win +2 / loss -2) and Q explained no more of the result than V (0.356 both). Changed before any gradient was
computed, and written into `code/q_fit.py` as stage 2: the residual is fitted to the one-step change of V (the seat's next
estimate, or the result, minus the estimate now), by squared error, same folds. V explains 0.35 to 0.38 of the result.
- On held-out games the action taken explains **2.0% of the one-step change** (correlation 0.14; the change has sd 0.34, the
  action's part 0.049). The other 98% of what lambda 0 calls an advantage is what happened between two decisions and the
  critic's own wobble.

**Real gain** (judged by the lambda 1 gradient with the run's critic; 400 groups of 50 games):

| advantage (V and Q from this fit) | critical batch, games | real share of its signal | real gain / base lambda 0.85 | / this fit's best plain row |
|---|---|---|---|---|
| plain lambda 0.85 | 12,700 | 0.71 | 1.06 ± 0.08 | 0.62 |
| plain 0.5 | 4,100 | 0.44 | 1.51 ± 0.17 | 0.89 |
| plain 0.0 | 2,600 | 0.33 | 1.70 ± 0.24 | 1.00 |
| **Q - V alone (`qgae0.0`)** | **660** | 0.38 | **2.56 ± 0.43** | **1.51 ± 0.12** |
| `qgae0.3` | 970 | 0.38 | 2.36 ± 0.35 | 1.39 ± 0.06 |
| `qgae0.5` | 1,600 | 0.41 | 2.05 ± 0.27 | 1.21 ± 0.04 |
| `qgae0.7` | 3,500 | 0.50 | 1.66 ± 0.17 | 0.97 ± 0.06 |
| `qgae0.85` | 9,000 | 0.66 | 1.21 ± 0.09 | 0.71 ± 0.08 |

**Where the action critic sees something** (`results/by_kind.txt`, held-out, all 2.2 million decisions): share of the one-step
change explained by the action taken: priority 3.0% (correlation 0.17), attacks 0.8%, blocks 0.3%, targets and mulligans nothing;
game turns 1-6 3.7%, 7-12 2.4%, 13+ 1.1%. So its gain comes from priority decisions. Attack and block steps, which carry half of an
update's real gain (`2026-12-22-mtg-credit-by-kind-keep`), stay nearly unreadable one creature at a time: what one creature's
step is worth depends on the others'.

## Verdict
**Passes the rule:** the action critic's advantage has 1.51 ± 0.12 times the real gain of the best plain row from the same fit,
and 2.56 ± 0.43 times the plan's setting. Half of a 660-game update is signal, against 13,500 games today. It is worth building
into the trainer and testing in training.

The same caution as for a low lambda, and stronger: about 60% of such a step follows the critic's opinion of the action, not
results. This measure is first-order at one trained net with a critic fitted on 16,000 games it didn't judge. In training the
action critic has to be learned alongside, from fewer games, and its errors repeat from update to update.

Limits: play-steps i00080 (no floor), FDN; the Adam scaling is per variant; one fit, one seed per fold.

**Contradicted in training, added 20:30:** `--qadv 0.3` lost to base in training (0.438 +- 0.009 over two seeds; 0.455 continuing a trained net); `--qadv 0.7` led in one seed (0.513 +- 0.012): `2026-12-22-mtg-credit-qadv-ab`. The gain ratio here did not carry over.

## Next
- Trainer: an opt-in action critic (`ppo.py --qadv L`), fitted on earlier updates' games only so that it never judges games it
  was trained on, then an A/B from random weights against the same recipe without it
  (`2026-12-22-mtg-credit-lambda-ab` has the base arms).
- If it holds in training, mixing a little of the result back in (`qgae0.3`) costs only 8% of the measured gain and is the safer
  setting.

- Combat needs another fix than this one: judge the whole declaration (attackers as a set), not each creature's step.

## Sources
- `mtg/data.nosync/lab/credit/crit-q` (V, Q per record), `g-q` (gradients), `base` (the judge).
- VRPO, arXiv 2605.19235 (the idea; abstract only, as the training plan says).

---
id: 2026-12-22-mtg-credit-by-kind-keep
title: Where the update's real signal sits: by kind of decision, by stage, and with only the top share of decisions kept
area: mtg
kind: probe
status: done
started: 2026-12-22 15:55
ended: 2026-12-22 16:02
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-estimators, 2026-12-22-mtg-model-small-tests]
---

## Question
Follow-up to `2026-12-22-mtg-credit-estimators`, same games and measure (the user, 2026-12-22: "keep testing stuff until i return").
1. Which decisions carry the real signal of an update: priority, attacks, blocks, targets, mulligans; early, middle or late turns?
   This says where reshaping moves (attack sets, whole-turn lines) could pay.
2. Does keeping only the top share of decisions by |advantage| (`ppo.py --adv-keep`, arm C of the model tests, taken from manabot)
   raise the real gain per step of equal noise, before that arm spends a night of training?

## Setup
- Data, net, critic and measure as in `2026-12-22-mtg-credit-estimators` (20,000 games of play-steps i00080; real gain judged by the
  lambda 1 gradient over all decisions).
- Code: `mtg/tools/ppo_noise.py` with the new `@keepF` part (this commit). Command: `ppo_noise.py grads --out
  mtg/data.nosync/lab/credit/parts --variants ...` then `stats` and `worth`, run in the foreground on the GPU while the lambda A/B
  trains (2 CPU threads).
- Variants: `gae0.85` and `gae0.5`, each whole and `@keep0.25`, `@keep0.5`; `gae0.85@` priority, attack, block, target, mulligan,
  turns1-6, turns7-12, turns13-99.
- Note: a part's Adam scaling is that of the whole variant, so a part's "equal noise" is approximate.

## Decision rule
Set before the run. The filter is supported if `@keep0.25` has at least 1.22 times the real gain of its whole variant with the
interval clear of 1; contradicted if it is below 1 with the interval clear of 1. The parts by kind and stage are descriptive: no rule.

## Results
`results/worth-parts.txt`, `results/stats-parts.txt`. 400 groups of 50 games. Real gain relative to the whole lambda 0.85 update.

**Top share kept:**

| variant | real gain / whole 0.85 (95%) | real share of its signal |
|---|---|---|
| lambda 0.85, all decisions | 1.00 | 0.70 |
| 0.85, top half | 0.95 ± 0.02 | 0.73 |
| 0.85, top quarter | 0.77 ± 0.06 | 0.90 |
| lambda 0.5, all decisions | 1.33 ± 0.13 | 0.43 |
| 0.5, top half | 1.29 ± 0.12 | 0.46 |
| 0.5, top quarter | 1.06 ± 0.09 | 0.57 |

**By kind of decision** (lambda 0.85; share of decisions from chunk 0):

| part | share of decisions | real gain / whole | real share of its signal |
|---|---|---|---|
| priority | 60% | 0.45 ± 0.08 | 1.01 |
| attack | 22% | 0.36 ± 0.08 | 1.68 ± 0.41 |
| block | 8% | 0.15 ± 0.05 | 3.26 ± 0.99 |
| target | 8% | 0.01 ± 0.08 | unclear |
| mulligan | 2% | 0.03 ± 0.01 | 3.0 ± 1.6 |
| game turns 1-6 | 20% | 0.17 ± 0.05 | 1.76 ± 0.67 |
| turns 7-12 | 33% | 0.43 ± 0.05 | 1.74 ± 0.43 |
| turns 13+ | 47% | 0.39 ± 0.07 | 1.20 ± 0.33 |

"Real share" above 1 means the unbiased gradient sees more gain in that part than the lambda 0.85 advantage credits it with.

## Verdict
- **The top-quarter filter is contradicted by the rule** (0.77 ± 0.06 of the whole update at lambda 0.85; 1.06 against 1.33 at 0.5).
  What it keeps is cleaner (real share 0.90) but there is less of it. Keeping half costs little and gains nothing. On this measure
  arm C of the model tests would not pay. Caveat: a part is scaled by the whole variant's Adam scaling, and manabot's gain was
  measured in training from scratch, which this is not.
- **Combat is under-credited.** Attacks and blocks are 30% of decisions and carry about half of the real gain (0.36 + 0.15), and the
  lambda 0.85 advantage sees only a part of it (real share 1.7 and 3.3): the critic doesn't register what a block or an attack
  changes until later. Targets carry nothing measurable, though the report expected a lot from them.
- Early turns carry little (0.17 for 20% of decisions).

## Next
- Reshaping combat (attackers chosen as a set, the fight's outcome as an input) is where a change of the action format has the most
  real signal to win. Targets are not.
- Don't spend training time on `--adv-keep 0.25` before something else points to it.

## Sources
- `mtg/data.nosync/lab/credit/parts`; games `mtg/data.nosync/lab/sp-steps80`.

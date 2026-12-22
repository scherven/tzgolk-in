---
id: 2026-12-22-mtg-credit-critic-combat-sight
title: Is a critic over entity tokens still blind in combat?
area: mtg
kind: probe
status: done
started: 2026-12-22 17:28
ended: 2026-12-22 17:50
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-attack-declaration, 2026-12-22-mtg-credit-estimators]
---

## Question
`2026-12-22-mtg-credit-attack-declaration` found the dense critic blind in combat: a fit that also sees every option's feature row
explains 0.14 (attacks) and 0.33 (blocks) of the value change across a declaration, against 0.04 and 0.13 from the observation.
The entity tokens carry attacking, blocked and blocking flags per permanent. Does a critic over the tokens (the `ents` fit of
`2026-12-22-mtg-credit-estimators`, EV 0.397) already see the fight, so the cheap fix is "critic reads the tokens"?

## Setup
- Same data and script as the declaration record (`code/declaration_fit.py`, copied with one new argument: the directory V comes
  from). V from `mtg/data.nosync/lab/credit/crit-ents`. The fits themselves still read the dense observation and option rows.
- Compare, per kind, the share `seen` explains over a change measured with the tokens critic against the dense one.

## Decision rule
Set before the run. The tokens critic "sees combat" if `seen` explains under half of what it did with the dense critic
(under 0.07 for attacks, under 0.17 for blocks). If it stays near the dense numbers, tokens don't carry what the options do.

## Results
`results/first_step_only.txt` (the first run, `results/attack.txt` and `block.txt`, lacks the `seen1` column). A control was added
after the first run: `seen1` reads the options of the first step only, because the last step's option rows depend on the steps
chosen before it, so `seen` leaks part of the choice on declarations of two or more steps. Share of the change explained:

| V from | kind | state | seen1 (first step's options) | seen | decl |
|---|---|---|---|---|---|
| dense critic | attacks | 0.043 | 0.100 | 0.138 | 0.168 |
| tokens critic | attacks | 0.053 | 0.109 | 0.154 | 0.176 |
| dense critic | blocks | 0.127 | 0.288 | 0.332 | 0.427 |
| tokens critic | blocks | 0.124 | 0.288 | 0.341 | 0.432 |

## Verdict
**No: the tokens critic is as blind as the dense one** (0.109 and 0.288 against the rule's 0.07 and 0.17). The attacking and
blocking flags on the tokens don't give it what the options' rows hold (the fight worked out: damage through, trades, the
counter-attack).

Two corrections to `2026-12-22-mtg-credit-attack-declaration`:
- Its `seen` overstated what is knowable before the choice on multi-step declarations. The clean figure is `seen1`: 0.10 for
  attacks and 0.29 for blocks. The choice then adds 0.07 and 0.14, more than that record said (0.03 and 0.09).
- `state` alone explains 0.04 to 0.13 with the critic's own inputs. A calibrated critic would leave 0 there, so part of this is
  the critic fitting combat steps badly (they are 30% of decisions), not only missing inputs.

## Next
- Give the critic the options' rows pooled at combat steps (or the combat facts as inputs) and re-measure real gain by kind.
- A critic weighted or headed per decision kind, to remove the part `state` explains.

## Sources
- `mtg/data.nosync/lab/credit/crit-q`, `crit-ents`; `mtg/research/bridge2/EXTRAS.md` (token fields).

---
id: 2026-12-22-mtg-credit-attack-declaration
title: Can a critic read an attack when it sees the whole declaration instead of one creature's step?
area: mtg
kind: probe
status: running
started: 2026-12-22 16:12
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-action-critic, 2026-12-22-mtg-credit-by-kind-keep]
---

## Question
Attacks and blocks carry about half of an update's real gain, but an action critic reads almost nothing from one creature's step
(0.8% and 0.3% of the one-step value change; `2026-12-22-mtg-credit-action-critic`). Is that because a step alone means little and
the whole declaration would be readable, or because what combat is worth can't be read from the position at all and only shows in
results? The first would say "judge and choose attackers as a set"; the second that a new action format wouldn't help credit.
(The user, 2026-12-22: "keep testing stuff until i return"; they called whole-turn lines "closer to how humans play".)

## Setup
- Data: the 20,000 games of `2026-12-22-mtg-credit-estimators`; V and per-step Q from `mtg/data.nosync/lab/credit/crit-q`.
- Code: `code/declaration_fit.py DATA CRITQ results/attack.json attack` and `... block`. A declaration is a run of one seat's
  consecutive attack (block) steps in a game turn; its change is V at the seat's next decision after it, or the result, minus V at
  its first step. Train chunks 0-12, early stop on 13, test 14-19; 3 seeds averaged.
- Arms: `state` (control: the position at the first step, no choices), `decl` (state + the chosen options' feature rows pooled),
  `steps` (the per-step action-critic residuals summed, no new fit).

## Decision rule
Set before the fit. "A set is readable where steps are not" if, on declarations of two or more steps, `decl` explains at least
twice the share `steps` does and at least 0.02 more than `state`, with the bootstrap intervals apart. If `decl` is no better than
`state`, combat's worth is not readable from these inputs by a critic, whatever the format.

## Results

## Verdict

## Next

## Sources

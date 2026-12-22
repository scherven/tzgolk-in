---
id: 2026-12-22-mtg-credit-attack-declaration
title: Can a critic read an attack when it sees the whole declaration instead of one creature's step?
area: mtg
kind: probe
status: done
started: 2026-12-22 16:12
ended: 2026-12-22 16:16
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
`results/attack.txt`, `results/block.txt` (second run; the first run's `decl` blew up on unbounded sums and had no `seen` control,
both changed in `code/declaration_fit.py` before this run). Share of the value change across a declaration explained on test games:

| | declarations | state | seen (state + all options' rows) | decl (+ what was chosen) | per-step residuals summed |
|---|---|---|---|---|---|
| attacks, all | 70,955 | 0.043 | 0.138 | 0.168 | 0.004 |
| attacks, two or more steps | 41,959 | 0.037 | 0.148 | 0.180 | 0.003 |
| blocks, all | 32,424 | 0.127 | 0.332 | 0.427 | -0.003 |
| blocks, two or more steps | 14,870 | 0.099 | 0.323 | 0.419 | -0.005 |

Intervals in the files; all the differences between neighbouring columns are clear of 0.

## Verdict
By the rule, **a declaration is readable where steps are not**: `decl` explains 0.18 (attacks) and 0.42 (blocks) of the change
against 0.003 and -0.005 for the summed steps, and 0.14 and 0.32 more than `state`.

Most of that is not the choice, though. `seen` alone, with no knowledge of what was chosen, explains 0.14 and 0.33: **the critic
is blind in combat.** Its input is the dense observation, which doesn't show the attack (the combat bytes are opt-in,
`MTG_COMBAT_OBS`, and off in this run); in steps mode the fight's numbers sit on the options, which only the policy reads. The
choice itself adds 0.03 for attacks and 0.09 for blocks on top, still 10 to 30 times what a per-step action critic reads.

Limits: play-steps i00080, no floor; V is my offline fit on the same inputs as the run's critic; not centred under the policy.

**Corrected by `2026-12-22-mtg-credit-critic-combat-sight`:** `seen` leaks part of the choice on multi-step declarations (the last
step's options depend on earlier steps). With the first step's options only it is 0.10 (attacks) and 0.29 (blocks); the choice
adds 0.07 and 0.14. A tokens critic is just as blind.

## Next
- Cheapest fix, before any new action format: let the critic see combat (the combat bytes, or the options' rows pooled), then
  re-measure real gain by kind. Check what the floor-mode model's critic sees at attack and block steps before the long run.
- Then judge a declaration as one action (the action critic over the run, or attackers chosen as a set).

## Sources
- `mtg/data.nosync/lab/sp-steps80`, `mtg/data.nosync/lab/credit/crit-q`; `mtg/ai/src/play.rs` (combat bytes opt-in).

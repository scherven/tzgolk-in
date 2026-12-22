---
id: 2026-12-22-mtg-credit-critic-combat-sight
title: Is a critic over entity tokens still blind in combat?
area: mtg
kind: probe
status: running
started: 2026-12-22 17:28
ended: 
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

## Verdict

## Next

## Sources

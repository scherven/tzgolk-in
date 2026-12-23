---
id: 2026-12-22-mtg-credit-qadv70-seed2
title: Does the action critic at 0.7 beat base in a second seed?
area: mtg
kind: run
status: running
started: 2026-12-22 20:30
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-qadv-ab]
---

## Question
`--qadv 0.7` led base in its one seed (0.513 +- 0.012, `2026-12-22-mtg-credit-qadv-ab`), an arm added after 0.3 had failed.
Does it lead in a second seed?

## Setup
- Queue steps `280-cl-q70-s2` and `281-q70-vs-g85-s2` in job `credit-lab`: the recipe of the qadv test with `--qadv 0.7
  --seed 2`, against the existing `cl-g85-s2`, 2,000 deals, seed 9602. Scored by `../2026-12-22-mtg-credit-lambda-ab/code/report.py`.

## Decision rule
Set before the run, the same as the parent test: `--qadv 0.7` is better if the two seeds pooled beat base by more than
2 standard errors and it is ahead in both. Then it earns a longer test; otherwise the lead was noise.

## Results

## Verdict

## Next

## Sources

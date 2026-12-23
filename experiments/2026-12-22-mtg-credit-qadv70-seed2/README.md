---
id: 2026-12-22-mtg-credit-qadv70-seed2
title: Does the action critic at 0.7 beat base in a second seed?
area: mtg
kind: run
status: done
started: 2026-12-22 20:30
ended: 2026-12-22 21:02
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
`../2026-12-22-mtg-credit-lambda-ab/results/report-final.txt`. Seed 1: 0.513 +- 0.012. Seed 2: 0.480 +- 0.012.
Pooled: **0.496 +- 0.008**. No warning signs in the run (parity 2e-5, critic EV 0.37, entropy 0.28 / 0.24).

## Verdict
**The lead was noise.** `--qadv 0.7` is level with base over two seeds, ahead in one and behind in the other.
With 0.3 clearly worse (`2026-12-22-mtg-credit-qadv-ab`), the action critic as built gives nothing in training at this length.

## Next
- Leave `--qadv` off. If it is revisited, the change to try is not its weight but why what it knows is used up within ten
  updates (a critic that reads the opponent's possible replies, or judges whole declarations).

## Sources
- `mtg/data.nosync/runs/cl-q70-s1`, `cl-q70-s2`, `runs/credit-lab/results/q70-vs-g85-s*.jsonl`.

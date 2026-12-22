---
id: 2026-12-17-mtg-critic-study
title: Offline critic study - which critic design generalises on FDN play
area: mtg
kind: analysis
status: done
started: 2026-12-17 12:23
ended: 2026-12-17 12:33
machine: mac
asked_by: user
recorded: reconstructed (results file, report, scratch script)
related: [2026-12-16-mtg-fdn-play-night1, 2026-12-17-mtg-critic-fix-ab]
---

## Question
Why does the play critic memorise, and which critic design generalises to held-out games? Part of the Mac's answer to "try some different ones here" (user 12:21).

## Setup
- Code: `mtg/tools/critic_study.py` (72a8203). Uncommitted helper `code/fp.py`: share of each observation dimension's variance that is constant within a game (the "fingerprint" check).
- Data: 4,000 games played by `fdn-play-night1` i00136 for fitting (`critic-study/A`) and 1,000 held out (`critic-study/B`).
- Each design trains on the value losses only (lr 3e-4, minibatch 4096, 6 epochs); score = explained variance of the margin.
- Results: `results/results.json` (copy of `mtg/data.nosync/critic-study/results.json`).

## Decision rule
none set.

## Results

| design | best held-out | held-out at epoch 6 | train at epoch 6 |
|---|---|---|---|
| night1 critic, untrained | −0.08 | | |
| life-total least squares | 0.16 | | |
| full net, 4k games | 0.02 | −0.09 | 0.995 |
| full net without deck-list ids | 0.14 | −0.05 | 0.97 |
| full net, 30% card-id dropout | 0.23 | −0.01 | 0.99 |
| trunk frozen, heads only (detach) | 0.28 | 0.21 | 0.61 |
| **small net, dense obs + dense hidden only** | **0.35** | **0.35** | 0.44 |
| same, 1k games | 0.32 | 0.31 | 0.44 |

## Verdict
The card-id bag lets any net fingerprint individual games (each game gives ~135 correlated records with one label), so critics that see ids memorise in 1–2 epochs. A small dense-only critic generalises and stays stable however long it trains. This was the basis for `--critic-dense 64`.

## Next
`mac-play-dense` (`2026-12-17-mtg-critic-fix-ab`).

## Sources
- `reports/Mac experiments 2026-12-17.md` §1; `mtg/data.nosync/critic-study/{results.json,study.log}`.
- `code/fp.py` from `experiments/recovered/scratch/619014157578/scratchpad/fp.py`.
- Confidence: high.

---
id: 2026-12-04-wingspan-c3a-xp-playout-run
title: c3a: from scratch with an exploratory (weakened) greedy playout, xp=0.3
area: wingspan
kind: run
status: stopped
started: 2026-12-04 09:03
ended: 2026-12-04 16:19 (paused after gen 13)
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-04-wingspan-c2d-tuck-diagnosis, 2026-12-04-wingspan-rut-origin, 2026-12-04-wingspan-c3-exploration-runs]
---

<!-- wingspan-backfill -->

## Question

If greedy3 playouts cause the tuck blind spot, does an exploratory early playout (uniform bird choice and ε 0.3 in rounds 1–2, `xp=0.3`) move a fresh run off c2d's style and close the tuck gap?

## Setup

- Engine option `Playout::Greedy3X` (`xp=E,xpr=R`), `xarena --shadow`; committed later in `f6ebb53`/`0858d41`.
- c3a (`runs/c3a/config.json`): c2d settings (w256b6, value_q 0.5, 12k games, window all, 4,000 steps, 6,000 bootstrap) from scratch, `net_opts …,xp=0.3`.
- Sanity check on c2d gen 29 with and without xp (`data.nosync/experiments/c2-xplayout/`): arena 200 games, xarena 100 games.
- Style check `c3a-same-rut`: `data.nosync/experiments/c3a-rut/rut.py` (copied to `code/`) on xarena --shadow logs, seed 23, 200 games.

## Decision rule

Track xarena margin and tucked points per gen; for style, the bird-choice cosine between c3a and c2d must fall well below the noise floor (0.963) to count as a different style.

## Results

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 1 | 2026-12-04 09:13 | yes | 0.82 | 9.08 | -26.3 ± 3.9 | 91.6 / 65.3 |
| 2 | 2026-12-04 10:02 | yes | 0.92 | 11.78 | -22.1 ± 4.3 | 90.0 / 67.9 |
| 3 | 2026-12-04 10:51 | yes | 0.98 | 11.92 | -20.2 ± 4.1 | 90.9 / 70.7 |
| 4 | 2026-12-04 11:21 | yes | 0.96 | 13.12 | -19.1 ± 3.8 | 89.8 / 70.6 |
| 5 | 2026-12-04 11:52 | no | 0.96 | 13.28 | -17.6 ± 3.6 | 90.6 / 73.1 |
| 6 | 2026-12-04 12:23 | no | 0.98 | 15.32 | -16.5 ± 3.7 | 89.6 / 73.1 |
| 7 | 2026-12-04 12:55 | yes | 0.98 | 15.46 | -19.4 ± 3.9 | 91.2 / 71.8 |
| 8 | 2026-12-04 13:25 | yes | 0.94 | 14.9 | -17.3 ± 3.7 | 89.7 / 72.5 |
| 9 | 2026-12-04 13:57 | yes | 0.96 | 14.24 | -17.4 ± 3.9 | 90.2 / 72.8 |
| 10 | 2026-12-04 14:29 | no | 0.96 | 15.24 | -17.1 ± 3.8 | 90.3 / 73.2 |
| 11 | 2026-12-04 14:59 | yes | 0.96 | 15.16 | -17.4 ± 3.6 | 90.4 / 73.0 |
| 12 | 2026-12-04 15:31 | no | 0.98 | 14.94 | -18.4 ± 3.3 | 91.2 / 72.8 |
| 13 | 2026-12-04 16:03 | yes | 0.94 | 15.62 | -17.6 ± 3.5 | 89.5 / 71.9 |

- **`c3a-xp-playout`** (logged 2026-12-04 09:04:47): hypothesis: An exploratory early playout (uniform bird choice + eps 0.3 in rounds 1-2) lets self-play discover tuck engines. Flag/setup: `net_opts xp=0.3 (xpr=2); c3a from scratch, else c2d settings (w256b6, q50, 12k games, all-window, 4000 steps, 6000 bootstrap)`. Baseline: c2a-c2d (tucked ~3 pts/game vs their 11; xarena ~-19). Metric: xarena margin and tucked points per gen; gate/anchor. Result: **None**. Threshold: none. Decision: **running**. Note: sanity: gen29 xp vs gen29 0.48+-0.06; gen29 xp vs their net -13.3+-2.8 (same seeds w/o xp -14.7), tucked 3.9 vs 3.3
- **`c3a-same-rut`** (logged 2026-12-04 15:59:59): hypothesis: xp=0.3 early playouts move c3a off c2d's play style. Flag/setup: `c3a gen11 vs c2d gen29, xarena --shadow seed 23, 200 games`. Baseline: c2d gen29. Metric: bird-choice cosine and action/upgrade-rate L1 vs noise floor (their net across the two runs). Result: **0.952**. Threshold: cosine well below 0.963 noise floor. Decision: **measured**. Note: same rut: c2d-c3a cosine 0.952 (noise 0.963, them-us 0.68-0.71), rate L1 0.57 (noise 0.16, them-us 1.84-2.01); scores 73.4 vs 73.7; both food-heavy (r2 food 34-35% vs 15%), grass food->egg upgrade 73-77% vs 34-36%, keep 2.8-3.1 setup birds vs 1.9. Common factor: greedy3 playout in rounds 3-4 blended at mix=0.5

Sanity (`c2-xplayout`): c2d gen 29 with xp vs without, 2p arena: −0.41 ± 1.06 points (200 games); vs their net −13.3 ± 2.8 with xp (100 games; −14.7 without on the same seeds).

## Verdict

Same rut. c3a reached the best margin of any MCTS run (gen 6 −16.5, rejected by the gate; accepted gens about −17.4), not a different strategy: style cosine to c2d 0.952 (noise 0.963), both food-heavy, both upgrading grass food→egg 73–77% of the time vs their 34–36%.

## Next

Paused 2026-12-04 16:19 (user: "Yes, pause c3a"). The cause was tested next (`2026-12-04-wingspan-rut-origin`), and c3b–c3e were branched from c3a's config (`2026-12-04-wingspan-c3-exploration-runs`). c3a gen 13 was the subject of the deep-search probe and the plans test. Replay deleted 2026-12-05.

## Sources

- `wingspan/data.nosync/runs/c3a/` (certain); `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`) (`c3a-xp-playout`, `c3a-same-rut`); `data.nosync/experiments/{c2-xplayout,c3a-rut}/`.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-04 16:19 local); memory `xbridge-external-ai.md`.


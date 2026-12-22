---
id: 2026-12-17-mtg-critic-fix-ab
title: Play critic fixes A/B (flags, detach, reinforce, dense critic), 60 iterations each
area: mtg
kind: test
status: done
started: 2026-12-17 10:29
ended: 2026-12-17 14:23
machine: both
asked_by: user
recorded: reconstructed (run folders, two committed reports, session transcript)
related: [2026-12-16-mtg-fdn-play-night1, 2026-12-17-mtg-critic-window-test, 2026-12-17-mtg-critic-study, 2026-12-17-mtg-play-ab3-dense-gae08, 2026-12-17-mtg-play-ladder]
---

## Question
Which critic change makes FDN play PPO stronger: the window/holdout flags alone, stopping value gradients at the trunk (`--value-detach`), no critic in the advantages (`--adv-fallback 1`, reinforce), or a small critic on dense features only (`--critic-dense 64 --value-detach`)? The PC runs were the user's own experiments; the user asked the Mac to "try some different ones here, try to wrap up in 4 hours" (12:21).

## Setup
- Code: 53e62fa (window/holdout/fallback), a8e70bf (`--value-detach`), 72a8203 (`--critic-dense W`, Mac).
- Arms (60 iterations × 1,000 games, FDN human decks; configs in `results/*-config.json`):

| run | machine | seed | change |
|---|---|---|---|
| `fdn-play-critic-t1` | PC | 1 | `--value-window 20 --value-holdout 0.1 --adv-fallback 0` ("the flags") |
| `fdn-ab2-base` | PC | 2 | the flags |
| `fdn-ab2-reinforce` | PC | 2 | flags + `--adv-fallback 1` |
| `fdn-ab2-detach` | PC | 2 | flags + `--value-detach` |
| `mac-play-dense` | Mac | 2 | flags + `--value-detach --critic-dense 64`; extended to 120 iterations at 13:31 |
| `tmp-dense-smoke` | Mac | 2 | 2-iteration smoke of the dense critic |

- Evals: 1,000-deal (2,000-game) arenas after training: vs heuristic, and a round robin of the iteration-60 nets (PC binaries, seed 8). Mac arenas in `results/play-h2h/`.

## Decision rule
none set beyond "best arm becomes the play default".

## Results
vs heuristic at iteration 60 (±1.7–1.9): night1 0.557, critic-t1 0.536, base 0.529, reinforce **0.405**, detach **0.624**, dense **0.664**.

Round robin (row vs column, iteration 60): dense vs detach .544, vs night1 .616, vs critic-t1 .618, vs base .639, vs reinforce .736; detach vs base .619; base vs critic-t1 .471.

Held-out critic EV (41–60): critic-t1 −0.01, base +0.05 (fit 0.56), detach +0.28 (fit 0.28), dense ~+0.38 (fit ≈ hold, fallback never used).

Mac arenas (`results/play-h2h/`, 2,000 games each, ±1.7): dense i60 vs heuristic 0.661, vs critic-t1 i60 0.613, vs night1 i135 0.631; dense i120 vs heuristic 0.685, vs dense i60 0.542.

## Verdict
Taking the critic off the shared trunk is the fix: detach gives most of the gain, the dense critic adds ~9 points head to head, the flags alone give nothing, and reinforce (no critic) is clearly worst. Seed noise is small (base vs critic-t1 0.471). Gains slow after iteration 60 (60 → 120: +4 head to head).

## Next
`--value-detach --critic-dense 64` became the play default; replicated at seed 3 with λ 0.8 in `2026-12-17-mtg-play-ab3-dense-gae08`. Drop `--adv-fallback`. All nets ranked later in `2026-12-17-mtg-play-ladder`.

## Sources
- `reports/PC experiments 2026-12-17.md`, `reports/Mac experiments 2026-12-17.md` (tables above).
- Run folders `mtg/data.nosync/runs/{fdn-play-critic-t1,fdn-ab2-*,mac-play-dense,tmp-dense-smoke}`; `mtg/data.nosync/play-h2h/`.
- Transcript `4a81ad7f-…jsonl`: user 12:21 local.
- Confidence: high (reports + logs). Why the PC arms were chosen is from the PC session, which is not on this Mac.

---
id: 2026-12-03-wingspan-c2-ladder-runs
title: c2a–c2d: 2-player core ladder runs measured against bmboucher's net (the −19 plateau)
area: wingspan
kind: run
status: stopped
started: 2026-12-03 11:55
ended: 2026-12-04 08:51
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-03-wingspan-xarena-bmboucher-calibration, 2026-12-03-wingspan-c2-offline-size-valueq, 2026-12-03-wingspan-c2-window, 2026-12-04-wingspan-c2d-tuck-diagnosis]
---

<!-- wingspan-backfill -->

## Question

Train a 2-player core net by self-play only and track it against their net: "okay. train a net on 2-player core games." (2026-12-03 11:54 local). Each branch tested one idea: c2b more sims (400); c2c a bigger net + `value_q` + more games ("stop c2b and just try a bigger net now, along with other improvements you can think of", 14:33); c2d 12,000 games/gen + all-history window ("send the stop signal after 13 and try both of those then", 17:01), then 8,000 training steps from gen 21 ("Yes, raise steps", 22:54).

## Setup

- Code: `tools/ladder.py`, `tools/watchdog.sh`, `tools/branch_run.sh` (branches hardlink nets/replay, `BRANCH.json`), `tools/xarena_watch.py` (per-gen xarena, 50 pairs = 100 games); committed `0858d41`.
- c2a (`runs/c2a/config.json`): 2p core, w128b3, sims 200, mix 0.5, 3,000 games/gen, 3,000 steps, window 20k games, SPRT 0.5 vs 0.55 (from gen 6; gens 1–5 used the 4p thresholds 0.25/0.29 by mistake, explog `c2a-sprt-2p`), `net_opts greedy3=0,blas=1,fastdet=1`.
- c2b = c2a@gen5 + sims 400. c2c = c2b@gen8 + w256b6, value_q 0.5, fresh_steps 20000, steps 4000, sims 200, 6,000 games, window 40k, 12 threads. c2d = c2c@gen14 + 12,000 games, window all; steps 8,000 from gen 21.
- Uncommitted commands recovered from the session transcript: `code/transcript_c2_branch_cmds.sh` (the ladder init / branch / watchdog commands that created c2a–c2d).

## Decision rule

Per gen: SPRT gate vs best; anchor vs `mcts:200:rollout`; xarena margin vs their net. No pre-set stop rule; the c2d steps test was judged on its xarena mean against gens 15–19 (−18.5).

## Results

### c2a (gens 1–5)

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 1 | 2026-12-03 12:04 | yes | 0.84 | 4.88 | -38.4 ± 4.6 | 92.7 / 54.3 |
| 2 | 2026-12-03 12:21 | yes | 0.82 | 4.82 | -30.1 ± 4.5 | 91.4 / 61.4 |
| 3 | 2026-12-03 12:35 | yes | 0.75 | 7.12 | -26.7 ± 4.0 | 89.0 / 62.3 |
| 4 | 2026-12-03 12:51 | yes | 0.85 | 8.48 | -26.1 ± 4.2 | 90.8 / 64.6 |
| 5 | 2026-12-03 13:10 | yes | 0.9 | 8.02 | -26.1 ± 4.4 | 90.5 / 64.4 |

### c2b (branched at c2a gen 5, sims 400)

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 6 | 2026-12-03 13:47 | yes | 0.88 | 8.48 | -21.9 ± 3.7 | 90.9 / 69.0 |
| 7 | 2026-12-03 14:09 | yes | 0.84 | 7.78 | -19.3 ± 3.4 | 89.5 / 70.2 |
| 8 | 2026-12-03 14:33 | yes | 0.89 | 8.36 |  |  |

### c2c (branched at c2b gen 8)

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 9 | 2026-12-03 15:36 | yes | 0.93 | 12.38 | -20.4 ± 3.7 | 90.7 / 70.3 |
| 10 | 2026-12-03 15:54 | no | 0.92 | 12.66 | -22.9 ± 4.4 | 91.1 / 68.2 |
| 11 | 2026-12-03 16:12 | yes | 0.92 | 13.32 | -21.2 ± 4.0 | 91.8 / 70.5 |
| 12 | 2026-12-03 16:31 | no | 0.96 | 13.22 | -19.0 ± 3.7 | 90.0 / 71.0 |
| 13 | 2026-12-03 16:48 | no | 0.92 | 13.92 | -17.8 ± 3.7 | 89.8 / 72.0 |
| 14 | 2026-12-03 17:04 | yes | 1 | 14.3 | -20.9 ± 4.0 | 92.4 / 71.5 |

### c2d (branched at c2c gen 14; 8,000 steps from gen 21)

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 15 | 2026-12-03 18:27 | yes | 0.98 | 12.08 | -18.6 ± 4.1 | 90.5 / 72.0 |
| 16 | 2026-12-03 19:24 | yes | 1 | 15.34 | -17.1 ± 4.1 | 89.5 / 72.4 |
| 17 | 2026-12-03 20:19 | no | 0.9 | 13.14 | -18.3 ± 3.8 | 90.4 / 72.1 |
| 18 | 2026-12-03 21:16 | yes | 1 | 15.36 | -18.7 ± 3.6 | 91.4 / 72.7 |
| 19 | 2026-12-03 22:09 | no | 0.96 | 15.38 | -20.0 ± 3.8 | 90.8 / 70.8 |
| 20 | 2026-12-03 23:07 | no | 0.98 | 14.64 | -21.0 ± 4.0 | 91.2 / 70.2 |
| 21 | 2026-12-04 00:02 | no | 1 | 15.72 | -19.8 ± 3.7 | 91.6 / 71.8 |
| 22 | 2026-12-04 01:03 | yes | 0.96 | 16.24 | -19.7 ± 3.9 | 91.5 / 71.8 |
| 23 | 2026-12-04 02:03 | no | 0.96 | 15.52 | -17.9 ± 3.8 | 90.8 / 72.9 |
| 24 | 2026-12-04 03:07 | no | 0.96 | 15.36 | -20.4 ± 3.8 | 91.8 / 71.4 |
| 25 | 2026-12-04 04:09 | yes | 0.98 | 15.7 | -18.5 ± 3.5 | 91.6 / 73.0 |
| 26 | 2026-12-04 05:12 | yes | 0.96 | 15.08 | -17.8 ± 3.7 | 90.5 / 72.7 |
| 27 | 2026-12-04 06:08 | no | 0.98 | 16.16 | -19.9 ± 3.8 | 91.1 / 71.2 |
| 28 | 2026-12-04 07:09 | no | 0.98 | 18.3 | -19.6 ± 3.9 | 92.5 / 72.9 |
| 29 | 2026-12-04 08:11 | yes | 0.96 | 15.94 | -17.4 ± 3.5 | 90.7 / 73.3 |

Logged decisions:

- **`c2a-sprt-2p`** (logged 2026-12-03 13:03:50): hypothesis: c2a gate used 4-player SPRT thresholds (0.25 vs 0.29) at 2 players, so it accepted any candidate not far worse than best. Flag/setup: `sprt_p0`. Baseline: —. Metric: —. Result: **None**. Threshold: none. Decision: **set 0.5 vs 0.55 from gen 6 (gen 5 already gating under old)**. Note: gens 1-4 all still improved vs rollout anchor (centred +2.4,+2.4,+3.6,+4.2) and vs bmboucher net
- **`c2b-sims400`** (logged 2026-12-03 13:11:30): hypothesis: Self-play at 400 simulations (vs 200) gives better policy/value targets and a stronger 2p core net per hour. Flag/setup: `sims=400 (branched from c2a gen5, tools/branch_run.sh)`. Baseline: —. Metric: —. Result: **None**. Threshold: none. Decision: **running**. Note: c2a paused at gen5 (NO-WATCHDOG). Compare c2b vs c2a: anchor centred score vs rollout, and xarena margin vs bmboucher net (note c2b's xarena uses its own 400-sim spec)
- **`c2d-games12k`** (logged 2026-12-03 17:43:59): hypothesis: Doubling self-play games per generation (6000 to 12000) breaks c2c's plateau. Flag/setup: `c2d = branch of c2c at gen14: games=12000 window_games=all`. Baseline: c2c gens 10-14 (2 of 5 accepted). Metric: gate acceptance, anchor centred, xarena margin. Result: **None**. Threshold: none. Decision: **running**. Note: c2c stopped after gen14 (accepted 0.595 vs gen11; xarena -20.9)
- **`c2d-steps8k`** (logged 2026-12-03 22:54:18): hypothesis: Warm-start training is step-limited at 12k games/gen: 8000 steps beat 4000. Flag/setup: `c2d steps 4000 -> 8000 from gen21 (gen20 already running with 4000)`. Baseline: c2d gens 15-20 at 4000 steps (3/5 accepted, xarena mean -18.5). Metric: gate acceptance, anchor centred, xarena margin. Result: **None**. Threshold: none. Decision: **running**. Note: window test: from-scratch best checkpoints at ~26k steps
- **`c2d-steps8k-result`** (logged 2026-12-04 08:51:51): hypothesis: 8000 steps/gen breaks the c2d plateau. Flag/setup: `c2d gens 21-29 at steps=8000`. Baseline: c2d gens 15-19 (xarena mean -18.5). Metric: xarena margin vs bmboucher net. Result: **-19.0** ± 1.3. Threshold: none. Decision: **reject: no gain; c2d stopped at gen 29 (gen 30 self-play interrupted)**. Note: 4/9 accepted; anchor 7.5-9.2; xarena flat. Diagnosis: tucked-card gap -8.6 pts/game, see data/experiments/c2-tuck-diag

(xarena rows for c2b gen 6–7 were played at c2b's 400 sims.)

## Verdict

Fast early progress (−38 → −19 by c2b gen 7), then a plateau at −17…−21 for 22 generations, with every 95% CI (±3.5–4.5) overlapping. Win share vs rollout hit 0.9–1.0 and stopped saying anything. Neither more sims, a bigger net with value_q, twice the games, the whole history nor twice the steps moved xarena. c2d's steps change was rejected (−19.0 ± 1.3 vs −18.5).

## Next

c2d was stopped at gen 29 (user: "also can we stop c2d", 2026-12-04 08:51) and diagnosed (`2026-12-04-wingspan-c2d-tuck-diagnosis`). c2c gen 14 seeded the 4p core run (`2026-12-03-wingspan-v2-core-c2c-run`). Replay and work folders deleted 2026-12-05, so none of these runs can resume their training window. The retrospective's lesson: stop generating games once the yardstick is flat, and localise first.

## Sources

- `wingspan/data.nosync/runs/c2{a,b,c,d}/{config.json,BRANCH.json,ledger.jsonl,xarena/}` (certain), `runs/registry.json`.
- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`); `wingspan/RUNS.md`, `wingspan/RETROSPECTIVE.md` §1; session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-03 11:54–22:54, 2026-12-04 08:51 local); memory `xbridge-external-ai.md`.


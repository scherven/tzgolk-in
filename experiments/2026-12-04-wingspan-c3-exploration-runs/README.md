---
id: 2026-12-04-wingspan-c3-exploration-runs
title: c3b–c3e: four exploration runs to escape the rut (whole-game sampling, explore bundle, uniform bootstrap, learned plans)
area: wingspan
kind: run
status: stopped
started: 2026-12-04 16:11
ended: 2026-12-05 10:28
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-04-wingspan-rut-origin, 2026-12-04-wingspan-deep-search-probe, 2026-12-04-wingspan-handwritten-plans, 2026-12-05-wingspan-handover-r1-ablation]
---

<!-- wingspan-backfill -->

## Question

If the rut is seeded by the bootstrap and self-reinforcing, can more exploration in self-play get out of it? The user: "keep a close eye on c3b and identify anything else that could be helpful (more data from shadowing is possible?) or more exploratory ideas." (2026-12-04 16:40 local); "once that's done start 4-6 and 7 in separate paths" (17:13); on plans: "can we try rather than local optima, having it generate a long-term strategy? Maybe one for each round and one for the game?" (17:40) and "make sure that plans induce second-order effects" (17:52).

## Setup

All from scratch on c3a's config (`runs/c3*/config.json`), 12 threads each, up to four at once, each with an `xarena_watch.py --shadow` watcher (style per gen in `xarena/genNNNN.style.json`):
- **c3b**: `temp_moves=1000` (sample moves by visits all game, not only the first 40 of ~200 decisions).
- **c3c**: c3b + `explore_eps=0.1` (actions/upgrades/brown offers), `forced=2` (KataGo forced playouts + target pruning), 800 sims (watcher at 200).
- **c3d**: c3b + `bootstrap_agent=uniform` (`mcts:200:uniform` self-plays and gates until a net is accepted).
- **c3e**: c3b + learned plans: `planner=1`, `plan_eps 0.5`; each seat commits per round to the plan (`src/plan.rs` 0–5) its net values most; plan one-hot in the dense tail; search tilts the prior, with card affinity.
- Code: `src/plan.rs`, engine options and binaries in `target-plan/`; committed later in `f6ebb53`/`0858d41`. Defaults checked byte-identical to the old binary on fixed-seed self-play.

## Decision rule

none pre-set beyond tracking xarena margin and style distance per gen. The implicit test was escaping the −19 band.

## Results

### c3b

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 1 | 2026-12-04 16:19 | yes | 0.88 | 8.1 | -27.1 ± 3.8 | 91.5 / 64.4 |
| 2 | 2026-12-04 16:47 | yes | 0.9 | 10.84 | -23.5 ± 4.1 | 91.5 / 68.1 |
| 3 | 2026-12-04 17:21 | yes | 0.91 | 10.86 | -23.3 ± 3.9 | 92.0 / 68.7 |
| 4 | 2026-12-04 18:47 | yes | 1 | 12.06 | -21.9 ± 3.8 | 90.8 / 68.9 |
| 5 | 2026-12-04 20:51 | no | 0.9 | 14.76 | -19.8 ± 3.5 | 90.6 / 70.8 |
| 6 | 2026-12-05 03:38 | no | 0.94 | 12.32 | -20.3 ± 3.2 | 90.1 / 69.8 |
| 7 | 2026-12-05 05:48 | yes | 1 | 15.56 | -20.5 ± 4.4 | 91.2 / 70.7 |
| 8 | 2026-12-05 07:53 | no | 0.92 | 11.74 | -19.3 ± 3.2 | 90.4 / 71.0 |
| 9 | 2026-12-05 10:00 | yes | 1 | 15 | -19.3 ± 3.7 | 91.1 / 71.8 |

### c3c

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 1 | 2026-12-04 18:37 | yes | 0.75 | 5.43 | -23.0 ± 3.4 | 89.9 / 66.9 |
| 2 | 2026-12-05 07:07 | yes | 0.89 | 8.42 | -22.5 ± 3.2 | 91.5 / 69.0 |

### c3d

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 1 | 2026-12-04 17:35 | yes | 0.69 | 1 | -42.8 ± 4.6 | 90.9 / 48.1 |
| 2 | 2026-12-04 18:56 | yes | 0.88 | 6.8 | -33.2 ± 4.4 | 91.0 / 57.8 |
| 3 | 2026-12-04 20:43 | yes | 0.88 | 7.42 | -25.6 ± 4.4 | 90.5 / 64.8 |
| 4 | 2026-12-05 03:16 | yes | 0.87 | 8.98 | -22.9 ± 3.5 | 91.7 / 68.8 |
| 5 | 2026-12-05 05:23 | yes | 0.98 | 11.22 | -23.8 ± 4.0 | 91.7 / 67.9 |
| 6 | 2026-12-05 07:26 | yes | 0.98 | 12.64 | -19.9 ± 3.8 | 90.1 / 70.2 |
| 7 | 2026-12-05 09:34 | yes | 0.94 | 11.56 | -22.1 ± 3.6 | 92.7 / 70.6 |

### c3e

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 1 | 2026-12-04 19:45 | yes | 0.73 | 3.66 | -32.4 ± 4.4 | 92.1 / 59.6 |
| 2 | 2026-12-05 03:07 | yes | 0.87 | 7.06 | -26.0 ± 4.6 | 91.6 / 65.7 |
| 3 | 2026-12-05 05:35 | no | 0.88 | 6.24 | -25.5 ± 4.1 | 90.8 / 65.3 |
| 4 | 2026-12-05 08:09 | yes | 0.93 | 7.14 | -25.2 ± 3.5 | 91.3 / 66.1 |

- **`c3b-temp-all-game`** (logged 2026-12-04 16:11:00): hypothesis: Sampling moves by visits for the whole game (not just the first 40 of ~200 decisions) lets self-play try eggs/upgrades/brown powers and leave the bootstrap-seeded rut. Flag/setup: `temp_moves=1000 (bootstrap and self-play); c3b otherwise identical to c3a (same config and pinned binaries)`. Baseline: c3a (temp_moves=40): xarena about -17, r2 food 34%, grass food->egg 73%, wetland 69%, brown 15/game. Metric: xarena margin per gen; style vs their net (rut.py on a seed-23 shadow run). Result: **None**. Threshold: none. Decision: **running**. Note: gumbel ruled out: T2 gumbel16 0.18 win share at 200 sims; Dirichlet 0.5/0.25 already on full searches. Running alongside c3a (both 12 threads)
- **`c3c-explore-bundle`** (logged 2026-12-04 17:31:14): hypothesis: More exploration inside self-play (forced random choices, forced playouts, deeper full searches) leaves the bootstrap rut. Flag/setup: `c3b + explore_eps=0.1 (actions/upgrades/brown offers), net_opts forced=2 (KataGo forced playouts + target pruning), sims 800`. Baseline: c3b. Metric: xarena margin and style profile per gen (watcher at 200 sims, --shadow). Result: **None**. Threshold: none. Decision: **running**. Note: defaults byte-identical (fixed-seed selfplay old vs new bin), cargo test ok; forced=2 targets top share 0.556 vs 0.580
- **`c3d-uniform-bootstrap`** (logged 2026-12-04 17:31:14): hypothesis: The rut is seeded by the rollout-search bootstrap; a blank-slate bootstrap avoids it. Flag/setup: `c3b + bootstrap_agent=uniform (mcts:200:uniform self-plays and is the gate until a net is accepted; anchor stays rollout)`. Baseline: c3b. Metric: xarena margin and style profile per gen (--shadow). Result: **None**. Threshold: none. Decision: **running**.
- **`c3e-learned-plans`** (logged 2026-12-04 19:25:30): hypothesis: A plan-conditioned net (plan as input, chosen each round by its own value) learns when each strategy pays and plays coherent strategies. Flag/setup: `c3b + net_opts planner=1 + plan_eps 0.5: each seat commits per round to the plan (src/plan.rs 0-5) its net values most (random with p 0.5 in self-play); plan one-hot in the dense tail (schema unchanged); search tilts the plan-free prior (anchored, no compounding) incl. card affinity`. Baseline: c3b. Metric: xarena margin and style per gen; plan choice frequencies. Result: **None**. Threshold: none. Decision: **running**. Note: planner off: selfplay byte-identical to c3b's binary (fixed seed); cargo test ok; affinity test: engine plan keeps 1-cost forest bird over high-point non-forest bird. Hand-written plans alone did not help (plans-handwritten)

Timeline: all paused 2026-12-04 21:23 ("pause all runs for now"), resumed 2026-12-05 01:52 ("start them again"), stopped 10:28 ("stop them"). Last state (memory): c3b best gen 9 −19.3; c3c best gen 2 −22.5 (style distance 1.84, the closest to theirs); c3d best gen 7 −22.1; c3e best gen 4 −25.2 (plans chosen: brown 34%, engine 27%).

## Verdict

None got out of the rut; all converged near −20, short of c3a's −17. The uniform bootstrap started much lower (−42.8) and climbed to the same band, so the basin was not only the rollout bootstrap's. The retrospective's reading: the c3 runs treated a signal problem as an exploration problem. When shown better play, the value head did not prefer it.

## Next

User: "okay. let's think of some more ideas." (2026-12-05 10:31) → localisation (`2026-12-05-wingspan-handover-r1-ablation`), value checks, and the margin target (`2026-12-05-wingspan-c4a-margin-target-run`). The retrospective notes c3c/c3d/c3e "may matter once the target is right" but were not retried under the margin target or PPO. Replay deleted 2026-12-05.

## Sources

- `wingspan/data.nosync/runs/c3{b,c,d,e}/` (certain); `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`).
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-04 16:40–17:52, 21:23; 2026-12-05 01:52, 10:28 local); memory `xbridge-external-ai.md`; `wingspan/RETROSPECTIVE.md`.


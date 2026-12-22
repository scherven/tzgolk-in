---
id: 2026-12-05-wingspan-c4a-margin-target-run
title: c3m/c4a: value target = final margin (sigmoid(margin/25)) instead of 0.7·win + 0.3·softmax(score/8)
area: wingspan
kind: run
status: stopped
started: 2026-12-05 12:57
ended: 2026-12-05 17:49
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-value-check-c3b9, 2026-12-05-wingspan-target-ab-offline, 2026-12-05-wingspan-c4a-diagnostics, 2026-12-05-wingspan-value-fit-c4a, 2026-12-05-wingspan-ppo1-baseline]
---

<!-- wingspan-backfill -->

## Question

Is the plateau caused by the value target? Under `0.7·win + 0.3·softmax(score/8)` a few points in a lopsided game barely move the target, so a coherent opening that pays three rounds later cannot be learned. The user: "is the idea of a selfplay net cooked. okay i'm down to try 1 and 2. also, running up the score is winning, no?" (2026-12-05 11:15 local).

## Setup

- c3m: c3a@gen13 branched with `beta=1.0 temp=25 value_q=0` (target sigmoid(margin/25)); stopped after ~5 minutes when the user asked to start over clean.
- c4a: from scratch, c3a config + `beta=1.0 temp=25`, `value_q=0`; gen 0 is rollout MCTS scoring game ends by margin, so nothing inherits the old target; binaries from `target-plan/` (`runs/c4a/config.json`). Watcher: xarena per gen with the run's beta/temp.

## Decision rule

Compare with c3a (same settings otherwise; c3a −17.6 at gen 13). No numeric threshold set.

## Results

| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |
|---|---|---|---|---|---|---|
| 1 | 2026-12-05 13:04 | yes | 0.88 | 8.02 | -25.0 ± 3.4 | 90.5 / 65.5 |
| 2 | 2026-12-05 13:33 | yes | 0.8 | 10.82 | -19.8 ± 3.2 | 89.9 / 70.1 |
| 3 | 2026-12-05 14:04 | yes | 0.9 | 14.36 | -19.4 ± 3.3 | 90.1 / 70.7 |
| 4 | 2026-12-05 15:35 | yes | 0.92 | 15.3 | -18.4 ± 3.2 | 90.4 / 72.0 |
| 5 | 2026-12-05 16:13 | no | 0.98 | 14.5 | -18.4 ± 3.5 | 90.5 / 72.1 |
| 6 | 2026-12-05 16:48 | no | 0.88 | 12.32 | -18.0 ± 2.9 | 90.1 / 72.1 |
| 7 | 2026-12-05 17:29 | yes | 0.94 | 16.26 | -19.9 ± 3.3 | 91.4 / 71.5 |

c3m produced no generation of its own (its ledger is c3a's, inherited).

## Verdict

The margin target alone did not beat c3a: c4a reached −18.4 by gen 4 (faster than c3a's −19.1 at gen 4) and then went flat (gen 5–7 −18.0 to −19.9). The user: "looking at the games, I think this is unlikely to pan out, although we can keep it going until gen12. what do you mean by exploration?" (16:58), then "kill c4a" (17:49). Offline, though, the margin target was better on the same games (`2026-12-05-wingspan-target-ab-offline`). So the target was a real but not sufficient fix.

## Next

Diagnostics on c4a (`2026-12-05-wingspan-c4a-diagnostics`, `2026-12-05-wingspan-value-fit-c4a`), then PPO ("i'm also not against trying ppo", 16:59) → `2026-12-05-wingspan-ppo1-baseline`. The margin reward carried over to PPO. c4a's replay g0007 provides PPO's schema (`schema_from`). Retrospective open item: try a linear margin and re-add value_q in margin space; never done.

## Sources

- `wingspan/data.nosync/runs/{c3m,c4a}/` (certain); `wingspan/RUNS.md`; `TRAINING_LESSONS.md` "Value target".
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-05 11:15–17:49 local); memory `training-campaign.md` (2026-12-05 entries).


---
id: 2026-12-06-wingspan-birdvalue-refs
title: Reference bird-value rankings from strong 2-player agents: ppo1 (200k games) and bmboucher's net (100k games)
area: wingspan
kind: analysis
status: done
started: 2026-12-06 ~22:00
ended: 2026-12-07 ~18:30 (bmb-2p complete)
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-06-wingspan-birdvalue-pilot, 2026-12-06-wingspan-ppo4-run, 2026-12-03-wingspan-xarena-bmboucher-calibration]
---

<!-- wingspan-backfill -->

## Question

Do strong independent agents agree on dealt-bird values, so a ranking reflects the game and not one agent's habits? The user: "compare the rankings to the net agents as well. and can we have bmboucher rank?" (2026-12-06 23:25 local).

## Setup

- ppo1-2p: `bird_value.py collect` with ppo1 i3230, 200,647 2p core games (`data.nosync/experiments/birdvalue-ppo1/`).
- bmb-2p: bmboucher's net, greedy, 2p self-play in their own engine via `tools/xbridge/native_birdlog.py` (committed `07227a9`; their net is 2-player only, its encoder rejects 4p), 100,000 games, 6 processes (`data.nosync/experiments/birdvalue-bmb/run.sh`, copied to `code/`). Their code is third-party (MIT) and is cited, not copied.
- `bird_value.py compare` across rankings (Spearman, top-20 overlap).
- Uncommitted commands recovered from the session transcript: `code/transcript_ppo4_birdvalue_cmds.sh` (bird_value.py collect/rank commands and the native_birdlog launch).

## Decision rule

none set.

## Results

- **`birdvalue-refs`** (logged 2026-12-07 00:15:39): hypothesis: Strong independent agents agree on dealt-bird values; earlier rankings serve as references for ppo4's. Flag/setup: ``. Baseline: —. Metric: Spearman / top-20 overlap of dealt values. Result: **0.54**, n 200647. Threshold: none. Decision: **info**. Note: ppo1-2p: 200k 2p core games of ppo1 i3230 (+-0.27 per bird); top: Franklin's Gull +14.9, Killdeer +14.0, Common/Chihuahuan Raven ~+10. bmb-2p: bmboucher's net, greedy, 2p self-play in their engine (tools/xbridge/native_birdlog.py; their net is 2-player only, its encoder rejects 4p), 100k games running (12k so far, +-1.1). ppo1 vs bmb at 12k: Spearman 0.54, top-20 overlap 17/20: the two strongest 2p agents agree on the top. Old c2c composite ranking (search preferences) agrees with neither (0.23 / 0.08). ppo4 watcher: bird_value.py watch ranks each 100-iteration window (data/birdrank/value/ppo4-timeline.md); i100-200 vs ppo1-2p 0.63.

Final pairwise agreement (`data.nosync/experiments/final-4p/compare.txt`, Spearman with top-20 overlap):

| | ppo4-final | ppo1-2p | bmb-2p | pilot-c2c-g25 | old composite v2-core-c2c/gen0025 |
|---|---|---|---|---|---|
| ppo4-final | — | 0.68 (16) | 0.63 (15) | 0.48 (9) | 0.36 (7) |
| ppo1-2p | 0.68 (16) | — | 0.62 (17) | 0.46 (7) | 0.23 (6) |
| bmb-2p | 0.63 (15) | 0.62 (17) | — | 0.41 (5) | 0.15 (4) |

bmb-2p complete: 100k games, median CI ±0.40; seat order vs first player −1.26.

## Verdict

The two strongest 2p agents agree on the top (top-20 overlap 17/20, Spearman 0.62 when complete), with ppo1's ranking topped by Franklin's Gull +14.9 and Killdeer +14.0. The old search-preference composite agrees with neither (0.23 / 0.15), confirming it is not a value.

## Next

Used as references in ppo4's timeline and the final comparison (`2026-12-07-wingspan-final-4p-stats`).

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `birdvalue-refs`; `wingspan/data.nosync/birdrank/value/{ppo1-2p,bmb-2p}.{json,md}`, `birdvalue-bmb/rank.log`, `final-4p/compare.txt`. Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-06 23:25 local); memory `training-campaign.md` (2026-12-07 00:10).


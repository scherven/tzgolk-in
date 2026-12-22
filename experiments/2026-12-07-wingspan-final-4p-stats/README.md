---
id: 2026-12-07-wingspan-final-4p-stats
title: Final 4-player core bird ranking (400k games) plus paired probes and game statistics from the frozen ppo4 net
area: wingspan
kind: analysis
status: done
started: 2026-12-07 18:29
ended: 2026-12-08 ~14:00 (ranking 08:51)
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-06-wingspan-ppo4-run, 2026-12-06-wingspan-birdvalue-refs, 2026-12-06-wingspan-birdvalue-pilot]
---

<!-- wingspan-backfill -->

## Question

The final answer to the user's goal (a 4-player core bird ranking), and beyond birds: "once it finishes what other cool data can we get? e.g. relative value of actions? when to upgrade actions? etc" and "build out anything we will need to get all the interesting observations (still keep the files as small as possible though)." (2026-12-07 18:08, 18:10 local).

## Setup

- `tools/final_stats.py` (committed `07227a9`; log `data.nosync/experiments/final-4p/log.txt`, resumable state `state.json`): waits for ppo4 i2420, stops it, freezes the net, collects 400k 4p core games with the extended bird log, ranks (`ppo4-final`), runs `tools/game_stats.py` and the paired common-random-number probes (`src/bin/probe.rs` + `tools/probe_stats.py`): action, habitat, draw, dice, bonus conversions, brown powers, resource gifts (~180k probe games).
- Test of the tooling on 6k games first (logged in `final-4p-stats`).

## Decision rule

none set.

## Results

- **`final-4p-stats`** (logged 2026-12-07 18:29:49): hypothesis: —. Flag/setup: ``. Baseline: —. Metric: —. Result: **None**. Threshold: none. Decision: **after ppo4's anneal (i2420): 400k-game bird log + paired probes, run by tools/final_stats.py**. Note: new: extended bird log (bonus dealt/kept, round goals, actions per turn, score-head margin per round, point breakdown, play habitat); tools/game_stats.py (bonus values, seat order, bird pairs, bird x goal and bird x bonus interactions, action mix, point sources and clusters, rows, setup, how settled); src/bin/probe.rs + tools/probe_stats.py (paired common-random-number probes: action, habitat, draw, dice, bonus conversions, brown powers, resource gifts). Test on 6k games: seat order +0.7/+1.0/-0.4/-1.3; net's predicted leader at round 2 start wins 62%.
- **`final-4p-results`** (logged 2026-12-08 09:36:16): hypothesis: —. Flag/setup: ``. Baseline: —. Metric: —. Result: **None**. Threshold: none. Decision: **—**. Note: ppo4 i2420 (after lr anneal; eval vs c2c-g25 +34.2 in window 2300-2400, up from ~+29.5 before the anneal). 400k 4p core games + 180k probes, finished 2026-12-08 08:51. Top birds (dealt value): Franklin's Gull +15.03, Killdeer +13.16, Belted Kingfisher +10.88, Common Raven +6.92, Chihuahuan Raven +6.87; median CI 0.11. Spearman vs ppo1-2p 0.68, bmb-2p 0.63. Seat order +1.19/+0.70/-0.43/-1.46. Best bonus Omnivore Expert +1.94. Gift values r1 2.6-3.4 -> r4 0.6-0.9. Gull+Killdeer pair -11.0 (same engine). Results page: https://claude.ai/artifact/QAmCe2et6ikV3y2826fMk6. Bird logs 214 MB gz (0.55 KB/game, not the ~30 MB estimated).

Result files (copied): `results/ppo4-final.md` (bird values), `results/stats-ppo4-final.md` (game statistics), `results/probes-ppo4-final.md` (probes), `results/compare.txt`. Results page: https://claude.ai/artifact/QAmCe2et6ikV3y2826fMk6. Big data stays in `wingspan/data.nosync/experiments/final-4p/` (bird logs 214 MB gz, probes) and `data.nosync/birdrank/{value,stats,probes}/`.

## Verdict

Done. Top dealt-bird values in 4p core: Franklin's Gull +15.0, Killdeer +13.2, Belted Kingfisher +10.9, Common Raven +6.9, Chihuahuan Raven +6.9, with a median CI of ±0.11. The ranking agrees with the strong 2p references (Spearman 0.68 / 0.63). Other findings: first seat +1.19 … fourth −1.46; best bonus card Omnivore Expert +1.94; resource gifts are worth 2.6–3.4 in round 1 and 0.6–0.9 in round 4; the Gull + Killdeer pair is −11.0 (the same engine twice). All values are relative to ppo4's play style, the agent's keep-rate vs value agreement being 0.76.

## Next

End of the Wingspan campaign; the code was committed 2026-12-09 (`07227a9`). Work moved to Brass. Open: no outside 4p yardstick for ppo4's strength.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `final-4p-stats`, `final-4p-results`; `wingspan/data.nosync/experiments/final-4p/{log.txt,state.json,compare.txt}`, `data.nosync/birdrank/{value,stats,probes}/ppo4-final.*`. Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-07 18:08–18:10 local); memory `training-campaign.md` (2026-12-07 18:30).


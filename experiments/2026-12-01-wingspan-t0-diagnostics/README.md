---
id: 2026-12-01-wingspan-t0-diagnostics
title: Tier 0 diagnostics: CARD_CAP truncation and opponent-node prior mass (F6)
area: wingspan
kind: probe
status: done
started: 2026-12-01 10:00
ended: 2026-12-01 10:25
machine: mac
asked_by: agent
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-search-options]
---

<!-- wingspan-backfill -->

## Question

Two plan claims, checked before building on them: (1) does the encoder's CARD_CAP=384 truncate card sections in 4-player all-set games? (2) under per-simulation determinization, does the prior mass at opponent nodes exceed 1 (plan item F6)?

## Setup

- (1) `calib cardcap` (`src/bin/calib.rs`, `137239b`): 400 games, greedy3 and `mcts:16:rollout`, 200 each.
- (2) `tests/search_options.rs` (`d035d77`/`9fe6ec8`), 4p all sets, default search.

## Decision rule

(1) act only if any decision is truncated; (2) if confirmed, put a fix behind `f6=1` and test it in Tier 2.

## Results

- **`T0-cardcap`** (logged 2026-12-01 10:21:08): hypothesis: CARD_CAP=384 truncates card sections at 4p all-sets. Flag/setup: `calib cardcap`. Baseline: —. Metric: share of decisions truncated. Result: **0.0**, n 400. Threshold: none. Decision: **no action needed (max 188 rows of 384)**. Note: greedy3 and mcts:16:rollout, 200 games each
- **`T0-diag-f6-prior-mass`** (logged 2026-12-01 10:24:43): hypothesis: Opponent-node prior mass exceeds 1 under per-simulation determinization (F6). Flag/setup: `tests/search_options.rs`. Baseline: —. Metric: max prior mass at a node, 4p all sets, default search. Result: **8.67**. Threshold: none. Decision: **confirmed, larger than the plan assumed; fix behind f6=1, tested in the Tier-2 queue**.

## Verdict

(1) No truncation: max 188 of 384 rows; no action needed. (2) Confirmed and larger than assumed (max mass 8.67). The fix went behind `f6=1`; in Tier 2 it was inconclusive (`T2-options-f6`, utility 0.244 ± 0.022 vs 0.25 even).

## Next

F6 result: see `2026-12-01-wingspan-search-options`.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `T0-cardcap`, `T0-diag-f6-prior-mass`. Certain.


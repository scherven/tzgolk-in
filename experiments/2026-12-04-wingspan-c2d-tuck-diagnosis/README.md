---
id: 2026-12-04-wingspan-c2d-tuck-diagnosis
title: Where c2d loses its 19 points to their net: score breakdown and shadow agreement (tucked cards)
area: wingspan
kind: analysis
status: done
started: 2026-12-04 ~07:45
ended: 2026-12-04 08:57
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-03-wingspan-c2-ladder-runs, 2026-12-04-wingspan-c3a-xp-playout-run, 2026-12-04-wingspan-rut-origin]
---

<!-- wingspan-backfill -->

## Question

c2d sat at −19 for 20+ generations. Where do the points go? The user: "Yes, diagnose" (2026-12-04 08:44 local), "also look into how often each net upgrades actions." (08:51), "report when the diagnostics come back, maybe in an artifact."

## Setup

- `xarena --shadow` (their net's choice logged at each of our decisions) plus final boards, c2d gen 29, 800 games (`data.nosync/experiments/c2-tuck-diag/gen29*`, `shadow29*`).
- Report: artifact https://claude.ai/artifact/7nBokeXpovmKABrfNeuiQ8 (local copy `c2-tuck-diag/report/index.html`, copied to `results/report.html`).
- Uncommitted commands recovered from the session transcript: `code/transcript_tuck_analysis.sh` (inline Python that computed the score breakdown and shadow agreement).

## Decision rule

none set (diagnosis).

## Results

- **`c2-diag-tuck`** (logged 2026-12-04 08:57:43): hypothesis: c2d's plateau vs bmboucher's net comes from a strategy blind spot, not net capacity. Flag/setup: `xarena --shadow + final boards, c2d gen29, 800 games`. Baseline: bmboucher net. Metric: score breakdown gap; shadow agreement. Result: **-8.6** ± 0.5. Threshold: none. Decision: **measured: tucked cards -8.6 of -19.2 pts/game; tuck birds 0.33 vs 1.16/game; agree 31% on their tuck-bird plays vs 57% others; we pay food->egg 77% vs 36%. Suspect greedy3 playout (max printed points, eggs first)**. Note: report https://claude.ai/artifact/7nBokeXpovmKABrfNeuiQ8; data data/experiments/c2-tuck-diag

## Verdict

Tucked cards account for 8.6 of the 19.2-point gap. We play 0.33 tuck birds per game vs their 1.16, agree with them on only 31% of their tuck-bird plays (57% otherwise), and pay food→egg upgrades 77% of the time vs 36%. The greedy3 playout (max printed points, eggs first) was blamed, and the user agreed. That guess turned out wrong (`2026-12-04-wingspan-rut-origin`): a score category is a pointer, not a cause.

## Next

Led directly to c3a (weakened greedy playout, `2026-12-04-wingspan-c3a-xp-playout-run`). The retrospective: "the tuck gap led straight to a culprit… the rut-origin test took under an hour; the run it would have prevented took most of a day."

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `c2-diag-tuck`; `wingspan/data.nosync/experiments/c2-tuck-diag/`. Certain.
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-04 08:44–08:52 local); memory `xbridge-external-ai.md`.

